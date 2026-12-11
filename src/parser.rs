use crate::error_handler::{ErrorHandler, SemanticError, SemanticErrorType, SyntaxError, SyntaxErrorType};
use crate::node::{ConditionBranch, Node, NodeType, TypeExpression};
use crate::reader::SourceCode;
use crate::token::{Token, TokenType};
use crate::value::{LightValue, Value};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    source_code: SourceCode,
    error_handler: ErrorHandler,
}

impl Parser {
    pub fn new(tokens: Vec<Token>, source_code: SourceCode, error_handler: ErrorHandler) -> Self {
        Self {
            tokens,
            pos: 0,
            source_code,
            error_handler,
        }
    }

    fn advance(&mut self, steps: usize) -> Option<Token> {
        if self.pos >= self.tokens.len() { return None }
        let token = Some(self.tokens[self.pos].clone());
        self.pos += steps;
        token
    }

    fn peek(&mut self) -> Option<Token> {
        if self.pos >= self.tokens.len() { None }
        else { Some(self.tokens[self.pos].clone()) }
    }

    fn last_index(&self) -> usize {
        for item in self.tokens.iter().rev() {
            if matches!(item, Token {start: _, end: _, kind: _}) { return item.end }
        }
        0
    }

    pub fn parse(mut self) -> (Vec<Node>, SourceCode, ErrorHandler) {
        let mut nodes = Vec::new();
        while let Some(token) = self.advance(1) {
            if let Some(node) = self.parse_pipeline(token) {
                nodes.push(node);
            }
        }
        if !self.error_handler.errors.is_empty() { self.error_handler.report_exit() }
        (nodes, self.source_code, self.error_handler)
    }

    fn dispatch_node(&mut self, token: Token) -> Option<Node> {
        match token.kind {
            TokenType::Integer(number) => Some(Node { start: token.start, end: token.end, kind: NodeType::Literal(LightValue::Integer(number)) }),
            TokenType::Float(number) => Some(Node { start: token.start, end: token.end, kind: NodeType::Literal(LightValue::Float(number)) }),
            TokenType::Boolean(boolean) => Some(Node { start: token.start, end: token.end, kind: NodeType::Literal(LightValue::Boolean(boolean)) }),
            TokenType::Nil => Some(Node { start: token.start, end: token.end, kind: NodeType::Literal(LightValue::Nil) }),
            TokenType::Identifier(identifier) => {
                let Some(next_token) = self.peek() else {
                    return Some(Node { start: token.start, end: token.end, kind: NodeType::Variable(identifier) })
                };
                match next_token.kind {
                    TokenType::LeftParen => self.parse_function(token.start, identifier),
                    TokenType::LeftBrace => self.parse_struct_instantiation(token.start, identifier),
                    TokenType::Dot => self.parse_field_access(token.start, identifier),
                    _ => Some(Node { start: token.start, end: token.end, kind: NodeType::Variable(identifier) })
                }
            },
            TokenType::String(string) => Some(Node { start: token.start, end: token.end, kind: NodeType::HeavyLiteral(Value::String(string)) }),
            TokenType::RelativeReference(x, y) => {
                if x == 0 && y == 0 {
                    let (line, column) = self.source_code.find_line_column(token.start);
                    self.error_handler.errors.push(SemanticError { line, column, kind: SemanticErrorType::NegativeXCoordinate(x) }.into());
                    return None
                }
                Some(Node { start: token.start, end: token.end, kind: NodeType::RelativeReference(x, y) })
            },
            TokenType::DefineFunction => self.parse_define_function(token.start),
            TokenType::Struct => self.parse_struct(token.start),
            TokenType::If => self.parse_condition(token.start),
            TokenType::Return => {
                let return_value = match self.advance(1) {
                    Some(token) => self.dispatch_node(token)?,
                    None => Node { start: token.end, end: token.end, kind: NodeType::Literal(LightValue::Nil) }
                };
                Some(Node { start: token.start, end: token.end, kind: NodeType::Return(Box::from(return_value)) })
            },
            TokenType::LeftBracket => self.parse_array(token.start),
            _ => { self.error_pusher(token.start, SyntaxErrorType::UnimplementedToken(token)); None }
        }
    }

    fn parse_field_access(&mut self, start: usize, name: String) -> Option<Node> {
        let mut fields_name = Vec::new();
        while let Some(token) = self.peek() && token.kind == TokenType::Dot {
            self.advance(1);
            fields_name.push(match self.peek() {
                Some(Token { kind: TokenType::Identifier(name), ..}) => { self.advance(1); name },
                Some(_) => { self.error_pusher(start, SyntaxErrorType::MissingFieldName); String::default() },
                None => { self.error_pusher(start, SyntaxErrorType::RedundantFieldAccess); return None }
            })
        }
        Some(Node { start, end: self.last_index(), kind: NodeType::FieldAccess { name, fields_name } })
    }

    fn parse_struct_instantiation(&mut self, start: usize, name: String) -> Option<Node> {
        self.advance(1);
        let mut field_names = Vec::new();
        let mut field_values = Vec::new();
        loop {
            match self.advance(1) {
                Some(Token { kind: TokenType::RightBrace, .. }) => break,
                Some(Token { kind: TokenType::Identifier(name), .. }) => {
                    if let Some(token) = self.peek() && token.kind == TokenType::Equal {
                        field_names.push(name.clone());
                        field_values.push(self.parse_mapping(name)?)
                    } else {
                        self.error_pusher(self.last_index(), SyntaxErrorType::MissingValue(name))
                    }
                }
                Some(token) => self.error_pusher(self.last_index(), SyntaxErrorType::ExpectedIdentifier(token)),
                None => { self.error_pusher(self.last_index(), SyntaxErrorType::RedundantStructInstantiation); return None }
            }
        };
        Some(Node { start, end: self.last_index(), kind: NodeType::StructInstantiation { name, field_names, field_values } })
    }
    
    fn parse_mapping(&mut self, name: String) -> Option<Node> {
        self.advance(1);
        match self.advance(1) {
            Some(token) => { Some(self.dispatch_node(token)?) },
            None => { self.error_pusher(self.last_index(), SyntaxErrorType::MissingValue(name)); None },
        }
    }

    fn parse_struct(&mut self, start: usize) -> Option<Node> {
        let name = match self.peek() {
            Some(Token { kind: TokenType::Identifier(name), ..}) => { self.advance(1); name },
            Some(_) => { self.error_pusher(start, SyntaxErrorType::MissingStructName); String::default() },
            None => { self.error_pusher(start, SyntaxErrorType::RedundantStruct); return None }
        };
        match self.peek() {
            Some(Token { kind: TokenType::RightBrace, .. }) => self.error_pusher(start, SyntaxErrorType::MissingLeftBrace),
            Some(_) => { self.advance(1); },
            None => self.error_pusher(start, SyntaxErrorType::RedundantStruct),
        };
        let mut fields = Vec::new();
        loop {
            match self.advance(1) {
                Some(Token { kind: TokenType::RightBrace, .. }) => break,
                Some(Token { start, kind: TokenType::Identifier(name), .. }) => {
                    if let Some(token) = self.peek() && token.kind == TokenType::Colon {
                        fields.push(self.parse_assignment(start, name)?)
                    } else {
                        self.error_pusher(self.last_index(), SyntaxErrorType::MissingType(name))
                    }
                }
                Some(token) => self.error_pusher(self.last_index(), SyntaxErrorType::ExpectedIdentifier(token)),
                None => { self.error_pusher(self.last_index(), SyntaxErrorType::MissingTypeIdentity); return None }
            }
        };
        Some(Node { start, end: self.last_index(), kind: NodeType::Struct { name, fields } })
    }

    fn parse_array(&mut self, start: usize) -> Option<Node> {
        let mut arguments = Vec::new();
        loop {
            match self.advance(1) {
                Some(Token { kind: TokenType::RightBracket, .. }) => break,
                Some(argument) => arguments.push(self.dispatch_node(argument)?),
                None => { self.error_pusher(start, SyntaxErrorType::MissingRightBracket); return None },
            };
        }
        Some(Node { start, end: self.last_index(), kind: NodeType::Array(arguments) })
    }

    fn parse_function(&mut self, start: usize, operator: String) -> Option<Node> {
        self.advance(1);
        let mut arguments = Vec::new();
        loop {
            match self.advance(1) {
                Some(Token { kind: TokenType::RightParen, .. }) => break,
                Some(argument) => arguments.push(self.dispatch_node(argument)?),
                None => { self.error_pusher(self.last_index(), SyntaxErrorType::MissingRightParen); return None },
            }
        }
        Some(Node { start, end: self.last_index(), kind: NodeType::Apply {operator, arguments} })
    }

    fn parse_assignment(&mut self, start: usize, name: String) -> Option<Node> {
        self.advance(1); // skip colon
        let Some(token) = self.advance(1) else {
            self.error_pusher(self.last_index(), SyntaxErrorType::MissingTypeIdentity);
            return None
        };
        let TokenType::Identifier(kind_name) = token.kind else {
            self.error_pusher(token.start, SyntaxErrorType::InvalidTypeError);
            return None
        };
        Some(Node { start, end: token.end, kind: NodeType::Assignment(name, self.parse_type_expression(kind_name, token.start, token.end)?) })
    }

    fn parse_type_expression(&mut self, name: String, start: usize, end: usize) -> Option<TypeExpression> {
        match self.peek() {
            Some(Token { kind: TokenType::LeftBracket, .. }) => { self.advance(1); },
            _ => return Some(TypeExpression::Primitive { name, start, end }),
        }
        let mut arguments = Vec::new();
        loop {
            match self.advance(1) {
                Some(Token { kind: TokenType::RightBracket, .. }) => break,
                Some(Token { start, end, kind: TokenType::Identifier(argument) }) => arguments.push(self.parse_type_expression(argument, start, end)?),
                Some(token) => self.error_pusher(self.last_index(), SyntaxErrorType::ExpectedIdentifier(token)),
                None => { self.error_pusher(self.last_index(), SyntaxErrorType::MissingRightBracket); return None },
            }
        }
        Some(TypeExpression::Generic { name, arguments, start, end })
    }

    fn parse_define_function(&mut self, start: usize) -> Option<Node> {
        let operator = match self.peek() {
            Some(Token { kind: TokenType::Identifier(name), ..}) => { self.advance(1); name },
            Some(_) => { self.error_pusher(start, SyntaxErrorType::MissingFunctionName); String::default() },
            None => { self.error_pusher(start, SyntaxErrorType::RedundantFunctionDefinition); return None }
        };
        match self.peek() {
            Some(Token { kind: TokenType::RightParen, .. }) => self.error_pusher(start, SyntaxErrorType::MissingLeftParen),
            Some(_) => { self.advance(1); },
            None => self.error_pusher(start, SyntaxErrorType::RedundantFunctionDefinition),
        };
        let mut parameters = Vec::new();
        loop {
            match self.advance(1) {
                Some(Token { kind: TokenType::RightParen, .. }) => break,
                Some(Token { start, kind: TokenType::Identifier(parameter), .. }) => {
                    if let Some(token) = self.peek() && token.kind == TokenType::Colon {
                        parameters.push(self.parse_assignment(start, parameter)?)
                    } else {
                        self.error_pusher(self.last_index(), SyntaxErrorType::MissingType(parameter))
                    }
                },
                Some(argument) => self.error_pusher(self.last_index(), SyntaxErrorType::ExpectedIdentifier(argument)),
                None => { self.error_pusher(self.last_index(), SyntaxErrorType::MissingTypeIdentity); return None }
            }
        };
        let mut result_kind_name = TypeExpression::Primitive { name: "nil".to_string(), start: self.last_index(), end: self.last_index() };
        if let Some(Token { kind, .. }) = self.peek() && kind == TokenType::Colon {
            self.advance(1);
            match self.peek() {
                Some(Token { start, end, kind: TokenType::Identifier(kind_name) }) => {
                    if let Some(kind) = self.parse_type_expression(kind_name, start, end) {
                        result_kind_name = kind;
                    };
                    self.advance(1);
                }
                Some(_) => { self.error_pusher(self.last_index(), SyntaxErrorType::InvalidTypeError) },
                None => { self.error_pusher(self.last_index(), SyntaxErrorType::InvalidTypeError); return None },
            }
        }
        match self.peek() {
            Some(Token { kind: TokenType::End, .. }) => self.error_pusher(start, SyntaxErrorType::MissingDoKeyword),
            Some(_) => { self.advance(1); },
            None => self.error_pusher(start, SyntaxErrorType::MissingFunctionBody),
        };
        let mut body = Vec::new();
        loop {
            match self.advance(1) {
                Some(Token { kind: TokenType::End, .. }) => break,
                Some(argument) => if let Some(pipeline) = self.parse_pipeline(argument) {
                    body.push(pipeline);
                },
                None => { self.error_pusher(start, SyntaxErrorType::MissingEndKeyword); return None },
            };
        };
        Some(Node { start, end: self.last_index(), kind: NodeType::DefineFunction { operator, parameters, body, result_kind_name } })
    }

    fn parse_condition_expression(&mut self, start: usize) -> Vec<Node> {
        match self.peek() {
            Some(Token { kind: TokenType::RightParen, .. }) => self.error_pusher(start, SyntaxErrorType::MissingLeftParen),
            Some(_) => { self.advance(1); },
            None => self.error_pusher(start, SyntaxErrorType::RedundantCondition),
        };
        let mut condition = Vec::new();
        match self.peek() {
            Some(argument) => if argument.kind != TokenType::RightParen {
                self.advance(1);
                if let Some(node) = self.dispatch_node(argument) {
                    condition.push(node)
                }
                self.advance(1);
            } else { self.advance(1); },
            None => self.error_pusher(start, SyntaxErrorType::MissingRightParen),
        }
        condition
    }

    fn parse_condition_body(&mut self, start: usize) -> Vec<Node> {
        match self.peek() {
            Some(Token { kind: TokenType::RightBrace, .. }) => self.error_pusher(start, SyntaxErrorType::MissingLeftBrace),
            Some(_) => { self.advance(1); },
            None => self.error_pusher(start, SyntaxErrorType::MissingConditionBody),
        };
        let mut body = Vec::new();
        match self.peek() {
            Some(argument) => if argument.kind != TokenType::RightBrace {
                self.advance(1);
                if let Some(pipeline) = self.parse_pipeline(argument) {
                    body.push(pipeline);
                }
                self.advance(1);
            } else { self.advance(1); },
            None => self.error_pusher(start, SyntaxErrorType::MissingConditionBody),
        };
        body
    }

    fn parse_condition(&mut self, start: usize) -> Option<Node> {
        let mut branches = Vec::new();
        let condition = self.parse_condition_expression(start);
        let body = self.parse_condition_body(start);
        if condition.is_empty() {
            self.error_pusher(start, SyntaxErrorType::MissingCondition)
        }
        branches.push(ConditionBranch { condition, body });
        while let Some(result) = self.peek() {
            if result.kind != TokenType::Else { break; }
            self.advance(1);
            match self.peek() {
                Some(Token { kind: TokenType::If, .. }) => {}
                Some(_) => {
                    let final_branch = self.parse_condition_body(start);
                    return Some(Node { start, end: self.last_index(), kind: NodeType::Condition { branches, final_branch } })
                }
                None => self.error_pusher(start, SyntaxErrorType::RedundantCondition)
            }
            self.advance(1);
            let condition = self.parse_condition_expression(start);
            let body = self.parse_condition_body(start);
            if condition.is_empty() {
                self.error_pusher(start, SyntaxErrorType::MissingCondition)
            }
            branches.push(ConditionBranch { condition, body });
        }
        Some(Node { start, end: self.last_index(), kind: NodeType::Condition { branches, final_branch: vec![] } })
    }

    fn parse_pipeline(&mut self, token: Token) -> Option<Node> {
        let start = token.start;
        let mut stations = Vec::new();
        if let Some(node) = self.dispatch_node(token) {
            stations.push(node)
        }
        while let Some(result) = self.peek() {
            if result.kind != TokenType::Arrow { break; }
            self.advance(1);
            let token = match self.advance(1) {
                Some(token) => token,
                None => { self.error_pusher(start, SyntaxErrorType::NoStationAfterPipeline); break }
            };
            let Some(node) = self.dispatch_node(token) else { continue };
            let NodeType::Variable(name) = node.kind else {
                stations.push(node);
                continue
            };
            match self.peek() {
                Some(Token { kind: TokenType::Colon, .. }) => {
                    let Some(node) = self.parse_assignment(node.start, name) else { continue };
                    stations.push(node)
                },
                Some(_) | None => stations.push(Node { start: node.start, end: node.end, kind: NodeType::SoftAssignment(name) }),
            }
        }
        if stations.len() == 1 {
            Some(stations.pop().unwrap())
        } else {
            Some(Node { start, end: self.last_index(), kind: NodeType::Pipeline(stations) })
        }
    }

    fn error_pusher(&mut self, start: usize, kind: SyntaxErrorType) {
        let (line, column) = self.source_code.find_line_column(start);
        self.error_handler.push_error(SyntaxError { line, column, kind })
    }
}
