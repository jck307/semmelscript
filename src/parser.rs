#![allow(non_upper_case_globals)]

use std::rc::Rc;
use crate::{
    Result,
    buffer::Buffer,
    node::*,
    token::{*, consts::*},
    tokenizer::TokenMeta,
    types::Type,
    error::SyntaxError::*,
};

pub struct Parser {
    pub tokens: Buffer<Token>,
    metas: Rc<Vec<TokenMeta>>,
}

impl Parser {
    pub fn new(tokens: Buffer<Token>, metas: Rc<Vec<TokenMeta>>) -> Self {
        Self {
            tokens,
            metas,
        }
    }

    fn get_meta(&self) -> NodeMeta {
        let TokenMeta { row, col } =
            self.metas.get(self.tokens.i)
            .unwrap_or_else(|| &TokenMeta { row: 0, col: 0 });

        NodeMeta {
            location: Some((*row, *col)),
            ty: Type::Unknown,
            id: 0,
        }
    }

    fn read_value(&mut self) -> Result<Node> {
        let meta = self.get_meta();

        let un_op = if let Token::Operator(op) = self.tokens.peek()?.clone() {
            if UNARY_OPERATORS.contains(&op) {
                self.tokens.step();
                Some(op)
            } else {
                return Err(Unexpected(Box::new(op)).into())
            }
        } else {
            None
        };

        let mut value = {
            let mut meta = meta.clone();
            let token = self.tokens.next()?;

            meta.ty = match token {
                Token::String(_) => Type::String,
                Token::Integer(_) => Type::I64,
                Token::Float(_) => Type::F64,
                Token::Boolean(_) => Type::Bool,
                _ => meta.ty
            };

            match token {
                Token::Null => NodeType::Null.with_meta(meta),
                Token::String(string)
                    => NodeType::String(string.clone().into()).with_meta(meta),
                Token::Integer(int) => NodeType::Integer(*int).with_meta(meta),
                Token::Float(float) => NodeType::Float(*float).with_meta(meta),
                Token::Boolean(boolean) => NodeType::Boolean(*boolean).with_meta(meta),
                Token::Identifier(ident)
                    => NodeType::Identifier(ident.clone().into()).with_meta(meta),
                &ParenOpen => {
                    let expr = self.read_expression()?;
                    self.tokens.expect(&ParenClose)?;
                    expr
                }
                &BracketOpen
                    => NodeType::List(
                        self.read_args(Separator::BracketClose)?
                    ).with_meta(meta),
                &BraceOpen => {
                    self.tokens.back();
                    self.read_block(true)?
                },
                token => { 
                    return Err(
                        ExpectedFound(Box::new("value"), Box::new(token.clone())).into()
                    )
                }
            }
        };

        while let Ok(token) = self.tokens.peek() {
            match token {
                &ParenOpen => {
                    self.tokens.step();
                    value = NodeType::ParenArgs(
                        Box::new(value),
                        self.read_args(Separator::ParenClose)?,
                    ).with_meta(meta.clone());
                }
                _ => { break }
            }
        }

        let value = if let Some(op) = un_op {
            NodeType::UnaryOp(
                Box::new(UnaryOp {
                    op: op.clone(),
                    value,
                }),
            ).with_meta(meta.clone())
        } else {
            value
        };

        Ok(value)
    }

    fn read_args(&mut self, terminator: Separator) -> Result<Vec<Node>> {
        let mut args = Vec::new();

        loop {
            let peek = self.tokens.peek()?;
            if let Token::Separator(op) = peek {
                if *op == terminator {
                    self.tokens.step();
                    break
                }
            }
            args.push(self.read_expression()?);
            let next = self.tokens.next()?;
            match next {
                &Comma => {
                    continue
                }
                Token::Separator(op) => {
                    if *op == terminator {
                        break
                    }
                }
                _ => {}
            }
            return Err(
                ExpectedN(
                    vec![Box::new(Comma), Box::new(terminator)],
                    Box::new(next.clone())
                ).into()
            )
        }

        Ok(args)
    }

    fn read_typed_args(&mut self, terminator: Separator)
        -> Result<Vec<(Identifier, Type)>>
    {
        let mut args = Vec::new();
        loop {
            let tok = self.tokens.next()?.clone();
            if let Token::Identifier(ref ident) = tok {
                self.tokens.expect(&Colon)?;
                let ident = Identifier::String(ident.clone().into());
                let ty = self.read_type()?;
                args.push((ident, ty));
                let tok = self.tokens.next()?;
                match tok {
                    &Comma => {
                        continue
                    }
                    &ParenClose => {
                        break
                    }
                    _ => {
                        return Err(Unexpected(Box::new(tok.clone())).into())
                    }
                }
            } else if let Token::Separator(ref sep) = tok {
                if *sep == terminator {
                    break
                }
            }
            return Err(Unexpected(Box::new(tok)).into())
        }
        Ok(args)
    }

    fn read_expression(&mut self) -> Result<Node> {
        let mut values: Vec<Node> = Vec::new();
        let mut operators: Vec<(Operator, NodeMeta)> = Vec::new();

        loop {
            values.push(self.read_value()?);

            if let Ok(Token::Operator(op)) = self.tokens.peek().cloned() {
                if BINARY_OPERATORS.contains(&op) {
                    let meta = self.get_meta();
                    self.tokens.step();
                    operators.push((op, meta));
                } else {
                    break
                }
            } else {
                break
            }
        }

        while 0 < operators.len() {
            'levels: for level in OPERATOR_ORDER {
                for target_op in level.iter() {
                    for (i, (op, meta)) in operators.clone().iter().enumerate() {
                        if op == target_op {
                            let [a, b]: [Node; 2] = values.splice(i..=i+1, [])
                                .collect::<Vec<_>>().try_into().unwrap();
                            let _ = operators.remove(i);

                            let meta = meta.clone();
                            let node = if *op != Operator::FieldAccess {
                                NodeType::BinaryOp(Box::new(BinaryOp {
                                    op: op.clone(),
                                    a,
                                    b,
                                })).with_meta(meta)
                            } else {
                                let NodeType::Identifier(ident) = b.node else {
                                    return Err(Expected(
                                        Box::new("identifier"),
                                    ).into())
                                };
                                NodeType::FieldAccess(Box::new(a), ident).with_meta(meta)
                            };

                            values.insert(i, node);
                            break 'levels
                        }
                    }
                }
            }
        }

        assert!(values.len() == 1);
        Ok(values.remove(0))
    }

    fn read_if(&mut self) -> Result<Node> {
        let mut statements = vec![(
            Box::new(self.read_expression()?),
            Box::new(self.read_block(true)?),
        )];

        let mut end = None;

        loop {
            match self.tokens.peek() {
                Ok(&Elif) => {
                    self.tokens.step();
                    statements.push((
                        Box::new(self.read_expression()?),
                        Box::new(self.read_block(true)?),
                    ));
                }
                Ok(&Else) => {
                    self.tokens.step();
                    end = Some(Box::new(self.read_block(true)?));
                    break
                }
                _ => {
                    break
                }
            }
        }

        Ok(NodeType::If(statements, end).empty_meta())
    }

    fn read_ident_as_string(&mut self) -> Result<String> {
        match self.tokens.next()?.clone() {
            Token::Identifier(ident) => Ok(ident),
            tok => Err(ExpectedFound(Box::new("identifier"), Box::new(tok)).into())
        }
    }

    fn read_for(&mut self) -> Result<Node> {
        let ident = self.read_ident_as_string()?;
        self.tokens.expect(&In)?;
        let expr = self.read_expression()?;
        let block = self.read_block(true)?;
        Ok(NodeType::For(
            ident.into(),
            Box::new(expr),
            Box::new(block),
        ).empty_meta())
    }

    fn read_while(&mut self) -> Result<Node> {
        let expr = self.read_expression()?;
        let block = self.read_block(true)?;
        Ok(NodeType::While(
            Box::new(expr),
            Box::new(block),
        ).empty_meta())
    }

    fn read_let(&mut self) -> Result<Node> {
        let ident = self.read_ident_as_string()?;
        self.tokens.expect(&Assign)?;
        let expr = self.read_expression()?;
        self.tokens.expect(&Semicolon)?;
        Ok(NodeType::DefineVariable(
            ident.to_string().into(),
            Box::new(expr),
        ).empty_meta())
    }

    fn read_goto(&mut self) -> Result<Node> {
        let ident = self.read_ident_as_string()?;
        self.tokens.expect(&Semicolon)?;
        Ok(NodeType::Goto(ident.into()).empty_meta())
    }

    fn read_type(&mut self) -> Result<Type> {
        match self.tokens.next()? {
            Token::Primitive(prim) => Ok(
                match prim {
                    Primitive::Int => Type::I64,
                    Primitive::Uint => Type::U64,
                    Primitive::Float => Type::F64,
                    Primitive::Bool => Type::Bool,
                    Primitive::String => Type::String,
                }
            ),
            tok => Err(ExpectedFound(Box::new("type"), Box::new(tok.clone())).into())
        }
    }

    fn read_func(&mut self) -> Result<Node> {
        let ident = self.read_ident_as_string()?;
        self.tokens.expect(&ParenOpen)?;
        let args = self.read_typed_args(Separator::ParenClose)?;
        let return_type = if *self.tokens.peek()? != BraceOpen {
            self.read_type()?
        } else {
            Type::Null
        };
        let block = self.read_block(true)?;
        Ok(NodeType::DefineFunction(
            ident.to_string().into(),
            args,
            return_type,
            Box::new(block),
        ).empty_meta())
    }

    fn read_struct(&mut self) -> Result<Node> {
        let ident = self.read_ident_as_string()?;
        self.tokens.expect(&BraceOpen)?;
        let args = self.read_typed_args(Separator::BraceClose)?;
        Ok(NodeType::DefineStruct(
            ident.to_string().into(),
            args,
        ).empty_meta())
    }

    fn read_block(&mut self, inner: bool) -> Result<Node> {
        let meta = self.get_meta();
        let mut nodes = Vec::new();
        let mut return_last = false;

        if inner {
            self.tokens.expect(&BraceOpen)?;
        }

        loop {
            match self.tokens.peek().cloned() {
                Ok(BraceClose) => {
                    if inner {
                        self.tokens.step();
                        break
                    } else {
                        return Err(Unexpected(Box::new(BraceClose)).into())
                    }
                }
                Ok(Token::Keyword(kw)) => {
                    use Keyword::*;
                    let meta = self.get_meta();
                    self.tokens.step();
                    let mut node = match kw {
                        If => self.read_if()?,
                        For => self.read_for()?,
                        While => self.read_while()?,
                        Func => self.read_func()?,
                        Let => self.read_let()?,
                        Goto => self.read_goto()?,
                        Struct => self.read_struct()?,
                        Break | Return => {
                            let value = match self.tokens.peek()? {
                                &Semicolon => NodeType::Null.empty_meta(),
                                _ => self.read_expression()?
                            };
                            self.tokens.expect(&Semicolon)?;
                            let value = Box::new(value);
                            match kw {
                                Break => NodeType::Break(value).empty_meta(),
                                Return => NodeType::Return(value).empty_meta(),
                                _ => unreachable!()
                            }
                        }
                        True | False | Elif | Else | In | KwAnd | KwOr | KwNot | Null
                        => {
                            return Err(Unexpected(Box::new("keyword")).into())
                        }
                    };
                    node.meta = meta;
                    nodes.push(node);
                }
                Ok(Colon) => {
                    let meta = self.get_meta();
                    self.tokens.step();
                    nodes.push(NodeType::Label(
                        self.read_ident_as_string()?.into(),
                    ).with_meta(meta));
                    self.tokens.expect(&Semicolon)?;
                }
                Ok(_) => {
                    let expr = self.read_expression()?;
                    let is_block = matches!(expr.node, NodeType::Block(..));
                    nodes.push(expr);
                    match self.tokens.peek()? {
                        &Semicolon => self.tokens.step(),
                        &BraceClose => {
                            return_last = true;
                        }
                        token if !is_block => {
                            return Err(ExpectedN(
                                vec![Box::new(Semicolon), Box::new(BraceClose)],
                                Box::new(token.clone())
                            ).into())
                        }
                        _ => {}
                    }
                }
                Err(_) => {
                    if inner {
                        return Err(EOF.into())
                    } else {
                        break
                    }
                }
            }
        }

        Ok(NodeType::Block(
            Block {
                nodes,
                return_last,
            },
        ).with_meta(meta))
    }

    fn assign_ids(block: &mut Node) -> Result<()> {
        use std::{
            rc::Rc,
            cell::RefCell,
        };
        let next_id = Rc::new(RefCell::new(0));
        block.traverse(
            &move |node: &mut Node, mode| {
                if matches!(mode, crate::traverse::TraverseMode::Start) {
                    node.meta.id = *next_id.borrow();
                    *next_id.borrow_mut() += 1;
                }

                Ok(())
            }
        )
    }

    pub fn parse(&mut self) -> Result<Node> {
        let mut block = self.read_block(false)?;
        Self::assign_ids(&mut block)?;
        Ok(block)
    }
}
