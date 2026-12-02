use {
    // std::fmt::{
    //     Debug,
    //     Display,
    // },
    crate::{
        Result,
        error::{ErrDisplay, SyntaxError::*},
    },
};

pub struct Buffer<T> {
    pub buffer: Box<[T]>,
    pub i: usize,
}

impl<T: PartialEq + Clone + ErrDisplay + 'static> Buffer<T> {
    pub fn new(buffer: Vec<T>) -> Self {
        Self {
            buffer: buffer.into(),
            i: 0,
        }
    }

    pub fn step(&mut self) {
        self.i += 1;
    }

    pub fn stepn(&mut self, count: usize) {
        self.i += count;
    }

    pub fn back(&mut self) {
        self.i -= 1;
    }

    pub fn next(&mut self) -> Result<&T> {
        self.step();
        self.buffer.get(self.i - 1).ok_or(EOF.into())
    }

    pub fn peek(&mut self) -> Result<&T> {
        self.buffer.get(self.i).ok_or(EOF.into())
    }

    pub fn peekn(&mut self, count: usize) -> Result<&T> {
        self.buffer.get(self.i + count).ok_or(EOF.into())
    }

    pub fn expect(&mut self, value: &T) -> Result<()> {
        let next = self.next()?;
        if next != value {
            Err(ExpectedFound(Box::new(value.clone()), Box::new(next.clone())).into())
        } else {
            Ok(())
        }
    }

    pub fn peek_from(&mut self, set: &[T]) -> Vec<T> {
        let mut result = Vec::new();
        let mut i = self.i;
        loop {
            if let Some(peek) = self.buffer.get(i) {
                if set.contains(&peek) {
                    result.push(peek.clone());
                    i += 1;
                } else {
                    break
                }
            } else {
                break
            }
        }
        result
    }

    pub fn next_from(&mut self, set: &[T]) -> Vec<T> {
        let mut result = Vec::new();
        loop {
            if let Ok(peek) = self.peek() {
                if set.contains(&peek) {
                    result.push(peek.clone());
                    self.step();
                } else {
                    break
                }
            } else {
                break
            }
        }
        result
    }
}
