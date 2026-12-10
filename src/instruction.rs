use crate::{
    types::*,
    runtime::*,
};

#[allow(dead_code)]
#[derive(Debug)]
pub enum Instruction {
    Debug,
    Exit,
    Call(usize),
    CallInternal(fn(&mut Runtime)),
    Goto(usize),
    GotoIf(usize),
    LoopUpdate(u64, usize),
    Pop(usize),
    Dup(usize),
    Swap(usize),
    MoveTo(usize),
    RotateLeft(usize),
    RotateRight(usize),
    PushNull,
    PushNumber8(Type, u8),
    PushNumber16(Type, u16),
    PushNumber32(Type, u32),
    PushNumber64(Type, u64),
    PushBool(bool),
    PushString(String),
    PushType(Type), // TODO replace with *const Type
    Add(Type),
    Sub(Type),
    Mul(Type),
    Div(Type),
    Mod(Type),
    Equal(Type),
    Inequal(Type),
    Greater(Type),
    GreaterEqual(Type),
    Less(Type),
    LessEqual(Type),
    And,
    Or,
    Not,
    Placeholder,
}

pub type Function = Vec<Instruction>;

impl Instruction {
    pub fn get_stack_diff(&self) -> isize {
        match self {
            Instruction::Pop(count) => -(*count as isize),
            Instruction::Dup(..) |
            Instruction::PushNull |
            Instruction::PushNumber8(..) |
            Instruction::PushNumber16(..) |
            Instruction::PushNumber32(..) |
            Instruction::PushNumber64(..) |
            Instruction::PushBool(..) |
            Instruction::PushString(..) |
            Instruction::PushType(..)
                => 1,
            Instruction::MoveTo(..) |
            Instruction::Add(..) |
            Instruction::Sub(..) |
            Instruction::Mul(..) |
            Instruction::Div(..) |
            Instruction::Mod(..) |
            Instruction::Equal(..) |
            Instruction::Inequal(..) |
            Instruction::Greater(..) |
            Instruction::GreaterEqual(..) |
            Instruction::Less(..) |
            Instruction::LessEqual(..) |
            Instruction::GotoIf(..) |
            Instruction::And |
            Instruction::Or
                => -1,
            _ => 0
        }
    }
}
