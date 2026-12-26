use crate::value::{Kind, LightValue, Value};

#[derive(Debug)]
pub struct ConditionBranch<N> {
    pub condition: Vec<N>,
    pub body: Vec<N>
}

#[derive(Debug)]
pub struct Parameter {
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub kind: TypeExpression,
}

#[derive(Debug, Clone)]
pub enum TypeExpression {
    Primitive {
        name: String,
        start: usize,
        end: usize,
    },
    Generic {
        name: String,
        arguments: Vec<TypeExpression>,
        start: usize,
        end: usize,
    },
}

#[derive(Debug)]
pub struct Node {
    pub start: usize,
    pub end: usize,
    pub kind: NodeType,
}

#[derive(Debug)]
pub enum NodeType {
    Literal(LightValue),
    HeavyLiteral(Value),
    Apply {
        operator: String,
        arguments: Vec<Node>,
    },
    Pipeline(Vec<Node>),
    RelativeReference(u16, u16),
    Variable(String),
    SoftAssignment(String),
    Assignment(String, TypeExpression),
    DefineFunction {
        operator: String,
        parameters: Vec<Parameter>,
        body: Vec<Node>,
        result_name: TypeExpression,
    },
    Condition {
        branches: Vec<ConditionBranch<Node>>,
        final_branch: Vec<Node>,
    },
    Struct {
        name: String,
        fields: Vec<Node>,
    },
    StructInstantiation {
        name: String,
        field_names: Vec<String>,
        field_values: Vec<Node>,
    },
    FieldAccess {
        name: String,
        fields_name: Vec<String>,
    },
    Return(Box<Node>),
    Array(Vec<Node>),
}

#[derive(Debug)]
pub struct ResolvedNode {
    pub start: usize,
    pub end: usize,
    pub kind: ResolvedType,
}

impl ResolvedNode {
    pub fn into_typed_node(self, kind: TypedType) -> TypedNode { TypedNode { start: self.start, end: self.end, kind } }
}

#[derive(Debug)]
pub enum ResolvedType {
    Literal(LightValue),
    HeavyLiteral(Value),
    BuiltinCall {
        index: u16,
        arguments: Vec<ResolvedNode>,
    },
    Call {
        operator: String,
        arguments: Vec<ResolvedNode>,
        function_index: usize,
    },
    Pipeline(Vec<ResolvedNode>),
    RelativeReference(u16, u16, u32),
    StationCapture(u16, u32),
    Variable(u16, u32),
    SoftAssignment(u16, u32),
    Assignment(u16, u32, Kind),
    DefineFunction {
        function_index: usize,
        body: AST,
        result: Kind,
    },
    Condition {
        branches: Vec<ConditionBranch<ResolvedNode>>,
        final_branch: Vec<ResolvedNode>,
    },
    Return(Box<ResolvedNode>),
    Array(Vec<ResolvedNode>),
    StructInstantiation {
        index: u16,
        field_kind_indices: Vec<u8>,
        field_values: Vec<ResolvedNode>,
    },
    FieldAccess {
        index: u16,
        variable_index: u32,
        struct_name: String,
        fields_name: Vec<String>,
    },
}

#[derive(Debug)]
pub struct TypedNode {
    pub start: usize,
    pub end: usize,
    pub kind: TypedType,
}

#[derive(Debug)]
pub enum TypedType {
    Literal(LightValue),
    HeavyLiteral(Value),
    BuiltinCall {
        index: u16,
        arguments: Vec<TypedNode>,
        result: Kind,
    },
    Call {
        function_index: usize,
        arguments: Vec<TypedNode>,
        result: Kind,
    },
    Pipeline(Vec<TypedNode>),
    RelativeReference(u16, u16, Kind),
    Variable(u16, Kind),
    Assignment(u16, Kind),
    StationCapture(u16, Kind),
    DefineFunction {
        function_index: usize,
        body: TypedAST,
        result: Kind,
    },
    Condition {
        branches: Vec<ConditionBranch<TypedNode>>,
        final_branch: Vec<TypedNode>,
    },
    Return(Box<TypedNode>),
    Array(Vec<TypedNode>, Kind),
    Add(Vec<TypedNode>, Kind, Kind),
    Minus(Vec<TypedNode>, Kind, Kind),
    Multiply(Vec<TypedNode>, Kind, Kind),
    Equal(Vec<TypedNode>, Kind, Kind),
    LessThan(Vec<TypedNode>, Kind, Kind),
    GreaterThan(Vec<TypedNode>, Kind, Kind),
    LessThanOrEqual(Vec<TypedNode>, Kind, Kind),
    GreaterThanOrEqual(Vec<TypedNode>, Kind, Kind),
    NotEqual(Vec<TypedNode>, Kind, Kind),
    StructInstantiation {
        field_kind_indices: Vec<u8>,
        field_values: Vec<TypedNode>,
        structure: Kind,
    },
    FieldAccess {
        index: u16,
        fields_offset: Vec<u16>,
        field_kind: Kind,
    },
}

#[derive(Debug, Default)]
pub struct AST {
    pub nodes: Vec<ResolvedNode>,
    pub variables_count: u16,
    pub arity: u8,
    pub max_relative_reference: u8,
}

#[derive(Debug, Default)]
pub struct TypedAST {
    pub nodes: Vec<TypedNode>,
    pub variables_count: u16,
    pub arity: u8,
    pub max_relative_reference: u8,
}
