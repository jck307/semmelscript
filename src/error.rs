use {
    std::{
        error::Error,
        fmt::{
            Debug,
            Display,
            Formatter,
        },
    },
    crate::{
        types::Type,
        token::{Token, Operator, Separator},
    },
};

pub trait ErrDisplay: Display + Debug {
    fn errfmt(&self) -> String;
}

type Item = Box<dyn ErrDisplay>;

#[derive(Debug)]
pub enum SyntaxError {
    EOF,
    Expected(Item),
    ExpectedFound(Item, Item),
    ExpectedN(Vec<Item>, Item),
    Unexpected(Item),
    InvalidOperator(Box<str>),
    UnexpectedCharacter(char),
    // InvalidIdentifier(Box<str>),
}

#[derive(Debug)]
pub enum AnalysisError {
    NameError(Box<str>),
    InvalidReturnValue(Type, Type),
    InvalidArgumentCount(usize, usize),
    InvalidArgumentType(usize, Type, Type),
    OperatorInvalidType(Operator, Type),
    OperatorTypeMismatch(Operator, Type, Type),
}

impl Error for SyntaxError {}
impl Error for AnalysisError {}

impl AnalysisError {
    pub fn is_invalid(&self) -> bool {
        // ignore errors where a type is Unknown
        // this most likely means the error was caused by another one,
        // which leads to redundant and confusing information
        use Type::Unknown;
        match self {
            AnalysisError::OperatorInvalidType(_, ty)
                => ty == &Unknown,
            AnalysisError::InvalidReturnValue(ty1, ty2) |
            AnalysisError::InvalidArgumentType(_, ty1, ty2) |
            AnalysisError::OperatorTypeMismatch(_, ty1, ty2)
                => ty1 == &Unknown || ty2 == &Unknown,
            _ => false
        }
    }
}

impl Display for SyntaxError {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        write!(f, "{}", match self {
            SyntaxError::EOF
                => "unexpected end of file".to_string(),
            SyntaxError::Expected(exp)
                => format!("expected {}", exp.errfmt()),
            SyntaxError::ExpectedFound(exp, fnd)
                => format!("expected {}, found {}", exp.errfmt(), fnd.errfmt()),
            SyntaxError::ExpectedN(items, fnd) => {
                let mut items_str = String::new();
                for (i, item) in items.iter().enumerate() {
                    items_str.push_str(&item.errfmt());
                    if i == items.len()-2 {
                        items_str.push_str(" or ");
                    } else if i != items.len()-1 {
                        items_str.push_str(", ");
                    }
                }
                format!("expected {items_str}, found {}", fnd.errfmt())
            }
            SyntaxError::Unexpected(item)
                => format!("unexpected {}", item.errfmt()),
            SyntaxError::UnexpectedCharacter(ch)
                => format!("unexpected character `{ch}`"),
            SyntaxError::InvalidOperator(string)
                => format!("invalid operator `{string}`"),
            // SyntaxError::InvalidIdentifier(string)
            //     => format!("invalid identifier `{string}`")
        })
    }
}

impl Display for AnalysisError {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        write!(f, "{}", match self {
            AnalysisError::NameError(ident)
                => format!("name error: `{ident}`"),
            AnalysisError::InvalidReturnValue(exp, fnd)
                => format!("invalid return value: expected {exp:?}, found {fnd:?}"),
            AnalysisError::InvalidArgumentCount(exp, fnd)
                => format!("expected {exp} arguments, got {fnd}"),
            AnalysisError::InvalidArgumentType(num, exp, fnd)
                => format!(
                    "invalid type for argument {num}: expected {exp:?}, got {fnd:?}"
                ),
            AnalysisError::OperatorInvalidType(op, ty)
                => format!(
                    "invalid type for operator {}: {ty:?}", op.errfmt()
                ),
            AnalysisError::OperatorTypeMismatch(op, a, b)
                => format!(
                    "type mismatch for operator {}: {a:?} and {b:?}", op.errfmt()
                ),
        })
    }
}

impl ErrDisplay for char {
    fn errfmt(&self) -> String {
        format!("`{self}`")
    }
}

impl ErrDisplay for Token {
    fn errfmt(&self) -> String {
        format!("`{self}`")
    }
}

impl ErrDisplay for &str {
    fn errfmt(&self) -> String {
        format!("{self}")
    }
}

impl ErrDisplay for Separator {
    fn errfmt(&self) -> String {
        format!("`{self}`")
    }
}

impl ErrDisplay for Operator {
    fn errfmt(&self) -> String {
        format!("`{self}`").to_ascii_lowercase()
    }
}
