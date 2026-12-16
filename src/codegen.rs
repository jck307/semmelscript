use {
    std::{
        collections::HashMap,
    },
    crate::{
        Result,
        types::*,
        debug::*,
        token::Operator,
        analysis::Analysis,
        node::*,
        instruction::{Instruction, Function},
    },
};

macro_rules! block {
    ($codegen:ident, $block:expr, {$($tt:tt)*}) => {{
        let start_stack_index = $codegen.stack_index;
        let result = { $($tt)* };
        let popcount = $codegen.stack_index - start_stack_index;
        if $block.return_last {
            $codegen.push(Instruction::RotateRight(popcount));
        }
        $codegen.pop(
            if $block.return_last { popcount - 1 } else { popcount }
        );
        // let popcount = 
        //     if block.return_last { codegen.stack_index.saturating_sub(1) }
        //     else { codegen.stack_index };
        // codegen.pop(popcount);
        result
    }}
}

type Location = (usize, usize);

pub struct CodeGenerator {
    pub functions: HashMap<usize, Function>,
    current_function_id: usize,
    labels: HashMap<Box<str>, usize>,
    gotos: Vec<(Location, Box<str>)>,
    interrupts: Vec<(Location, bool)>,
    stack_index: usize,
    analysis: Analysis,
    #[allow(unused)]
    debug_log: DebugLog,
}

pub trait Generate {
    fn generate(&self, codegen: &mut CodeGenerator) -> Result<()> ;

    // fn generate_block(&self, codegen: &mut CodeGenerator)
    //         -> Result<()>  {
    //     block!(codegen, self, {
    //         self.generate(codegen)?;
    //     });
    //     Ok(())
    // }
}

impl CodeGenerator {
    pub fn new(
            debug_log: DebugLog,
            functions: HashMap<usize, Function>,
            analysis: Analysis) -> Self {

        Self {
            debug_log,
            functions,
            analysis,
            current_function_id: 0,
            labels: HashMap::new(),
            gotos: Vec::new(),
            interrupts: Vec::new(),
            stack_index: 0,
        }
    }

    fn instruction_index(&self) -> usize {
        self.current_function().len()
    }

    fn current_function(&self) -> &Function {
        &self.functions[&self.current_function_id]
    }

    fn current_function_mut(&mut self) -> &mut Function {
        self.functions.get_mut(&self.current_function_id).unwrap()
    }

    fn new_function(&mut self, id: usize) -> usize {
        let old_id = self.current_function_id;
        self.current_function_id = id;
        self.functions.insert(id, Vec::new());
        old_id
    }

    fn exit_function(&mut self, old_id: usize) {
        self.current_function_id = old_id;
    }

    fn get_rel_id(&self, id: &usize) -> usize {
        self.stack_index - self.analysis.local_ids[id] - 1
    }

    fn push(&mut self, instr: Instruction) -> Location {
        self.stack_index =
            (self.stack_index as isize + instr.get_stack_diff()) as usize;
        debugln!(self.debug_log,
            "{}: {instr:?}, index: {}",
            self.current_function_id,
            self.stack_index,
        );
        self.current_function_mut().push(instr);
        (self.current_function_id, self.instruction_index() - 1)
    }

    fn push_goto(&mut self, ident: &Box<str>) {
        let location = self.push(Instruction::Placeholder);
        self.gotos.push((location, ident.clone()));
    }

    fn push_interrupt(&mut self, is_return: bool) {
        let location = self.push(Instruction::Placeholder);
        self.interrupts.push((location, is_return));
    }

    fn replace_interrupts(&mut self, replace_returns: bool) {
        let mut replaced_indexes = Vec::new();
        for i in 0..self.interrupts.len() {
            let (location, is_return) = self.interrupts[i];
            // if replace_returns == true, only replace where
            // is_return == true, and vice versa
            if !(replace_returns ^ is_return) {
                self.replace(location, Instruction::Goto(self.instruction_index()));
                replaced_indexes.push(i);
            }
        }
        for i in replaced_indexes.iter().rev() {
            self.interrupts.remove(*i);
        }
    }

    fn replace(&mut self, location: Location, instr: Instruction) {
        self.functions.get_mut(&location.0).unwrap()[location.1] = instr;
    }

    fn pop(&mut self, count: usize) {
        if count != 0 {
            self.push(Instruction::Pop(count));
        }
    }

    fn register_label(&mut self, ident: &Box<str>) {
        self.labels.insert(ident.clone(), self.instruction_index());
    }

    fn get_label(&self, ident: &Box<str>) -> Result<usize> {
        if let Some(index) = self.labels.get(ident)
            { Ok(*index) } else { Err(format!("invalid label: {ident}").into()) }
    }

    pub fn do_final(&mut self) -> Result<()>  {
        for (location, label) in self.gotos.clone() {
            self.replace(location, Instruction::Goto(self.get_label(&label)?));
        }

        for (_, instructions) in &self.functions {
            for instruction in &**instructions {
                if let Instruction::Placeholder = instruction {
                    panic!("a placeholder was not replaced");
                }
            }
        }

        Ok(())
    }

    pub fn get_type_size(&self, ty: &Type) -> usize {
        match ty {
            Type::Unknown |
            Type::Any
                => panic!(),
            Type::Function(_)
                => todo!(),
            Type::Null => 0,
            _ => 1
        }
    }
}

impl Generate for Node {
    fn generate(&self, codegen: &mut CodeGenerator) -> Result<()>  {
        match &self.node {
            NodeType::Block(block) => {
                block!(codegen, block, {
                    block.generate(codegen)?;
                });
            }
            NodeType::BinaryOp(bin_op) => {
                bin_op.generate(codegen)?;
            },
            NodeType::UnaryOp(un_op) => {
                un_op.generate(codegen)?;
            }
            NodeType::Label(ident) => codegen.register_label(&ident),
            NodeType::Goto(ident) => {
                codegen.push_goto(&ident);
            }
            NodeType::Break(_value) | NodeType::Return(_value) => {
                let is_return = matches!(self.node, NodeType::Return(_));
                if is_return && codegen.current_function_id == 0 {
                    // TODO fix bad error handling
                    return Err("return statement outside of function".into())
                }
                // TODO do not push anything if value is not used
                // value.generate(codegen)?;
                codegen.push_interrupt(is_return);
            }
            NodeType::Null => {
                codegen.push(Instruction::PushNull);
            }
            NodeType::Integer(integer) => {
                codegen.push(
                    Instruction::PushNumber64(Type::I64, integer.cast_unsigned())
                );
            }
            NodeType::String(string) => {
                codegen.push(Instruction::PushString(string.to_string())); }
            NodeType::Boolean(boolean) => {
                codegen.push(Instruction::PushBool(*boolean));
            }
            NodeType::Identifier(id) => {
                codegen.push(Instruction::Dup(codegen.get_rel_id(id.as_id())));
            }
            NodeType::DefineVariable(_, node) => {
                node.generate(codegen)?;
            }
            NodeType::ParenArgs(callable, args) => {
                let NodeType::Identifier(ref id) = callable.node
                    else { panic!("cannot call non-identifier: {callable:?}"); };
                let id = id.as_id();
                let sig = match codegen.analysis.types[id] {
                    Type::Function(ref sig) => sig.clone(),
                    _ => {
                        panic!("invalid function: {id}");
                    }
                };
                if args.len() != sig.num_args() {
                    panic!("function {} expected {} args, got {}",
                        id, sig.num_args(), args.len());
                }
                let start_stack_index = codegen.stack_index;
                for arg in args {
                    arg.generate(codegen)?;
                }
                codegen.stack_index = start_stack_index + codegen.get_type_size(&sig.1);
                codegen.push(Instruction::Call(*id));
            }
            NodeType::If(statements, end) => {
                debugln!(codegen.debug_log, "gen: if");
                let mut placeholder_indexes = Vec::new();

                for (condition, block) in statements {
                    condition.generate(codegen)?;
                    let placeholder_index = codegen.push(Instruction::GotoIf(0));
                    let NodeType::Block(ref block) = block.node else { panic!() };
                    block!(codegen, block, {
                        block.generate(codegen)?;
                    });
                    placeholder_indexes.push(codegen.push(Instruction::Placeholder));
                    codegen.replace(
                        placeholder_index,
                        Instruction::GotoIf(codegen.instruction_index())
                    );
                }

                if let Some(block) = end {
                    block.generate(codegen)?;
                }

                let current_index = codegen.instruction_index();
                for index in placeholder_indexes {
                    codegen.replace(index, Instruction::Goto(current_index));
                }
                debugln!(codegen.debug_log, "done.");
            }
            NodeType::For(_ident, iterable, block) => {
                debugln!(codegen.debug_log, "gen: for");
                use Operator::*;
                let NodeType::Block(ref block) = block.node else { unreachable!() };
                'block: { if let NodeType::BinaryOp(ref op) = iterable.node {
                    match op.op {
                        RangeExcl | RangeIncl => {}
                        _ => { break 'block }
                    }
                    let (a, b) = match (&op.a.node, &op.b.node) {
                        (NodeType::Integer(a), NodeType::Integer(b)) => (a, b),
                        _ => { break 'block }
                    };
                    let b = if op.op == RangeIncl { b + 1 } else { *b };
                    codegen.push(
                        Instruction::PushNumber64(
                            Type::U64,
                            a.cast_unsigned()
                    ));
                    let start_instr_index = block!(codegen, block, {
                        let start_instr_index = codegen.instruction_index();
                        block.generate(codegen)?;
                        start_instr_index
                    });
                    codegen.stack_index -= 1;
                    codegen.push(
                        Instruction::LoopUpdate(
                            b.try_into().expect("invalid value"),
                            start_instr_index
                    ));
                    codegen.replace_interrupts(false);
                    debugln!(codegen.debug_log, "done.");
                    return Ok(())
                }}
                todo!("can only iterate over constant ranges, not {iterable:?}")
            }
            NodeType::While(condition, block) => {
                debugln!(codegen.debug_log, "gen: while");
                let NodeType::Block(ref block) = block.node else { unreachable!() };
                let start_index = codegen.instruction_index();
                condition.generate(codegen)?;
                // TODO refine placeholder handling
                let placeholder_index = codegen.push(Instruction::GotoIf(0));
                block!(codegen, block, {
                    block.generate(codegen)?;
                });
                codegen.push(Instruction::Goto(start_index));
                codegen.replace_interrupts(false);
                codegen.replace(
                    placeholder_index,
                    Instruction::GotoIf(codegen.instruction_index())
                );
                debugln!(codegen.debug_log, "done.");
            }
            NodeType::DefineFunction(id, _, _, block) => {
                let id = id.as_id();
                let Type::Function(sig) = codegen.analysis.types[id].clone()
                    else { panic!() };
                let NodeType::Block(ref block) = block.node else { panic!() };
                let start_stack_index = codegen.stack_index;
                let old_id = codegen.new_function(*id);
                codegen.stack_index = 0;
                block!(codegen, block, {
                    codegen.stack_index = sig.num_args();
                    block.generate(codegen)?;
                });
                codegen.replace_interrupts(true);
                codegen.exit_function(old_id);
                codegen.stack_index = start_stack_index;
            }
            other => todo!("{other:?}")
        }
        Ok(())
    }
}

impl Generate for Block {
    fn generate(&self, codegen: &mut CodeGenerator) -> Result<()>  {
        for (i, node) in self.nodes.iter().enumerate() {
            let start_stack_index = codegen.stack_index;
            node.generate(codegen)?;
            match node.node {
                NodeType::DefineVariable(..) |
                NodeType::DefineFunction(..)
                    => {}
                _ => {
                    if i != self.nodes.len() - 1 {
                        codegen.pop(codegen.stack_index - start_stack_index);
                    }
                }
            }
        }
        Ok(())
    }
}

impl Generate for BinaryOp {
    fn generate(&self, codegen: &mut CodeGenerator) -> Result<()>  {
        match &self.op {
            Operator::Assign => {
                self.b.generate(codegen)?;
                let NodeType::Identifier(ref id) = self.a.node else { panic!() };
                codegen.push(Instruction::MoveTo(codegen.get_rel_id(id.as_id())));
                return Ok(())
            }
            // Operator::AddAssign |
            // Operator::SubAssign |
            // Operator::MulAssign |
            // Operator::DivAssign |
            // Operator::PowAssign |
            // Operator::ModAssign => 
            _ => {}
        }

        self.a.generate(codegen)?;
        self.b.generate(codegen)?;
        let ty = Type::I64;
        codegen.push(match &self.op {
            Operator::Add => Instruction::Add(ty),
            Operator::Sub => Instruction::Sub(ty),
            Operator::Mul => Instruction::Mul(ty),
            Operator::Div => Instruction::Div(ty),
            Operator::Mod => Instruction::Mod(ty),
            Operator::Equal => Instruction::Equal(ty),
            Operator::Inequal => Instruction::Inequal(ty),
            Operator::Less => Instruction::Less(ty),
            Operator::LessEqual => Instruction::LessEqual(ty),
            Operator::Greater => Instruction::Greater(ty),
            Operator::GreaterEqual => Instruction::GreaterEqual(ty),
            Operator::And => Instruction::And,
            Operator::Or => Instruction::Or,
            other => todo!("{other:?}")
        });
        Ok(())
    }
}

impl Generate for UnaryOp {
    fn generate(&self, codegen: &mut CodeGenerator) -> Result<()>  {
        self.value.generate(codegen)?;
        match &self.op {
            Operator::Not => { codegen.push(Instruction::Not); }
            _ => {}
        }
        Ok(())
    }
}
