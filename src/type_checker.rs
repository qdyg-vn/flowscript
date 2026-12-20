use crate::builtins::{get_builtin, TypeCheck};
use crate::error_handler::{Error, ErrorHandler, SemanticError, TypeError, TypeErrorType};
use crate::node::{ResolvedType, TypedAST, TypedType, AST, ConditionBranch, ResolvedNode, TypedNode};
use crate::program_metadata::ProgramMetadata;
use crate::value::{Kind, Tag};
use crate::reader::SourceCode;

pub struct TypeChecker {
    source_code: SourceCode,
    error_handler: ErrorHandler,
    program_metadata: ProgramMetadata,
}

impl TypeChecker {
    pub fn new(source_code: SourceCode, error_handler: ErrorHandler, program_metadata: ProgramMetadata) -> Self {
        Self { source_code, error_handler, program_metadata }
    }

    pub fn checker(mut self, ast: AST) -> (ErrorHandler, TypedAST) {
        let mut typed_nodes = Vec::with_capacity(ast.nodes.len());
        for station in ast.nodes {
            typed_nodes.push(self.check(station, &typed_nodes, Kind::Undefined));
        }
        if !self.error_handler.errors.is_empty() { self.error_handler.report_exit() }
        (self.error_handler, TypedAST { nodes: typed_nodes, arity: ast.arity, variables_count: ast.variables_count, max_relative_reference: ast.max_relative_reference })
    }

    pub fn check(&mut self, station: ResolvedNode, typed_stations: &[TypedNode], expected_return_kind: Kind) -> TypedNode {
        TypedNode { start: station.start, end: station.end, kind: match station.kind {
            ResolvedType::Literal(value) => TypedType::Literal(value),
            ResolvedType::HeavyLiteral(value) => TypedType::HeavyLiteral(value),
            ResolvedType::BuiltinCall { index, arguments } => {
                let typed_arguments: Vec<TypedNode> = arguments.into_iter().map(|argument| self.check(argument, typed_stations, expected_return_kind)).collect();
                let arguments_kind: Vec<Kind> = typed_arguments.iter().map(|argument| self.find_node_kind(&argument.kind)).collect();
                let mut result = Kind::Error;
                if !arguments_kind.contains(&Kind::Error) {
                    match self.find_result_kind(index, arguments_kind, station.start) {
                        Ok(result_kind) => result = result_kind,
                        Err(errors) => self.error_handler.errors.extend(errors),
                    }
                }
                let mut node = TypedType::BuiltinCall { index, arguments: typed_arguments, result };
                if result != Kind::Error {
                    self.rewrite_builtin_function(&mut node);
                }
                node
            },
            ResolvedType::Call { operator, arguments, mut function_index } => {
                let typed_arguments: Vec<TypedNode> = arguments.into_iter().map(|argument| self.check(argument, typed_stations, expected_return_kind)).collect();
                let arguments_kind: Vec<Kind> = typed_arguments.iter().map(|argument| self.find_node_kind(&argument.kind)).collect();
                let mut result = Kind::Error;
                if !arguments_kind.contains(&Kind::Error) {
                    match self.program_metadata.find_function(operator, function_index, arguments_kind) {
                        Ok(function) => {
                            function_index = function.signature_index;
                            result = function.result;
                        },
                        Err(errors) => self.error_handler.push_error(self.make_type_error(station.start, errors)),
                    }
                }
                TypedType::Call { function_index, arguments: typed_arguments, result }
            },
            ResolvedType::Pipeline(stations) => {
                let mut typed_stations = Vec::with_capacity(stations.len());
                for station in stations {
                    let station = self.check(station, &typed_stations, expected_return_kind);
                    typed_stations.push(station)
                }
                TypedType::Pipeline(typed_stations)
            },
            ResolvedType::RelativeReference(x, y, variable_index) => {
                let kind = self.program_metadata.get_variable_kind(variable_index as usize);
                TypedType::RelativeReference(x, y, kind)
            },
            ResolvedType::StationCapture(index, variable_index) => {
                let received_kind = self.find_node_kind(&typed_stations.last().unwrap().kind);
                self.program_metadata.replace_variable_kind(variable_index as usize, received_kind);
                TypedType::StationCapture(index, received_kind)
            },
            ResolvedType::Variable(index, variable_index) => {
                let kind = self.program_metadata.get_variable_kind(variable_index as usize);
                TypedType::Variable(index, kind)
            },
            ResolvedType::SoftAssignment(index, variable_index) => {
                let received_kind = self.find_node_kind(&typed_stations.last().unwrap().kind);
                self.program_metadata.replace_variable_kind(variable_index as usize, received_kind);
                TypedType::Assignment(index, received_kind)
            },
            ResolvedType::Assignment(index, variable_index, expected_kind) => {
                let found_kind = self.find_node_kind(&typed_stations.last().unwrap().kind);
                self.program_metadata.replace_variable_kind(variable_index as usize, expected_kind);
                if found_kind != expected_kind && found_kind != Kind::Error {
                    self.error_handler.push_error(self.make_type_error(station.start, TypeErrorType::AssignTypeMismatch { found_kind: self.program_metadata.get_kind_display(found_kind), expected_kind: self.program_metadata.get_kind_display(expected_kind) }))
                }
                TypedType::Assignment(index, expected_kind)
            }
            ResolvedType::DefineFunction { function_index, body, result } => {
                if result != Kind::Nil && !body.nodes.iter().any(|node| matches!(node.kind, ResolvedType::Return(_))) {
                    self.error_handler.push_error(self.make_type_error(station.start, TypeErrorType::TypeMismatch { expected_kind: self.program_metadata.get_kind_display(result), found_kind: self.program_metadata.get_kind_display(Kind::Nil) }))
                }
                let child_typed_stations = Vec::with_capacity(body.nodes.len());
                TypedType::DefineFunction {
                    function_index,
                    body: TypedAST {
                        nodes: body.nodes.into_iter().map(|node| self.check(node, &child_typed_stations, result)).collect(),
                        arity: body.arity,
                        variables_count: body.variables_count,
                        max_relative_reference: body.max_relative_reference
                    },
                    result
                }
            },
            ResolvedType::Condition { branches, final_branch } => {
                let mut typed_branches = Vec::with_capacity(branches.len());
                for branch in branches {
                    typed_branches.push(ConditionBranch {
                        condition: branch.condition.into_iter().map(|condition| self.check(condition, typed_stations, expected_return_kind)).collect(),
                        body: branch.body.into_iter().map(|body| self.check(body, typed_stations, expected_return_kind)).collect()
                    })
                };
                TypedType::Condition {
                    branches: typed_branches,
                    final_branch: final_branch.into_iter().map(|body| self.check(body, typed_stations, expected_return_kind)).collect()
                }
            },
            ResolvedType::Return(value) => {
                let value = self.check(*value, typed_stations, expected_return_kind);
                let actual_return_kind = self.find_node_kind(&value.kind);
                if actual_return_kind != expected_return_kind && actual_return_kind != Kind::Error {
                    self.error_handler.push_error(self.make_type_error(station.start, TypeErrorType::TypeMismatch { expected_kind: self.program_metadata.get_kind_display(expected_return_kind), found_kind: self.program_metadata.get_kind_display(actual_return_kind) }))
                }
                TypedType::Return(Box::new(value))
            },
            ResolvedType::Array(elements) => {
                let typed_elements: Vec<TypedNode> = elements.into_iter().map(|element| self.check(element, typed_stations, expected_return_kind)).collect();
                let mut expected_element_kind = Kind::Undefined;
                if let Some(element) = typed_elements.first() {
                    expected_element_kind = self.find_node_kind(&element.kind);
                }
                typed_elements.iter().for_each(|element| {
                    if let element_kind = self.find_node_kind(&element.kind) && expected_element_kind != element_kind {
                        self.error_handler.push_error(self.make_type_error(station.start, TypeErrorType::TypeMismatch { expected_kind: self.program_metadata.get_kind_display(expected_element_kind), found_kind: self.program_metadata.get_kind_display(element_kind) }));
                    }
                });
                let index = self.program_metadata.add_generic_type(vec![expected_element_kind]) as u16;
                TypedType::Array(typed_elements, Kind::Array(index))
            },
            ResolvedType::StructInstantiation { index, field_kind_indices, field_values } => {
                let typed_field_values: Vec<TypedNode> = field_values.into_iter().map(|field_value| self.check(field_value, typed_stations, expected_return_kind)).collect();
                let field_kinds: Vec<Kind> = typed_field_values.iter().map(|argument| self.find_node_kind(&argument.kind)).collect();
                if !field_kinds.contains(&Kind::Error) {
                    let error_types = self.program_metadata.check_struct_fields(index, &field_kind_indices, &field_kinds);
                    let errors = error_types.into_iter().map(|error_type| self.make_type_error(station.start, error_type).into()).collect::<Vec<_>>();
                    self.error_handler.errors.extend(errors);
                }
                TypedType::StructInstantiation { field_kind_indices, field_values: typed_field_values, structure: Kind::Struct(index) }
            }
            ResolvedType::FieldAccess { struct_name, index, variable_index, fields_name } => {
                let mut current_struct_index = match self.program_metadata.find_struct_index(&struct_name, variable_index) {
                    Ok(index) => index,
                    Err(error_type) => {
                        self.error_handler.push_error(self.make_type_error(station.start, error_type));
                        return TypedNode { start: station.start, end: station.end,
                            kind: TypedType::FieldAccess { index: 0, fields_offset: vec![], field_kind: Kind::Error
                        }}
                    },
                };
                let mut fields_offset = Vec::new();
                let mut field_kind = Kind::Undefined;
                for (index, field_name) in fields_name.iter().enumerate() {
                    let field_index = match self.program_metadata.find_field_index(&struct_name, current_struct_index, field_name) {
                        Ok(index) => index,
                        Err(error_type) => {
                            let (line, column) = self.source_code.find_line_column(station.start);
                            self.error_handler.push_error(SemanticError { line, column, kind: error_type });
                            return TypedNode { start: station.start, end: station.end,
                                kind: TypedType::FieldAccess { index: current_struct_index, fields_offset: vec![], field_kind: Kind::Error
                            }}
                        }
                    };
                    let field_offset = self.program_metadata.get_field_offset(current_struct_index, field_index);
                    fields_offset.push(field_offset);
                    field_kind = self.program_metadata.get_field_kind(current_struct_index, field_index);
                    if let Kind::Struct(next_struct_index) = field_kind {
                        current_struct_index = next_struct_index;
                    } else if index != fields_name.len() - 1 { // if not last field access
                        self.error_handler.push_error(self.make_type_error(station.start, TypeErrorType::NotAStruct(field_name.to_string())));
                        return TypedNode { start: station.start, end: station.end,
                            kind: TypedType::FieldAccess { index: current_struct_index, fields_offset: vec![], field_kind: Kind::Error
                        }}
                    }
                }
                TypedType::FieldAccess { index, fields_offset, field_kind }
            },
        }}
    }

    fn find_result_kind(&mut self, function_index: u16, arguments_kind: Vec<Kind>, start: usize) -> Result<Kind, Vec<Error>> {
        let function = get_builtin(function_index);
        let mut errors = Vec::with_capacity(arguments_kind.len());
        let mut correct_parameters = 0;
        if let TypeCheck::Custom(type_check) = function.type_check {
            return match type_check(&self.program_metadata.structures, &self.program_metadata.generic_types.types, &arguments_kind) {
                Ok(kind) => Ok(kind),
                Err(error) => { errors.push(self.make_type_error(start, error).into()); Err(errors) },
            }
        }
        for signature in function.types {
            let mut signature_errors = Vec::with_capacity(arguments_kind.len());
            let mut signature_correct_parameters = 0;
            if arguments_kind.len() < signature.fixed.len() {
                let function = get_builtin(function_index);
                signature_errors.push(self.make_type_error(start, TypeErrorType::ArityMismatch { function: function.name.to_string(), expected_arity: signature.fixed.len(), found_arity: arguments_kind.len() }).into());
            } else {
                let arguments_tag: Vec<Tag> = arguments_kind.iter().map(|argument| argument.to_tag()).collect();
                let (fixed, variadic) = arguments_tag.split_at(signature.fixed.len());
                self.match_fixed_arity_signature(signature.fixed, fixed, &mut signature_errors, &mut signature_correct_parameters, start);
                if let Some(&parameter_kind) = signature.variadic.first() {
                    self.match_variadic_signature(parameter_kind, variadic, &mut signature_errors, &mut signature_correct_parameters, start);
                } else if !variadic.is_empty() {
                    let function = get_builtin(function_index);
                    signature_errors.push(self.make_type_error(start, TypeErrorType::ArityMismatch { function: function.name.to_string(), expected_arity: signature.fixed.len(), found_arity: arguments_kind.len() }).into());
                }
            }
            if signature_errors.is_empty() {
                return Ok(signature.result.to_kind())
            }
            if signature_errors.len() <= errors.len() {
                errors = signature_errors;
            }
            if signature_correct_parameters < correct_parameters {
                correct_parameters = signature_correct_parameters;
            }
        }
        if correct_parameters == 0 {
            let argument_displays = arguments_kind.into_iter().map(|argument| self.program_metadata.get_kind_display(argument)).collect();
            Err(vec![self.make_type_error(start, TypeErrorType::NoBuiltinFunctionFound { arguments: argument_displays, function: get_builtin(function_index) }).into()])
        } else {
            Err(errors)
        }
    }

    fn match_fixed_arity_signature(&self, parameter_kinds: &[Tag], argument_kinds: &[Tag], signature_errors: &mut Vec<Error>, correct_parameters: &mut usize, start: usize) {
        for (&parameter_kind, &argument_kind) in parameter_kinds.iter().zip(argument_kinds) {
            if parameter_kind != argument_kind {
                signature_errors.push(self.make_type_error(start, TypeErrorType::TagMismatch { expected_tag: parameter_kind, found_tag: argument_kind }).into());
            } else {
                *correct_parameters += 1
            }
        }
    }

    fn match_variadic_signature(&self, parameter_kind: Tag, argument_kinds: &[Tag], signature_errors: &mut Vec<Error>, correct_parameters: &mut usize, start: usize) {
        for &argument_kind in argument_kinds {
            if parameter_kind != argument_kind {
                signature_errors.push(self.make_type_error(start, TypeErrorType::TagMismatch { expected_tag: parameter_kind, found_tag: argument_kind }).into());
            } else {
                *correct_parameters += 1
            }
        }
    }

    fn find_node_kind(&self, node: &TypedType) -> Kind {
        match node {
            TypedType::Literal(value) => value.get_kind(),
            TypedType::HeavyLiteral(value) => value.get_kind(),
            TypedType::Variable(_, kind) | TypedType::Assignment(_, kind) => *kind,
            TypedType::BuiltinCall { result, ..} | TypedType::Call { result, .. } => *result,
            TypedType::RelativeReference(_, _, parent_kind) => *parent_kind,
            TypedType::Add(_, _, result) | TypedType::Minus(_, _, result)
            | TypedType::Multiply(_, _, result) | TypedType::Equal(_, _, result)
            | TypedType::LessThan(_, _, result) | TypedType::GreaterThan(_, _, result)
            | TypedType::LessThanOrEqual(_, _, result) | TypedType::GreaterThanOrEqual(_, _, result)
            | TypedType::NotEqual(_, _, result) => *result,
            TypedType::Array(_, kind) => *kind,
            TypedType::StructInstantiation { structure, .. } => *structure,
            TypedType::FieldAccess { field_kind, .. } => *field_kind,
            _ => {todo!("Currently under development")}
        }
    }

    fn rewrite_builtin_function(&self, builtin_function: &mut TypedType) {
        let TypedType::BuiltinCall { index, arguments, result } = builtin_function else { unreachable!() };
        if arguments.is_empty() { return; }
        let kind = self.find_node_kind(&arguments[0].kind);
        let function = get_builtin(*index);
        if !function.have_instruction || matches!(kind, Kind::String | Kind::Array(_)) { return; }
        match function.name {
            "+" => { *builtin_function = TypedType::Add(std::mem::take(arguments), kind, *result) },
            "-" => { *builtin_function = TypedType::Minus(std::mem::take(arguments), kind, *result) },
            "*" => { *builtin_function = TypedType::Multiply(std::mem::take(arguments), kind, *result) },
            ">" => { *builtin_function = TypedType::GreaterThan(std::mem::take(arguments), kind, *result) },
            "==" => { *builtin_function = TypedType::Equal(std::mem::take(arguments), kind, *result) },
            "<" => { *builtin_function = TypedType::LessThan(std::mem::take(arguments), kind, *result) },
            "<=" => { *builtin_function = TypedType::LessThanOrEqual(std::mem::take(arguments), kind, *result) },
            ">=" => { *builtin_function = TypedType::GreaterThanOrEqual(std::mem::take(arguments), kind, *result) },
            "!=" => { *builtin_function = TypedType::NotEqual(std::mem::take(arguments), kind, *result) },
            _ => { unreachable!() }
        }
    }

    fn make_type_error(&self, start: usize, kind: TypeErrorType) -> TypeError {
        let (line, column) = self.source_code.find_line_column(start);
        TypeError { line, column, kind }
    }
}
