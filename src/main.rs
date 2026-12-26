use std::env;
use flowscript::error_handler::ErrorHandler;
use flowscript::lexer::Lexer;
use flowscript::parser::Parser;
use flowscript::reader::{FileReader, Repl, SourceCode};
use flowscript::optimizer::Optimizer;
use flowscript::symbol_table::SymbolTable;
use flowscript::resolver::Resolver;
use flowscript::type_checker::TypeChecker;
use flowscript::constants_pool::ConstantsPool;
use flowscript::emitter::Emitter;
use flowscript::memory::Memory;
use flowscript::assembler::Assembler;
use flowscript::program_metadata::ProgramMetadata;
use flowscript::virmac::VirMac;

fn main() {
    let mut args: Vec<String> = env::args().collect();
    match args.len() {
        1 => repl(),
        2 => read_file(args.pop().unwrap()),
        _ => {
            println!("Usage: fscc [script]");
            std::process::exit(64);
        }
    }
}

fn repl() {
    while let Some(Ok(source_code)) = Repl.next() {
        run(source_code)
    }
}

fn read_file(path: String) {
    match FileReader::new(path).next() {
        Some(Ok(source_code)) => run(source_code),
        Some(Err(error)) => todo!(),
        _ => unreachable!()
    }
}

fn run(source_code: SourceCode) {
    let error_handler = ErrorHandler::default();
    let memory = Memory::new();
    let lexer = Lexer::new(source_code, error_handler);
    let (tokens, source_code, error_handler) = lexer.lexing();
    let parser = Parser::new(tokens, source_code, error_handler);
    let (nodes, source_code, error_handler) = parser.parse();
    let program_metadata = ProgramMetadata::default();
    let symbol_table = SymbolTable::with_builtins();
    let resolver = Resolver::new(source_code, error_handler, symbol_table, program_metadata);
    let resolver_output = resolver.resolve(nodes);
    let optimizer = Optimizer::new(resolver_output.error_handler);
    let (ast, error_handler) = optimizer.optimizer(resolver_output.ast);
    let constants_pool = ConstantsPool::new(resolver_output.program_metadata.get_functions_length());
    let type_checker = TypeChecker::new(resolver_output.source_code, error_handler, resolver_output.program_metadata);
    let (error_handler, typed_ast) = type_checker.checker(ast);
    let emitter = Emitter::new(constants_pool);
    let constants_pool = emitter.emit(typed_ast);
    let asm = Assembler::new(memory, constants_pool);
    let vm_config = asm.assemble_map();
    let mut virmac = VirMac::new(vm_config, error_handler);
    virmac.execute();
}