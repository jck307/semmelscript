use {
    crate::{
        *,
        token::Operator,
    },
    types::Type,
};

#[derive(Debug)]
pub struct Node {
    pub node: NodeType,
    pub meta: NodeMeta,
}

#[derive(Debug)]
pub enum NodeType {
    Block(Block),
    ParenArgs(Box<Node>, Vec<Node>),
    BinaryOp(Box<BinaryOp>),
    UnaryOp(Box<UnaryOp>),
    #[allow(dead_code)]
    FieldAccess(Box<Node>, Identifier),
    Break(Box<Node>),
    Return(Box<Node>),

    // statements
    DefineVariable(Identifier, Box<Node>),
    DefineFunction(Identifier, Vec<(Identifier, Type)>, Type, Box<Node>),
    #[allow(dead_code)]
    DefineStruct(Identifier, Vec<(Identifier, Type)>),
    If(Vec<(Box<Node>, Box<Node>)>, Option<Box<Node>>),
    For(Identifier, Box<Node>, Box<Node>),
    While(Box<Node>, Box<Node>),
    Label(Box<str>),
    Goto(Box<str>),

    // literals
    Null,
    Identifier(Identifier),
    String(Box<str>),
    Integer(Integer),
    #[allow(dead_code)]
    Float(Float),
    Boolean(bool),
    List(Vec<Node>),
}

pub type Location = Option<(u16, u16)>;

#[derive(Debug, Clone)]
pub struct NodeMeta {
    pub location: Location,
    pub ty: Type,
    // 0 is reserved and represents an unassigned id
    pub id: usize,
}

#[derive(Debug)]
pub struct BinaryOp {
    pub op: Operator,
    pub a: Node,
    pub b: Node,
}

#[derive(Debug)]
pub struct UnaryOp {
    pub op: Operator,
    pub value: Node,
}

#[derive(Debug)]
pub struct Block {
    pub nodes: Vec<Node>,
    pub return_last: bool,
}

#[derive(Debug, Clone)]
pub enum Identifier {
    String(Box<str>),
    Id(usize),
}

impl NodeType {
    pub fn with_meta(self, meta: NodeMeta) -> Node {
        Node {
            node: self,
            meta,
        }
    }

    pub fn empty_meta(self) -> Node {
        self.with_meta(
            NodeMeta {
                location: None,
                ty: Type::Unknown,
                id: 0,
            }
        )
    }
}

impl Identifier {
    pub fn as_string(&self) -> &Box<str> {
        let Self::String(value) = self else { panic!() };
        value
    }

    pub fn as_id(&self) -> &usize {
        let Self::Id(value) = self else { panic!() };
        value
    }

    pub fn as_id_checked(&self) -> Option<&usize> {
        if let Self::Id(value) = self {
            Some(value)
        } else {
            None
        }
    }
}

impl From<String> for Identifier {
    fn from(string: String) -> Self {
        Self::String(string.into())
    }
}
