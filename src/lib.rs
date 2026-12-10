mod buffer;
mod token;
mod tokenizer;
mod node;
mod parser;
mod syntax;
mod stdlib;
mod runtime;
mod types;
mod instruction;
mod traverse;
mod analysis;
mod codegen;
mod debug;
mod error;

pub use lib::*;

mod lib {
    use {
        std::{
            collections::HashMap,
            rc::Rc,
        },
        super::{
            *,
            buffer::Buffer,
            tokenizer::Tokenizer,
            parser::Parser,
            runtime::Runtime,
            analysis::Analysis,
            node::{Node, NodeType},
            types::Type,
            debug::DebugLog,
            codegen::{CodeGenerator, Generate},
        },
    };

    pub type Error = Box<dyn std::error::Error>;
    pub type Result<T> = std::result::Result<T, Error>;
    pub type Integer = i64;
    pub type Float = f64;

    fn parse(
            #[allow(unused)]
            debug_log: DebugLog,
            string: String) -> Result<Node> {
        let buffer = Buffer::new(string.chars().collect());
        let mut tokenizer = Tokenizer::new(buffer);

        let (tokens, metas) = match tokenizer.tokenize() {
            Ok((tokens, metas)) => (tokens, metas),
            Err(err) => {
                return Err(format!(
                    "syntax error at {}:{}: {err}",
                    tokenizer.row+1,
                    tokenizer.col+1
                ).into())
            }
        };

        #[cfg(feature = "debug-logging")]
        {
            debugln!(debug_log, "tokens:");
            for (token, meta) in tokens.iter().zip(&metas) {
                let pos = format!("{}:{}", meta.row+1, meta.col+1);
                debugln!(debug_log, "\t{pos:5} {token:?}");
            }
        }

        let metas = Rc::new(metas);

        let tokens = Buffer::new(tokens.into());
        let mut parser = Parser::new(tokens, metas.clone());

        let block = match parser.parse() {
            Ok(block) => block,
            Err(err) => {
                let meta = &metas.get(parser.tokens.i).unwrap_or_else(||
                    &metas[metas.len()-1]);
                return Err(format!(
                    "syntax error at {}:{}: {err}",
                    meta.row+1,
                    meta.col+1
                ).into())
            }
        };

        debugln!(debug_log, "nodes:\n{block:#?}");

        Ok(block)
    }

    pub fn run() -> Result<()> {
        let [_, path]: [String; 2] = std::env::args()
            .collect::<Vec<_>>().try_into()
            .unwrap_or_else(|_| panic!("expected 1 argument!"));

        let string = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("could not read file {path}: {e}"));

        let debug_log = debug::open_file().expect("could not open log file");
        debugln!(debug_log, "{path}");

        #[cfg(feature = "debug-logging")]
        {
            use {
                std::mem::size_of,
                crate::{
                    types::{Value, FunctionSignature},
                    instruction::Instruction,
                },
            };
            debugln!(debug_log, "sizes in bytes:");
            debugln!(debug_log, "\tType: {}", size_of::<Type>());
            debugln!(debug_log, "\tValue: {}", size_of::<Value>());
            debugln!(debug_log, "\tInstruction: {}", size_of::<Instruction>());
            debugln!(debug_log, "\tFunctionSignature: {}", size_of::<FunctionSignature>());
        }

        let mut block = parse(debug_log.clone(), string)?;
        let builtins = stdlib::get_builtins();
        let mut analysis = Analysis::default();
        let mut functions = HashMap::new();
        let main_function = analysis.next_id();
        assert_eq!(main_function, 0);
        functions.insert(main_function, Vec::new());
        let mut initial_scope = HashMap::new();

        for (ident, (func, sig)) in builtins {
            let id = analysis.next_id();
            debugln!(debug_log, "assign id: builtin {ident} -> {id}");
            initial_scope.insert(ident, id);
            functions.insert(id, func);
            analysis.types.insert(id, Type::Function(Box::new(sig)));
        }

        let analysis = analysis::execute(
            debug_log.clone(),
            &mut block,
            initial_scope,
            analysis
        )?;

        debugln!(debug_log, "{analysis:#?}");

        if !analysis.errors.is_empty() {
            for (location, error) in &analysis.errors {
                if let Some((row, col)) = location {
                    eprintln!("error at {}:{}: {error}", row+1, col+1);
                } else {
                    eprintln!("error: {error}");
                }
            }
            return Err(format!(
                "aborting execution due to above {} errors.",
                analysis.errors.len()
            ).into())
        }

        let mut generator = CodeGenerator::new(debug_log.clone(), functions, analysis);
        let NodeType::Block(block) = block.node else { panic!() };
        block.generate(&mut generator)?;
        generator.do_final()?;

        #[cfg(feature = "debug-logging")]
        {
            for (i, func) in &generator.functions {
                debugln!(debug_log, "function {i}:");
                for i in 0..func.len() {
                    debugln!(debug_log, "\t{i:>2}: {:?}", func[i]);
                }
            }
        }

        let mut runtime = Runtime::new(debug_log.clone(), generator.functions);
        runtime.call(main_function);

        Ok(())
    }
}
