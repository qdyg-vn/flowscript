use std::{fmt, process::exit};
use crate::builtins::Builtin;
use crate::symbol_table::FunctionInformation;
use crate::token::Token;
use crate::value::{Kind, KindDisplay, Tag, Value};

#[derive(Default)]
pub struct ErrorHandler {
    pub errors: Vec<Error>,
}

impl ErrorHandler {
    pub fn fatal(&mut self, error: Error) -> ! {
        println!("{}", error);
        exit(1)
    }

    pub fn report_exit(&mut self) -> ! {
        for error in &self.errors {
            println!("{}", error)
        }
        exit(1)
    }

    pub fn push_error<E>(&mut self, error: E) where E: Into<Error> {
        self.errors.push(error.into())
    }
}

#[derive(Debug)]
pub enum Error {
    LexicalError(LexicalError),
    SyntaxError(SyntaxError),
    SemanticError(SemanticError),
    RuntimeError(RuntimeError),
    TypeError(TypeError),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::LexicalError(error) => write!(formatter, "{}", error),
            Self::SyntaxError(error) => write!(formatter, "{}", error),
            Self::SemanticError(error) => write!(formatter, "{}", error),
            Self::RuntimeError(error) => write!(formatter, "{}", error),
            Self::TypeError(error) => write!(formatter, "{}", error),
        }
    }
}

impl From<LexicalError> for Error {
    fn from(error: LexicalError) -> Self {
        Self::LexicalError(error)
    }
}

impl From<SyntaxError> for Error {
    fn from(error: SyntaxError) -> Self {
        Self::SyntaxError(error)
    }
}

impl From<SemanticError> for Error {
    fn from(error: SemanticError) -> Self {
        Self::SemanticError(error)
    }
}

impl From<RuntimeError> for Error {
    fn from(error: RuntimeError) -> Self {
        Self::RuntimeError(error)
    }
}

impl From<TypeError> for Error {
    fn from(error: TypeError) -> Self {
        Self::TypeError(error)
    }
}

#[derive(Debug)]
pub struct LexicalError {
    pub line: usize,
    pub column: usize,
    pub kind: LexicalErrorType,
}


impl fmt::Display for LexicalError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let code = match &self.kind {
            LexicalErrorType::InvalidCharacter(_) => 1,
            LexicalErrorType::DecimalPoints(_) => 2,
            LexicalErrorType::MissingClosingQuote(_) => 3,
            LexicalErrorType::MultipleUnderscores(_) => 4,
            LexicalErrorType::FloatRelativeReferences(_) => 5,
            LexicalErrorType::InvalidUTF8Character => 6,
        };
        writeln!(formatter, "\x1b[31;1m[Error FSCC1{:0>3}]\x1b[0m {}", code, self.kind)?;
        write!(formatter, "\x1b[38;2;143;255;46m  --> Line: {} Column: {}\n\x1b[0m", self.line, self.column)
    }
}

#[derive(Debug)]
pub enum LexicalErrorType {
    InvalidCharacter(String),
    DecimalPoints(String),
    MissingClosingQuote(String),
    MultipleUnderscores(String),
    FloatRelativeReferences(String),
    InvalidUTF8Character,
}

impl fmt::Display for LexicalErrorType {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::InvalidCharacter(character) => write!(formatter, "Invalid character: {}", character),
            Self::DecimalPoints(number) => write!(formatter, "Multiple decimal points: {}", number),
            Self::MissingClosingQuote(string) => write!(formatter, "Missing closing quote: {}", string),
            Self::MultipleUnderscores(string) => write!(formatter, "A relative reference can only have one underscore: {}", string),
            Self::FloatRelativeReferences(string) => write!(formatter, "Relative references cannot have x or y as floats: {}", string),
            Self::InvalidUTF8Character => write!(formatter, "Invalid UTF8 character"),
        }
    }
}

#[derive(Debug)]
pub struct SyntaxError {
    pub line: usize,
    pub column: usize,
    pub kind: SyntaxErrorType,
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let code = match &self.kind {
            SyntaxErrorType::UnimplementedToken(_) => 1,
            SyntaxErrorType::MissingFunctionName => 2,
            SyntaxErrorType::RedundantFunctionDefinition => 3,
            SyntaxErrorType::MissingLeftParen => 4,
            SyntaxErrorType::MissingLeftBrace => 5,
            SyntaxErrorType::NoStationBeforePipeline => 6,
            SyntaxErrorType::NoStationAfterPipeline => 7,
            SyntaxErrorType::MissingTypeIdentity => 8,
            SyntaxErrorType::MissingCondition => 9,
            SyntaxErrorType::MissingRightParen => 10,
            SyntaxErrorType::MissingEndKeyword => 11,
            SyntaxErrorType::MissingRightBracket => 12,
            SyntaxErrorType::RedundantFunction => 13,
            SyntaxErrorType::InvalidTypeError => 14,
            SyntaxErrorType::MissingFunctionBody => 15,
            SyntaxErrorType::RedundantCondition => 16,
            SyntaxErrorType::MissingConditionBody => 17,
            SyntaxErrorType::MissingType(_) => 18,
            SyntaxErrorType::MissingDoKeyword => 19,
            SyntaxErrorType::RedundantStruct => 20,
            SyntaxErrorType::MissingStructName => 21,
            SyntaxErrorType::MissingValue(_) => 22,
            SyntaxErrorType::MissingFieldName => 23,
            SyntaxErrorType::RedundantFieldAccess => 24,
            SyntaxErrorType::RedundantStructInstantiation => 25,
            SyntaxErrorType::ExpectedIdentifier(_) => 26,
        };
        writeln!(formatter, "\x1b[31;1m[Error FSCC3{:0>3}]\x1b[0m {}", code, self.kind)?;
        write!(formatter, "\x1b[38;2;143;255;46m  --> Line: {} Column: {}\n\x1b[0m", self.line, self.column)
    }
}

#[derive(Debug)]
pub enum SyntaxErrorType {
    UnimplementedToken(Token),
    MissingFunctionName,
    RedundantFunctionDefinition,
    MissingLeftParen,
    MissingLeftBrace,
    NoStationBeforePipeline,
    NoStationAfterPipeline,
    MissingTypeIdentity,
    MissingCondition,
    MissingRightParen,
    MissingEndKeyword,
    MissingRightBracket,
    RedundantFunction,
    InvalidTypeError,
    MissingFunctionBody,
    RedundantCondition,
    MissingConditionBody,
    MissingType(String),
    MissingDoKeyword,
    RedundantStruct,
    MissingStructName,
    MissingValue(String),
    MissingFieldName,
    RedundantFieldAccess,
    RedundantStructInstantiation,
    ExpectedIdentifier(Token),
}

impl fmt::Display for SyntaxErrorType {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::UnimplementedToken(token) => write!(formatter, "Unimplemented token: {:?}", token),
            Self::MissingFunctionName => write!(formatter, "Function needs a name!"),
            Self::RedundantFunctionDefinition => write!(formatter, "There is one redundant function definition"),
            Self::MissingLeftParen => write!(formatter, "Behind operator needs a left paren!"),
            Self::MissingLeftBrace => write!(formatter, "Behind condition needs a left brace!"),
            Self::NoStationBeforePipeline => write!(formatter, "There is no station before pipeline!"),
            Self::NoStationAfterPipeline => write!(formatter, "There is no station after pipeline!"),
            Self::MissingTypeIdentity => write!(formatter, "Missing type in declaration"),
            Self::MissingCondition => write!(formatter, "The conditional expression is empty!"),
            Self::MissingRightParen => write!(formatter, "Behind function arguments needs a right paren!"),
            Self::MissingEndKeyword => write!(formatter, "Missing 'end' after function body!"),
            Self::MissingRightBracket => write!(formatter, "Behind array elements needs a right bracket!"),
            Self::RedundantFunction => write!(formatter, "There is one redundant function"),
            Self::InvalidTypeError => write!(formatter, "Behind ':' needs a valid kind!"),
            Self::MissingFunctionBody => write!(formatter, "Function needs a body!"),
            Self::RedundantCondition => write!(formatter, "There is one redundant condition"),
            Self::MissingConditionBody => write!(formatter, "Condition needs a body!"),
            Self::MissingDoKeyword => write!(formatter, "Missing 'do' after function arguments!"),
            Self::MissingType(name) => write!(formatter, "Missing kind for parameter '{}'", name),
            Self::RedundantStruct => write!(formatter, "There is one redundant struct"),
            Self::MissingStructName => write!(formatter, "Struct needs a name!"),
            Self::MissingValue(name) => write!(formatter, "Missing value for field {}", name),
            Self::MissingFieldName => write!(formatter, "Missing field name!"),
            Self::RedundantFieldAccess => write!(formatter, "There is one redundant field access"),
            Self::RedundantStructInstantiation => write!(formatter, "There is one redundant struct instantiation"),
            Self::ExpectedIdentifier(token) => write!(formatter, "Expected identifier found {:?}", token),
        }
    }
}

#[derive(Debug)]
pub struct SemanticError {
    pub line: usize,
    pub column: usize,
    pub kind: SemanticErrorType
}

impl fmt::Display for SemanticError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let code = match &self.kind {
            SemanticErrorType::UndefinedIdentifier(_) => 1,
            SemanticErrorType::DuplicateParameter(_) => 2,
            SemanticErrorType::NegativeXCoordinate(_) => 3,
            SemanticErrorType::MissingStation(_) => 4,
            SemanticErrorType::RelativeReferenceNotInPipeline => 5,
            SemanticErrorType::DuplicateFunctionDefinition => 6,
            SemanticErrorType::DuplicateStructDefinition => 7,
            SemanticErrorType::NoFieldFound { .. } => 8,
            SemanticErrorType::MissingField { .. } => 9,
            SemanticErrorType::GenericArityMismatch { .. } => 10,
        };
        writeln!(formatter, "\x1b[31;1m[Error FSCC5{:0>3}]\x1b[0m {}", code, self.kind)?;
        write!(formatter, "\x1b[38;2;143;255;46m  --> Line: {} Column: {}\n\x1b[0m", self.line, self.column)
    }
}

#[derive(Debug)]
pub enum SemanticErrorType {
    UndefinedIdentifier(String),
    DuplicateParameter(String),
    NegativeXCoordinate(u16),
    MissingStation(u16),
    RelativeReferenceNotInPipeline,
    DuplicateFunctionDefinition,
    DuplicateStructDefinition,
    NoFieldFound {
        struct_name: String,
        field_name: String,
    },
    MissingField {
        struct_name: String,
        field_name: String,
    },
    GenericArityMismatch {
        name: String,
        expected_arity: usize,
        found_arity: usize,
    },
}

impl fmt::Display for SemanticErrorType {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::UndefinedIdentifier(name) => write!(formatter, "Cannot find {} in symbol table", name),
            Self::DuplicateParameter(name) => write!(formatter, "Identifier '{}' is bound more than once", name),
            Self::NegativeXCoordinate(x) => write!(formatter, "x must be positive when y is zero: {}", x),
            Self::MissingStation(x) => write!(formatter, "There is no station at position {}", x),
            Self::RelativeReferenceNotInPipeline => write!(formatter, "Cannot use relative reference outside a pipeline"),
            Self::DuplicateFunctionDefinition => write!(formatter, "Duplicate definition of function"),
            Self::DuplicateStructDefinition => write!(formatter, "Duplicate definition of struct"),
            Self::NoFieldFound { struct_name: structure, field_name: field } => write!(formatter, "Struct {} has no field named: {}", structure, field),
            Self::MissingField { struct_name: structure, field_name: field } => write!(formatter, "Struct {} missing field {}", structure, field),
            Self::GenericArityMismatch { name, expected_arity, found_arity } => write!(formatter, "{} takes {} generic argument but {} generic arguments were supplied", name, expected_arity, found_arity),
        }
    }
}

#[derive(Debug)]
pub struct RuntimeError {
    pub kind: RuntimeErrorType,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let code = match &self.kind {
            RuntimeErrorType::OutOfBounds(_, _) => 1,
            RuntimeErrorType::InsufficientOperands { .. } => 2,
            RuntimeErrorType::ParseError { .. } => 3,
            RuntimeErrorType::ArityMismatch { .. } => 4,
            RuntimeErrorType::NotSequence(_) => 5,
            RuntimeErrorType::TypeMismatch { .. } => 6,
            RuntimeErrorType::InvalidUnaryOperand(_) => 7,
        };
        writeln!(formatter, "\x1b[31;1m[Error FSCC7{:0>3}]\x1b[0m {}", code, self.kind)
    }
}

#[derive(Debug)]
pub enum RuntimeErrorType {
    OutOfBounds(usize, usize),
    InsufficientOperands {
        function: String,
        min_arity: usize,
    },
    ParseError {
        value: String,
        kind: Kind,
    },
    ArityMismatch {
        function: String,
        expected_arity: usize,
        found_arity: usize,
    },
    NotSequence(Value),
    TypeMismatch {
        expected_kind: Kind,
        found_kind: Kind,
    },
    InvalidUnaryOperand(String),
}

impl fmt::Display for RuntimeErrorType {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::OutOfBounds(start, end) => write!(formatter, "Stack out of bounds: start {} end {}", start, end),
            Self::InsufficientOperands { function, min_arity } => write!(formatter, "{} requires at least {} operand", function, min_arity),
            Self::ParseError { value, kind } => write!(formatter, "Cannot convert {} to {}", value, kind),
            Self::ArityMismatch { function, expected_arity, found_arity } => write!(formatter, "{} expects {} arguments, but got {}", function, expected_arity, found_arity),
            Self::NotSequence(station) => write!(formatter, "{} is not a sequence", station),
            Self::TypeMismatch { expected_kind, found_kind } => write!(formatter, "Expected {} found {}", expected_kind, found_kind),
            Self::InvalidUnaryOperand(message) => write!(formatter, "{}", message),
        }
    }
}

#[derive(Debug)]
pub struct TypeError {
    pub line: usize,
    pub column: usize,
    pub kind: TypeErrorType
}

impl fmt::Display for TypeError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let code = match &self.kind {
            TypeErrorType::NotSequence(_) => 1,
            TypeErrorType::TypeMismatch { .. } => 2,
            TypeErrorType::InvalidOperand(_) => 3,
            TypeErrorType::InvalidUnaryOperand(_) => 4,
            TypeErrorType::AssignTypeMismatch { .. } => 5,
            TypeErrorType::ArityMismatch { .. } => 6,
            TypeErrorType::NotAFunction(_) => 7,
            TypeErrorType::NoBuiltinFunctionFound { .. } => 8,
            TypeErrorType::NotAStruct(_) => 9,
            TypeErrorType::InvalidTypeError(_) => 10,
            TypeErrorType::TagMismatch { .. } => 11,
            TypeErrorType::AmbiguousFunctionCall(_) => 12,
            TypeErrorType::InsufficientOperands { .. } => 13,
            TypeErrorType::NoFunctionFound { .. } => 14,
        };
        writeln!(formatter, "\x1b[31;1m[Error FSCC8{:0>3}]\x1b[0m {}", code, self.kind)?;
        write!(formatter, "\x1b[38;2;143;255;46m  --> Line: {} Column: {}\n\x1b[0m", self.line, self.column)
    }
}

#[derive(Debug)]
pub enum TypeErrorType {
    NotSequence(Value),
    TypeMismatch {
        expected_kind: KindDisplay,
        found_kind: KindDisplay,
    },
    InvalidOperand(String),
    InvalidUnaryOperand(String),
    AssignTypeMismatch {
        found_kind: KindDisplay,
        expected_kind: KindDisplay,
    },
    ArityMismatch {
        function: String,
        expected_arity: usize,
        found_arity: usize,
    },
    NotAFunction(String),
    NoBuiltinFunctionFound {
        arguments: Vec<KindDisplay>,
        function: Builtin,
    },
    NotAStruct(String),
    InvalidTypeError(String),
    TagMismatch {
        expected_tag: Tag,
        found_tag: Tag,
    },
    AmbiguousFunctionCall(u32),
    InsufficientOperands {
        function: String,
        min_arity: usize,
    },
    NoFunctionFound {
        name: String,
        arguments: Vec<KindDisplay>,
        signatures: Vec<FunctionInformation>,
    },
}

impl fmt::Display for TypeErrorType {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NotSequence(station) => write!(formatter, "{} is not a sequence", station),
            Self::TypeMismatch { expected_kind, found_kind } => write!(formatter, "Expected {} found {}", expected_kind, found_kind),
            Self::InvalidOperand(message) | Self::InvalidUnaryOperand(message) => write!(formatter, "{}", message),
            Self::AssignTypeMismatch { found_kind, expected_kind } => write!(formatter, "Type {} is not assignable to type {}", found_kind, expected_kind),
            Self::ArityMismatch { function, expected_arity, found_arity } => write!(formatter, "{} expects {} arguments, but got {}", function, expected_arity, found_arity),
            Self::NotAFunction(name) => write!(formatter, "{} is not a function", name),
            Self::NoBuiltinFunctionFound { arguments, function } => {
                write!(formatter, "No function found that matches the given argument kinds: ")?;
                write!(formatter, "(")?;
                for (index, element) in arguments.iter().enumerate() {
                    if index > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{}", element)?;
                }
                writeln!(formatter, ")")?;
                write!(formatter, "{}", function)
            }
            Self::NotAStruct(name) => write!(formatter, "{} is not a struct", name),
            Self::InvalidTypeError(identifier) => write!(formatter, "{} is not a valid type", identifier),
            Self::TagMismatch { found_tag, expected_tag } => write!(formatter, "Expected {} found {}", expected_tag, found_tag),
            Self::AmbiguousFunctionCall(index) => write!(formatter, "Function {} has ambiguous call", index),
            Self::InsufficientOperands { function, min_arity } => write!(formatter, "{} requires at least {} operand", function, min_arity),
            Self::NoFunctionFound { name, arguments, signatures } => {
                write!(formatter, "No function found that matches the given argument kinds: ")?;
                write!(formatter, "(")?;
                for (index, element) in arguments.iter().enumerate() {
                    if index > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{}", element)?;
                }
                writeln!(formatter, ")")?;
                for (index, signature) in signatures.iter().enumerate() {
                    if index > 0 {
                        writeln!(formatter)?;
                    }
                    write!(formatter, "fun {} {}", name, signature)?
                }
                Ok(())
            }
        }
    }
}
