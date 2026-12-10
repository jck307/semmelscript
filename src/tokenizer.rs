use crate::{
    Integer,
    Result,
    buffer::Buffer,
    token::*,
    syntax::*,
    error::SyntaxError::*,
};

#[derive(PartialEq)]
enum Comment {
    None,
    Line,
    Block,
}

pub struct Tokenizer {
    buffer: Buffer<char>,
    pub row: u16,
    pub col: u16,
    digit_chars: Box<[char]>,
    ident_chars: Box<[char]>,
    op_chars: Box<[char]>,
}

pub struct TokenMeta {
    pub row: u16,
    pub col: u16,
}

impl Tokenizer {
    pub fn new(buffer: Buffer<char>) -> Self {
        fn to_chars(string: &'static str) -> Box<[char]> {
            string.chars().collect::<Vec<_>>().into_boxed_slice()
        }

        Self {
            buffer,
            row: 0,
            col: 0,
            digit_chars: to_chars(DIGITS),
            ident_chars: to_chars(IDENTIFIER_CHARS),
            op_chars: {
                let mut chars = Vec::new();
                for (_, string) in Operator::ARRAY.iter() {
                    for ch in string.chars() {
                        if !chars.contains(&ch) {
                            chars.push(ch);
                        }
                    }
                }
                for (_, string) in Separator::ARRAY.iter() {
                    for ch in string.chars() {
                        if !chars.contains(&ch) {
                            chars.push(ch);
                        }
                    }
                }
                chars.into_boxed_slice()
            },
        }
    }

    fn read_num(&mut self) -> Result<Token> {
        let negative = *self.buffer.peek()? == '-';
        if negative {
            self.buffer.step();
        }
        let mut digits = String::new();
        for ch in self.buffer.next_from(&self.digit_chars) {
            digits.push(ch);
        }
        if let Ok('.') = self.buffer.peek() {
            if let Some('.') = self.buffer.buffer.get(self.buffer.i+1) {} else {
                self.buffer.step();
                let mut decimals = String::new();
                for ch in self.buffer.next_from(&self.digit_chars) {
                    decimals.push(ch);
                }
                return Ok(Token::Float(format!("{digits}.{decimals}").parse()?))
            }
        }
        let num: Integer = digits.parse()?;
        let num = if negative { -num } else { num };
        Ok(Token::Integer(num))
    }

    fn read_str(&mut self, term: char) -> Result<Token> {
        self.buffer.step();
        let mut string = String::new();
        loop {
            let ch = self.buffer.next()?.clone();
            if ch == term {
                break
            } else {
                string.push(ch);
            }
        }
        Ok(Token::String(string))
    }

    fn read_word(&mut self) -> Result<Token> {
        let word: String = self.buffer.next_from(&self.ident_chars).iter().collect();
        if let Some(kw) = Keyword::try_from_str(&word) {
            match kw {
                Keyword::KwAnd => Ok(Token::Operator(Operator::And)),
                Keyword::KwOr  => Ok(Token::Operator(Operator::Or)),
                Keyword::KwNot => Ok(Token::Operator(Operator::Not)),
                Keyword::True  => Ok(Token::Boolean(true)),
                Keyword::False => Ok(Token::Boolean(false)),
                Keyword::Null  => Ok(Token::Null),
                _ => Ok(Token::Keyword(kw.clone()))
            }
        } else if let Some(ty) = Primitive::try_from_str(&word) {
            Ok(Token::Primitive(ty))
        // } else if !IDENTIFIER_OPENERS.contains(word.chars().nth(0).unwrap()) {
        //     Err(InvalidIdentifier(word.into()).into())
        } else {
            Ok(Token::Identifier(word))
        }
    }

    fn read_operator(&mut self) -> Result<Token> {
        fn check_string(string: &String) -> Option<Token> {
            let op = Operator::try_from_str(&string);
            if let Some(op) = op {
                Some(Token::Operator(op))
            } else {
                let sep = Separator::try_from_str(&string);
                if let Some(sep) = sep {
                    Some(Token::Separator(sep))
                } else {
                    None
                }
            }
        }

        let string = &self.buffer.peek_from(&self.op_chars).iter().collect::<String>();
        match check_string(string) {
            Some(token) => {
                self.buffer.stepn(string.len());
                Ok(token)
            }
            None => {
                match check_string(&self.buffer.next()?.to_string()) {
                    Some(token) => {
                        Ok(token)
                    }
                    None => {
                        Err(InvalidOperator(string.clone().into()).into())
                    }
                }
            }
        }
    }

    fn read_token(&mut self, ch: char) -> Result<Token> {
        if NUMBER_OPENERS.contains(ch) {
            self.read_num()
        } else if STR_TERMINATORS.contains(ch) {
            self.read_str(ch)
        } else if self.op_chars.contains(&ch) {
            self.read_operator()
        } else if IDENTIFIER_OPENERS.contains(ch) {
            self.read_word()
        } else {
            return Err(UnexpectedCharacter(ch).into())
        }
    }

    pub fn tokenize(&mut self) -> Result<(Vec<Token>, Vec<TokenMeta>)> {
        let mut tokens = Vec::new();
        let mut metas = Vec::new();
        let mut cmnt = Comment::None;

        loop {
            if let Ok(ch) = self.buffer.peek().cloned() {
                let peekn1 = self.buffer.peekn(1);
                if cmnt == Comment::None && ch == '/' && let Ok('/') = peekn1 {
                    cmnt = Comment::Line;
                    self.buffer.stepn(2);

                } else if cmnt == Comment::None && ch == '/' && let Ok('*') = peekn1 {
                    cmnt = Comment::Block;
                    self.buffer.stepn(2);

                } else if cmnt == Comment::Block && ch == '*' && let Ok('/') = peekn1 {
                    cmnt = Comment::None;
                    self.buffer.stepn(2);

                } else {
                    if cmnt == Comment::None && !ch.is_ascii_whitespace() {
                        let meta = TokenMeta {
                            row: self.row,
                            col: self.col,
                        };

                        let i = self.buffer.i as u16;
                        let token = self.read_token(ch)?;
                        tokens.push(token);
                        metas.push(meta);
                        self.col += self.buffer.i as u16 - i;

                    } else {
                        self.buffer.step();
                        if ch == '\n' {
                            self.row += 1;
                            self.col = 0;
                            if cmnt == Comment::Line {
                                cmnt = Comment::None;
                            }
                        } else {
                            self.col += 1;
                        }
                    }
                }

            } else {
                break
            }
        }

        assert_eq!(tokens.len(), metas.len());

        Ok((tokens, metas))
    }
}
