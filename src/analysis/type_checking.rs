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
                match node {
                    Node::BinaryOp(bin_op, meta) => {
                        let op_ty = bin_op.op.ty();
                        let a_ty = &bin_op.a.meta().ty;
                        let b_ty = &bin_op.b.meta().ty;

                        if op_ty == Assignment {
                            return if let Node::Identifier(..) = bin_op.a {
                                Ok(())
                            } else {
                                Err(format!(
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

                            meta.ty = match (op_ty, ty_set) {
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
                            return Ok(())
                        }
                    }
                    Node::UnaryOp(_un_op, meta) => {
                        // TODO improve
                        meta.ty = Type::Bool;
                    }
                    Node::DefineVariable(ident, node, _) => {
                        if let Some(id) = ident.as_id_checked() {
                            analysis.types.insert(*id, node.meta().ty.clone());
                        }
                    }
                    Node::DefineFunction(_, _, return_type, block, _) => {
                        let ty = block.meta().ty.clone();
                        let return_type = return_type.clone();
                        if ty != return_type {
                            analysis.error(
                                Some(node),
                                InvalidReturnValue(return_type, ty)
                            );
                        }
                    }
                    Node::Identifier(ident, meta) => {
                        if let Some(id) = ident.as_id_checked() {
                            meta.ty = analysis.types[id].clone();
                        }
                    }
                    Node::Block(block, meta) => {
                        if !block.return_last {
                            meta.ty = Type::Null;
                        } else {
                            if block.nodes.len() == 0 {
                                meta.ty = Type::Null;
                            } else {
                                meta.ty = block.nodes[block.nodes.len()-1]
                                    .meta().ty.clone();
                            }
                        }
                    }
                    Node::ParenArgs(node, args, meta) => {
                        let Node::Identifier(id, _) = &**node else {
                            return Err("expected identifier".into())
                        };
                        let Some(id) = id.as_id_checked() else {
                            return Ok(())
                        };
                        let ty = &analysis.types[id];
                        let Type::Function(sig) = ty else {
                            return Err("expected function".into())
                        };
                        let num_args = sig.num_args();
                        if num_args != args.len() {
                            analysis.error(
                                Some(node),
                                InvalidArgumentCount(num_args, args.len())
                            );
                            return Ok(())
                        }
                        for i in 0..(args.len()) {
                            let exp_ty = sig.0[i].clone();
                            let giv_ty = &args[i].meta().ty;
                            if exp_ty != Type::Any && exp_ty != *giv_ty {
                                analysis.error(
                                    Some(node),
                                    InvalidArgumentType(
                                        i + 1,
                                        exp_ty,
                                        giv_ty.clone()
                                    )
                                );
                                return Ok(())
                            }
                        }
                        meta.ty = sig.1.clone();
                    }
                    _ => {}
                }
            }

            Ok(())
        }
    )?;

    Ok(())
}
