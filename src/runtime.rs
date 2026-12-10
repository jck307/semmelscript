use {
    std::{
        any::Any,
        collections::HashMap,
    },
    crate::{
        types::*,
        debug::*,
        instruction::{Function, Instruction},
    },
};

#[allow(unused_macros)]
macro_rules! print_bytes {
    ($value:expr, $type:ty) => {{
        print!("binary representation of {} with len {}:\n    ", stringify!($type), std::mem::size_of::<$type>());
        for i in 0..std::mem::size_of::<$type>() {
            print!("{:0>2X} ", *(&$value as *const $type).cast::<u8>().add(i) as u8);
        }
        print!("\n\n");
    }}
}

macro_rules! op {
    ($self:ident, $type:expr, $op:tt) => {{
        match $type {
            Type::U8   => op!(calc $self, U8,   $op),
            Type::U16  => op!(calc $self, U16,  $op),
            Type::U32  => op!(calc $self, U32,  $op),
            Type::U64  => op!(calc $self, U64,  $op),
            Type::I8   => op!(calc $self, I8,   $op),
            Type::I16  => op!(calc $self, I16,  $op),
            Type::I32  => op!(calc $self, I32,  $op),
            Type::I64  => op!(calc $self, I64,  $op),
            Type::F32  => op!(calc $self, F32,  $op),
            Type::F64  => op!(calc $self, F64,  $op),
            Type::Bool => op!(calc $self, Bool, $op),
            _ => panic!()
        }
    }};

    // assume type Bool will never be used with non-boolean operators
    (calc $_:ident, Bool, +)  => {{ panic!() }};
    (calc $_:ident, Bool, -)  => {{ panic!() }};
    (calc $_:ident, Bool, *)  => {{ panic!() }};
    (calc $_:ident, Bool, /)  => {{ panic!() }};
    (calc $_:ident, Bool, %)  => {{ panic!() }};

    // set $result to Bool for boolean operators
    (calc $self:ident, $type:ident, ==) => {{ op!($self, $type, Bool, ==) }};
    (calc $self:ident, $type:ident, !=) => {{ op!($self, $type, Bool, !=) }};
    (calc $self:ident, $type:ident, <)  => {{ op!($self, $type, Bool, <)  }};
    (calc $self:ident, $type:ident, <=) => {{ op!($self, $type, Bool, <=) }};
    (calc $self:ident, $type:ident, >)  => {{ op!($self, $type, Bool, >)  }};
    (calc $self:ident, $type:ident, >=) => {{ op!($self, $type, Bool, >=) }};

    // set $result to $type for everything else
    (calc $self:ident, $type:ident, $op:tt) => {{ op!($self, $type, $type, $op) }};

    ($self:ident, $type:ident, $result:ident, $op:tt) => {{
        unsafe {
            let b = $self.stack.pop().$type;
            let a = $self.stack.pop().$type;
            $self.stack.push(Value { $result: a $op b });
        }
    }};

    ($self:ident, $type:ident, $result:ident, $op:tt, $const:expr) => {{
        unsafe {
            let a = $self.stack.pop().$type;
            $self.stack.push(Value { $result: a $op $const });
        }
    }};

    // (calc $self:ident, $type:ident, +=) => {{ op!(calc_assign $self, $type, +=) }};

    // (calc_assign $self:ident, $type:ident, $op:tt) => {{
    //     unsafe {
    //         let b = $self.pop().0.$type;
    //         $self.peek_mut().0.$type $op b;
    //     }
    // }};
}

const STACK_SIZE: usize = 256;

pub struct Stack {
    stack: Box<[Value; STACK_SIZE]>,
    next_stack_id: usize,
}

pub struct Runtime {
    pub stack: Stack,
    heap: HashMap<usize, Box<dyn Any>>,
    next_heap_id: usize,
    functions: HashMap<usize, Function>,
    #[allow(unused)]
    debug_log: DebugLog,
}

impl Stack {
    fn new() -> Self {
        Self {
            stack: Box::new([Value { Null: () }; STACK_SIZE]),
            next_stack_id: 0,
        }
    }

    pub fn push(&mut self, value: Value) {
        if cfg!(debug_assertions) {
            self.stack[self.next_stack_id] = value;
        } else { unsafe {
            *self.stack.get_unchecked_mut(self.next_stack_id) = value;
        }}
        self.next_stack_id += 1;
    }

    // fn replace(&mut self, ty: Type, value: Value) {
    //     let last_id = self.last_id();
    //     self.stack[last_id] = StackItem::new(value, ty);
    // }

    pub fn pop(&mut self) -> Value {
        self.next_stack_id -= 1;
        if cfg!(debug_assertions) {
            self.stack[self.next_stack_id]
        } else { unsafe {
            *self.stack.get_unchecked(self.next_stack_id)
        }}
    }

    pub fn peek(&self) -> &Value {
        if cfg!(debug_assertions) {
            &self.stack[self.last_id()]
        } else { unsafe {
            self.stack.get_unchecked(self.last_id())
        }}
    }

    fn peek_mut(&mut self) -> &mut Value {
        let last_id = self.last_id();
        if cfg!(debug_assertions) {
            &mut self.stack[last_id]
        } else { unsafe {
            self.stack.get_unchecked_mut(last_id)
        }}
    }

    fn len(&self) -> usize {
        self.next_stack_id
    }

    fn last_id(&self) -> usize {
        self.next_stack_id - 1
    }

    fn get_id(&self, rel: usize) -> usize {
        self.last_id() - rel
    }

    fn dup(&mut self, rel: usize) {
        unsafe {
            if cfg!(debug_assertions) {
                std::ptr::copy(
                    &self.stack[self.get_id(rel)],
                    &mut self.stack[self.next_stack_id],
                    1
                );
            } else {
                std::ptr::copy(
                    &self.stack.get_unchecked(self.get_id(rel)),
                    &mut self.stack.get_unchecked(self.next_stack_id),
                    1
                );
            }

            self.next_stack_id += 1;
        }
    }

    fn swap(&mut self, rel: usize) {
        let last_id = self.last_id();
        let id = self.get_id(rel);
        self.stack.swap(id, last_id);
    }

    fn move_to(&mut self, rel: usize) {
        if cfg!(debug_assertions) {
            self.stack[self.get_id(rel)] = self.stack[self.last_id()];
        } else { unsafe {
            let rel_id = self.get_id(rel);
            let last_id = self.last_id();
            *self.stack.get_unchecked_mut(rel_id)
                = *self.stack.get_unchecked_mut(last_id);
        }}
        self.pop();
    }
}

impl Runtime {
    pub fn new(debug_log: DebugLog, functions: HashMap<usize, Function>) -> Self {
        Self {
            debug_log,
            functions,
            stack: Stack::new(),
            heap: HashMap::new(),
            next_heap_id: 0,
        }
    }

    pub fn heap_add(&mut self, b: Box<dyn Any>) -> *mut u8 {
        let id = self.next_heap_id;
        self.heap.insert(id, b); self.next_heap_id += 1;
        Box::as_mut_ptr(&mut self.heap.get_mut(&id).unwrap()) as *mut u8
    }

    pub fn call(&mut self, id: usize) {
        let mut i = 0;
        while i < self.functions[&id].len() {
            let instruction = if cfg!(debug_assertions) {
                &self.functions[&id][i]
            } else { unsafe {
                self.functions[&id].get_unchecked(i)
            }};
            debugln!(self.debug_log,
                "exec instr {i}: {instruction:?}, stack len: {}", self.stack.len());
            i += 1;
            match instruction {
                Instruction::Debug => debug_hexdump(self),
                Instruction::Exit => { break }
                Instruction::Call(id) => self.call(*id),
                Instruction::CallInternal(internal_func) => internal_func(self),
                Instruction::Pop(count) => { 
                    self.stack.next_stack_id -= count;
                }
                Instruction::Swap(id) => self.stack.swap(*id),
                Instruction::Dup(id) => self.stack.dup(*id),
                Instruction::MoveTo(id) => self.stack.move_to(*id),
                Instruction::RotateLeft(count) => {
                    let len = self.stack.len();
                    self.stack.stack[len-count..len].rotate_left(1);
                }
                Instruction::RotateRight(count) => {
                    let len = self.stack.len();
                    self.stack.stack[len-count..len].rotate_right(1);
                }
                Instruction::PushNull => {
                    self.stack.push(Value { Null: () });
                }
                Instruction::PushNumber8(ty, u_8) => {
                    self.stack.push(match ty {
                        Type::U8 => Value { U8: *u_8 },
                        Type::I8 => Value { I8: u8::cast_signed(*u_8) },
                        _ => panic!()
                    })
                }
                Instruction::PushNumber16(ty, u_16) => {
                    self.stack.push(match ty {
                        Type::U16 => Value { U16: *u_16 },
                        Type::I16 => Value { I16: u16::cast_signed(*u_16) },
                        _ => panic!()
                    })
                }
                Instruction::PushNumber32(ty, u_32) => {
                    self.stack.push(match ty {
                        Type::U32 => Value { U32: *u_32 },
                        Type::I32 => Value { I32: u32::cast_signed(*u_32) },
                        Type::F32 => Value { F32: f32::from_bits(*u_32) },
                        _ => panic!()
                    })
                }
                Instruction::PushNumber64(ty, u_64) => {
                    self.stack.push(match ty {
                        Type::U64 => Value { U64: *u_64 },
                        Type::I64 => Value { I64: u64::cast_signed(*u_64) },
                        Type::F64 => Value { F64: f64::from_bits(*u_64) },
                        _ => panic!()
                    })
                }
                Instruction::PushBool(boolean) => {
                    self.stack.push(Value { Bool: *boolean });
                }
                Instruction::PushString(string) => {
                    let ptr = self.heap_add(Box::new(string.clone()));
                    self.stack.push(Value { String: ptr as *mut String })
                }
                Instruction::PushType(ty) => self.stack.push(Value { Type: ty }),
                Instruction::Goto(index) => { i = *index }
                Instruction::GotoIf(index) => {
                    unsafe {
                        if self.stack.pop().Bool == false {
                            i = *index;
                        }
                    }
                }
                Instruction::LoopUpdate(max, jump_index) => {
                    unsafe {
                        self.stack.peek_mut().U64 += 1;
                        if self.stack.peek().U64 != *max {
                            i = *jump_index;
                        } else {
                            self.stack.pop();
                        }
                    }
                }
                Instruction::Add(ty) => op!(self, ty, +),
                Instruction::Sub(ty) => op!(self, ty, -),
                Instruction::Mul(ty) => op!(self, ty, *),
                Instruction::Div(ty) => op!(self, ty, /),
                Instruction::Mod(ty) => op!(self, ty, %),
                Instruction::Equal(ty) => op!(self, ty, ==),
                Instruction::Inequal(ty) => op!(self, ty, !=),
                Instruction::Greater(ty) => op!(self, ty, >),
                Instruction::GreaterEqual(ty) => op!(self, ty, >=),
                Instruction::Less(ty) => op!(self, ty, <),
                Instruction::LessEqual(ty) => op!(self, ty, <=),
                Instruction::And => op!(self, Bool, Bool, &&),
                Instruction::Or => op!(self, Bool, Bool, ||),
                Instruction::Not => {
                    let value = unsafe { self.stack.pop().Bool };
                    self.stack.push(Value { Bool: !value });
                }
                Instruction::Placeholder => unreachable!(),
            }
            #[cfg(feature = "debug-logging")]
            {
                debug_hexdump(self);
            }
        }
    }
}

#[allow(unused)]
fn debug_hexdump(runtime: &mut Runtime) {
    debugln!(runtime.debug_log, "current stack:");
    for (i, value) in runtime.stack.stack[..runtime.stack.next_stack_id].iter().enumerate() {
        debug!(runtime.debug_log, "\t{i:<2} ");
        for i in 0..std::mem::size_of::<Value>() {
            unsafe {
                debug!(runtime.debug_log,
                    "{:0>2X} ", *(value as *const Value).cast::<u8>().add(i) as u8);
            }
        }
        debugln!(runtime.debug_log);
    }
}
