use crate::error_handler::{ErrorHandler, LexicalError, LexicalErrorType};
use crate::reader::SourceCode;
use crate::token::{Token, TokenType};

pub struct Lexer {
    source_code: SourceCode,
    position: usize,
    error_handler: ErrorHandler,
}

impl Lexer {
    pub fn new(source_code: SourceCode, error_handler: ErrorHandler) -> Self {
        Self {
            source_code,
            position: 0,
            error_handler,
        }
    }

    fn peek(&self, steps: usize) -> Option<u8> {
        self.source_code.bytes.get(self.position + steps).cloned()
    }

    fn advance(&mut self, steps: usize) -> Option<u8> {
        if let Some(byte) = self.peek(steps) {
            if byte == b'\n' { self.source_code.line_starts.push(self.position + steps + 1)}
            self.position += steps + 1;
            return Some(byte)
        }
        None
    }

    pub fn lexing(mut self) -> (Vec<Token>, SourceCode, ErrorHandler) {
        let mut tokens = Vec::new();
        loop {
            let start = self.position;
            let Some(byte) = self.advance(0) else { break };
            let Some(token) = (match byte {
                b'"' | b'\'' => self.string_collector(start, byte),
                b'0'..=b'9' => self.number_collector(start),
                b' ' | b'\t' | b'\n' | b',' => continue,
                b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'+' | b'-' | b'*' | b'/' | b'>' | b'<' | b'=' | b'?' | b'!' => self.identifier_collector(start, byte),
                b'(' => Some(Token::new(start, start + 1, TokenType::LeftParen)),
                b')' => Some(Token::new(start, start + 1, TokenType::RightParen)),
                b'{' => Some(Token::new(start, start + 1, TokenType::LeftBrace)),
                b'}' => Some(Token::new(start, start + 1, TokenType::RightBrace)),
                b'[' => Some(Token::new(start, start + 1, TokenType::LeftBracket)),
                b']' => Some(Token::new(start, start + 1, TokenType::RightBracket)),
                b':' => Some(Token::new(start, start + 1, TokenType::Colon)),
                b'.' => Some(Token::new(start, start + 1, TokenType::Dot)),
                b'#' => { self.skip_comment(); continue },
                _ => {
                    let bytes_needed = match byte {
                        one_byte if one_byte & 0b1000_0000 == 0 => 1,
                        two_bytes if two_bytes & 0b1110_0000 == 0b1100_0000 => 2,
                        three_bytes if three_bytes & 0b1111_0000 == 0b1110_0000 => 3,
                        four_bytes if four_bytes & 0b1111_1000 == 0b1111_0000 => 4,
                        _ => unreachable!()
                    };
                    let mut bytes = vec![byte];
                    for _ in 1..bytes_needed {
                        match self.advance(0) {
                            Some(continuation_byte) => bytes.push(continuation_byte),
                            None => {
                                self.error_pusher(start, LexicalErrorType::InvalidUTF8Character);
                                break
                            },
                        }
                    }
                    self.error_pusher(start, LexicalErrorType::InvalidCharacter(String::from_utf8(bytes).unwrap()));
                    continue;
                }
            }) else { continue };
            tokens.push(token);
        }
        if !self.error_handler.errors.is_empty() { self.error_handler.report_exit() }
        (tokens, self.source_code, self.error_handler)
    }

    fn string_collector(&mut self, quotation_index: usize, quotation_mark: u8) -> Option<Token> {
        let start = quotation_index + 1;
        let mut end = self.source_code.bytes.len();
        loop {
            match self.advance(0) {
                Some(character) if character == quotation_mark => {
                    end = self.position - 1;
                    break
                },
                Some(_) => continue,
                None => {
                    let bytes = &self.source_code.bytes[start..end];
                    let code = std::str::from_utf8(bytes).unwrap().to_owned();
                    self.error_pusher(start, LexicalErrorType::MissingClosingQuote(code));
                    return None
                }
            }
        }
        let bytes = &self.source_code.bytes[start..end];
        let string = std::str::from_utf8(bytes).unwrap();
        Some(Token::new(start + 1, end, TokenType::String(string.to_owned())))
    }

    fn number_collector(&mut self, start: usize) -> Option<Token> {
        let mut has_dot = 0;
        let mut has_underscore = 0;
        while let Some(character) = self.peek(0) {
            match character {
                b'0'..=b'9' => (),
                b'.' => has_dot += 1,
                b'_' => has_underscore += 1,
                _ => break,
            }
            self.advance(0);
        }
        let end = self.position;
        let bytes = &self.source_code.bytes[start..end];
        let value = std::str::from_utf8(bytes).unwrap().to_string();
        if has_underscore > 0 && has_dot > 0 {
            self.error_pusher(start, LexicalErrorType::FloatRelativeReferences(value));
            return None
        }
        if has_underscore != 0 {
            if has_underscore > 1 {
                self.error_pusher(start, LexicalErrorType::MultipleUnderscores(value));
                return None
            }
            let mut parts = value.splitn(2, '_');
            let x = parts.next().unwrap().parse().unwrap();
            let y = parts.next().filter(|y| !y.is_empty()).unwrap_or("0").parse().unwrap();
            return Some(Token::new(start, end, TokenType::RelativeReference(x, y)))
        }
        match has_dot {
            0 => Some(Token::new(start, end, TokenType::Integer(value.parse().unwrap()))),
            1 => Some(Token::new(start, end, TokenType::Float(value.parse().unwrap()))),
            _ => { self.error_pusher(start, LexicalErrorType::DecimalPoints(value)); None },
        }
    }

    fn identifier_collector(&mut self, start: usize, character: u8) -> Option<Token> {
        if character == b'-' && matches!(self.peek(0), Some(b'>')) {
            self.advance(0);
            return Some(Token::new(start, start + 2, TokenType::Arrow))
        }
        let mut is_relative_reference = character == b'_';
        loop {
            match self.peek(0) {
                Some(b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'+' | b'*' | b'/' | b'>' | b'<' | b'=' | b'?' | b'!') => {
                    is_relative_reference = false;
                    self.advance(0);
                },
                Some(b'-') => {
                    if self.peek(1) == Some(b'>') { break }
                    is_relative_reference = false;
                    self.advance(0);
                },
                Some(b'0'..=b'9') => { self.advance(0); },
                _ => break
            }
        }
        let end = self.position;
        let bytes = &self.source_code.bytes[start..end];
        let value = std::str::from_utf8(bytes).unwrap();
        if is_relative_reference {
            let y = value.parse().unwrap_or(0);
            return Some(Token::new(start, end, TokenType::RelativeReference(1, y)))
        }
        match value {
            "fun" => Some(Token::new(start, end, TokenType::DefineFunction)),
            "if" => Some(Token::new(start, end, TokenType::If)),
            "else" => Some(Token::new(start, end, TokenType::Else)),
            "return" => Some(Token::new(start, end, TokenType::Return)),
            "true" => Some(Token::new(start, end, TokenType::Boolean(true))),
            "false" => Some(Token::new(start, end, TokenType::Boolean(false))),
            "nil" => Some(Token::new(start, end, TokenType::Nil)),
            "do" => Some(Token::new(start, end, TokenType::Do)),
            "end" => Some(Token::new(start, end, TokenType::End)),
            "struct" => Some(Token::new(start, end, TokenType::Struct)),
            "=" => Some(Token::new(start, end, TokenType::Equal)),
            _ => Some(Token::new(start, end, TokenType::Identifier(value.to_owned()))),
        }
    }

    fn skip_comment(&mut self) {
        if self.advance(0) == Some(b'#') {
            while let Some(token) = self.advance(0) {
                if token == b'#' && self.peek(0) == Some(b'#') {
                    self.advance(0);
                    break;
                }
            }
        } else {
            while let Some(token) = self.advance(0) && token != b'\n' {}
        }
    }

    fn error_pusher(&mut self, start: usize, kind: LexicalErrorType) {
        let (line, column) = self.source_code.find_line_column(start);
        self.error_handler.push_error(LexicalError { line, column, kind })
    }
}
