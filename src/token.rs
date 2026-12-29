#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub kind: TokenType,
}

impl Token {
    pub fn new(start: usize, end: usize, kind: TokenType) -> Token {
        Self { start, end, kind }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    Arrow,
    Boolean(bool),
    Float(f64),
    Nil,
    Identifier(String),
    Integer(i64),
    LeftParen,
    RelativeReference(u16, u16),
    RightParen,
    String(String),
    DefineFunction,
    LeftBrace,
    RightBrace,
    If,
    Else,
    Return,
    LeftBracket,
    RightBracket,
    Colon,
    Struct,
    Equal,
    Dot,
}
