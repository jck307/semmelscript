use crate::{
    *,
    node::*,
};

pub enum TraverseMode {
    Start,
    End,
}

use TraverseMode::*;

impl Node {
    pub fn traverse<T>(&mut self, func: &T) -> Result<()>
            where T: Fn(&mut Node, TraverseMode) -> Result<()> {
        func(self, Start)?;
        match &mut self.node {
            NodeType::Block(block) => {
                for node in &mut block.nodes {
                    node.traverse(func)?;
                }
            }
            NodeType::ParenArgs(callable, args) => {
                callable.traverse(func)?;
                for arg in args {
                    arg.traverse(func)?;
                }
            }
            NodeType::BinaryOp(bin_op) => {
                bin_op.a.traverse(func)?;
                bin_op.b.traverse(func)?;
            }
            NodeType::UnaryOp(un_op) => {
                un_op.value.traverse(func)?;
            }
            NodeType::FieldAccess(expr, _) => expr.traverse(func)?,
            NodeType::Break(value) |
            NodeType::Return(value) |
            NodeType::DefineVariable(_, value)
                => value.traverse(func)?,
            NodeType::DefineFunction(_, _, _, block) => block.traverse(func)?,
            NodeType::If(statements, end) => {
                for (condition, block) in statements {
                    condition.traverse(func)?;
                    block.traverse(func)?;
                }

                if let Some(block) = end {
                    block.traverse(func)?;
                }
            }
            NodeType::For(_, iterable, block) => {
                iterable.traverse(func)?;
                block.traverse(func)?;
            }
            NodeType::While(condition, block) => {
                condition.traverse(func)?;
                block.traverse(func)?;
            }
            NodeType::List(args) => {
                for arg in args {
                    arg.traverse(func)?;
                }
            }
            NodeType::Null |
            NodeType::Label(..) |
            NodeType::Goto(..) |
            NodeType::Identifier(..) |
            NodeType::String(..) |
            NodeType::Integer(..) |
            NodeType::Float(..) |
            NodeType::Boolean(..) |
            NodeType::DefineStruct(..)
                => {}
        }
        func(self, End)?;
        Ok(())
    }
}
