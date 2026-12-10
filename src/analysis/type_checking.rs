use super::*;

enum TypeSet {
    Boolean,
    Integer,
    Float,
    Other,
}

pub fn execute(
        #[allow(unused_variables)]
        debug_log: DebugLog,
        block: &mut Node,
        analysis: Rc<RefCell<Analysis>>) -> Result<()> {

    block.traverse(
        &move |node: &mut Node, mode| {
            use crate::types::{NUMERIC_TYPES, INTEGER_TYPES};
            use crate::token::OperatorType::*;

            let mut analysis = (*analysis).borrow_mut();

            if let End = mode {
                match &mut node.node {
                    NodeType::BinaryOp(bin_op) => {
                        let op_ty = bin_op.op.ty();
                        let a_ty = &bin_op.a.meta.ty;
                        let b_ty = &bin_op.b.meta.ty;

                        if op_ty == Assignment {
                            if !matches!(bin_op.a.node, NodeType::Identifier(..)) {
                                return Err(format!(
                                    "cannot assign to {:?}",
                                    bin_op.a
                                ).into())
                            }

                        } else if a_ty == b_ty {
                            let ty = a_ty;

                            let ty_set =
                                if *ty == Type::Bool {
                                    TypeSet::Boolean
                                } else if INTEGER_TYPES.contains(ty) {
                                    TypeSet::Integer
                                } else if NUMERIC_TYPES.contains(ty) {
                                    TypeSet::Float
                                } else {
                                    TypeSet::Other
                                };

                            node.meta.ty = match (op_ty, ty_set) {
                                (Arithmetic, TypeSet::Integer) |
                                (Arithmetic, TypeSet::Float)
                                    => ty.clone(),
                                (Equality, _) |
                                (Comparison, TypeSet::Integer) |
                                (Comparison, TypeSet::Float) |
                                (Boolean, TypeSet::Boolean)
                                    => Type::Bool,
                                (Range, TypeSet::Integer)
                                    // TODO fix
                                    => Type::Unknown,
                                _ => {
                                    let op = bin_op.op.clone();
                                    let ty = ty.clone();
                                    analysis.error(
                                        Some(node),
                                        OperatorInvalidType(op, ty)
                                    );
                                    return Ok(())
                                }
                            };

                        } else {
                            let a_ty = a_ty.clone();
                            let b_ty = b_ty.clone();
                            let op = bin_op.op.clone();
                            analysis.error(
                                Some(node),
                                OperatorTypeMismatch(op, a_ty, b_ty)
                            );
                        }
                    }
                    NodeType::UnaryOp(_un_op) => {
                        // TODO improve
                        node.meta.ty = Type::Bool;
                    }
                    NodeType::DefineVariable(ident, node) => {
                        if let Some(id) = ident.as_id_checked() {
                            analysis.types.insert(*id, node.meta.ty.clone());
                        }
                    }
                    NodeType::DefineFunction(_, _, return_type, block) => {
                        let ty = block.meta.ty.clone();
                        let return_type = return_type.clone();
                        if ty != return_type {
                            analysis.error(
                                Some(node),
                                InvalidReturnValue(return_type, ty)
                            );
                        }
                    }
                    NodeType::Identifier(ident) => {
                        if let Some(id) = ident.as_id_checked() {
                            node.meta.ty = analysis.get_type_checked(id);
                        }
                    }
                    NodeType::Block(block) => {
                        if !block.return_last {
                            node.meta.ty = Type::Null;
                        } else {
                            if block.nodes.len() == 0 {
                                node.meta.ty = Type::Null;
                            } else {
                                node.meta.ty = block.nodes[block.nodes.len()-1]
                                    .meta.ty.clone();
                            }
                        }
                    }
                    NodeType::ParenArgs(callable, args) => {
                        let NodeType::Identifier(ref id) = callable.node else {
                            panic!()
                        };
                        let Some(id) = id.as_id_checked() else {
                            return Ok(())
                        };
                        let ty = analysis.get_type_checked(id);
                        let Type::Function(sig) = ty else {
                            return if ty == Type::Unknown {
                                Ok(())
                            } else {
                                Err(format!("expected function, found {ty:?}").into())
                            }
                        };
                        let num_args = sig.num_args();
                        if num_args != args.len() {
                            let args_len = args.len();
                            analysis.error(
                                Some(&node),
                                InvalidArgumentCount(num_args, args_len)
                            );
                            return Ok(())
                        }
                        for i in 0..(args.len()) {
                            let exp_ty = sig.0[i].clone();
                            let giv_ty = args[i].meta.ty.clone();
                            if exp_ty != Type::Any && exp_ty != giv_ty {
                                analysis.error(
                                    Some(&node),
                                    InvalidArgumentType(
                                        i + 1,
                                        exp_ty,
                                        giv_ty,
                                    )
                                );
                                return Ok(())
                            }
                        }
                        node.meta.ty = sig.1.clone();
                    }
                    _ => {}
                }
            }

            Ok(())
        }
    )?;

    Ok(())
}
