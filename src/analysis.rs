mod assign_ids;
mod type_checking;

use {
    std::{
        collections::HashMap,
        rc::Rc,
        cell::RefCell,
    },
    crate::{
        Result,
        debug::*,
        traverse::TraverseMode::*,
        types::{Type, FunctionSignature},
        node::{Node, NodeType, Location, Identifier},
        error::AnalysisError::{self, *},
    },
};

#[derive(Default, Debug)]
pub struct Analysis {
    pub types: HashMap<usize, Type>,
    pub local_ids: HashMap<usize, usize>,
    pub errors: Vec<(Location, AnalysisError)>,
    next_id: usize,
}

impl Analysis {
    pub fn next_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn error(&mut self, node: Option<&Node>, error: AnalysisError) {
        // TODO remove Option from `node` argument
        if error.is_invalid() {
            return
        }
        let location = if let Some(node) = node {
            node.meta.location
        } else {
            None
        };
        // insertion sort:
        // order errors by row number, lowest to highest
        if let Some(location) = location {
            for (i, (other_location, _)) in self.errors.iter().enumerate() {
                if let Some(other_location) = other_location {
                    if location.0 > other_location.0 {
                        continue
                    }
                }
                self.errors.insert(i, (Some(location), error));
                return
            }
        }
        self.errors.push((location, error));
    }

    pub fn get_type_checked(&self, id: &usize) -> Type {
        self.types.get(id).cloned().unwrap_or_else(|| Type::Unknown)
    }
}

pub fn execute(
        debug_log: DebugLog,
        block: &mut Node,
        initial_scope: HashMap<Box<str>, usize>,
        analysis: Analysis) -> Result<Analysis> {

    let analysis = Rc::new(RefCell::new(analysis));
    assign_ids::execute(debug_log.clone(), block, initial_scope, analysis.clone())?;
    type_checking::execute(debug_log, block, analysis.clone())?;
    let analysis = analysis.take();
    Ok(analysis)
}
