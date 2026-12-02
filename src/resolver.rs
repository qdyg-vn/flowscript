use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use crate::error_handler::{Error, ErrorHandler, SemanticError, SemanticErrorType, TypeError, TypeErrorType};
use crate::node::{Node, ResolvedNode, AST, ConditionBranch, TypeExpression};
use crate::symbol_table::{SymbolTable, SymbolType};
use crate::value::Kind;

pub struct ResolverOutput {
    pub error_handler: ErrorHandler,
    pub symbol_table: SymbolTable,
    pub ast: AST,
    pub total_define_function_count: u32,
    pub main_define_function_count: u32,
    pub main_variables_count: u16,
}

#[derive(Debug, Copy, Clone)]
enum PipelineContext {
    NotInPipeline,
    InPipeline {
        station_index: usize,
    },
    InStation {
        station_index: usize,
    },
}

pub struct Resolver {
    error_handler: ErrorHandler,
    symbol_table: SymbolTable,
    total_define_function_count: u32,
}
impl Resolver {
    pub fn new(error_handler: ErrorHandler, symbol_table: SymbolTable) -> Self {
        Self { error_handler, symbol_table, total_define_function_count: 0 }
    }

    pub fn resolve(mut self, nodes: Vec<Node>) -> ResolverOutput {
        let mut ast = AST { nodes: Vec::with_capacity(nodes.len()), .. AST::default() };
        let main_define_function_count = self.collect_declarations(&nodes);
        ast.nodes = self.solve(nodes, &mut ast, PipelineContext::NotInPipeline);
        if !self.error_handler.errors.is_empty() { self.error_handler.report_exit() }
        ResolverOutput { error_handler: self.error_handler, symbol_table: self.symbol_table, main_variables_count: ast.variables_count, ast, total_define_function_count: self.total_define_function_count, main_define_function_count }
    }

    fn collect_declarations(&mut self, stations: &Vec<Node>) -> u32 {
        let mut define_function_count = 0;
        for station in stations {
            match station {
                Node::Pipeline(stations) => { self.collect_declarations(stations); },
                Node::DefineFunction { operator, parameters, result_kind_name, .. } => {
                    let mut parameters_kind = Vec::with_capacity(parameters.len());
                    let errors_length = self.error_handler.errors.len();
                    for parameter in parameters {
                        let Node::Assignment(_, kind_name) = parameter else { unreachable!() };
                        match self.get_kind(kind_name.clone()) {
                            Ok(kind) => parameters_kind.push(kind),
                            Err(error) => self.error_handler.push_error(error),
                        }
                    }
                    if self.error_handler.errors.len() > errors_length {
                        continue
                    }
                    let result = match self.get_kind(result_kind_name.clone()) {
                        Ok(kind) => kind,
                        Err(error) => { self.error_handler.push_error(error); continue },
                    };
                    if let Some(error) = self.symbol_table.add_function(operator, parameters_kind, result) {
                        self.error_handler.push_error(error);
                    }
                    define_function_count += 1;
                },
                Node::Condition { branches, final_branch } => {
                    for branch in branches {
                        { self.collect_declarations(&branch.body); }
                    }
                    self.collect_declarations(final_branch);
                },
                Node::Struct { name, fields } => {
                    let mut field_kind_indices = HashMap::with_capacity(fields.len());
                    let mut field_kinds = Vec::with_capacity(fields.len());
                    for field in fields {
                        let Node::Assignment(name, kind_name) = field else { unreachable!() };
                        match field_kind_indices.entry(name.clone()) {
                            Entry::Vacant(entry) => {
                                entry.insert(field_kinds.len() as u8);
                                match self.get_kind(kind_name.clone()) {
                                    Ok(kind) => field_kinds.push(kind),
                                    Err(error) => self.error_handler.push_error(error),
                                }
                            }
                            Entry::Occupied(_) => self.error_handler.push_error(SemanticError { kind: SemanticErrorType::DuplicateParameter(name.clone())}),
                        }
                    }
                    if let Some(error) = self.symbol_table.add_struct(name, field_kind_indices, field_kinds) {
                        self.error_handler.push_error(error);
                    }
                },
                _ => {}
            }
        }
        define_function_count
    }

    fn solve(&mut self, stations: Vec<Node>, ast: &mut AST, pipeline_context: PipelineContext) -> Vec<ResolvedNode> {
        let mut resolved_stations = Vec::with_capacity(stations.len());
        for (index, station) in stations.into_iter().enumerate() {
            self.solve_node(station, ast, &mut resolved_stations, if matches!(pipeline_context, PipelineContext::InPipeline { .. }) { PipelineContext::InPipeline { station_index: index } } else { pipeline_context })
        }
        resolved_stations
    }

    fn solve_node(&mut self, station: Node, ast: &mut AST, resolved_stations: &mut Vec<ResolvedNode>, pipeline_context: PipelineContext) {
        match station {
            Node::Literal(value) => resolved_stations.push(ResolvedNode::Literal(value)),
            Node::HeavyLiteral(value) => resolved_stations.push(ResolvedNode::HeavyLiteral(value)),
            Node::RelativeReference(x, y) => {
                let station_index = match pipeline_context {
                    PipelineContext::NotInPipeline => {
                        self.error_handler.push_error(SemanticError { kind: SemanticErrorType::RelativeReferenceNotInPipeline});
                        return;
                    },
                    PipelineContext::InPipeline { station_index } => station_index,
                    PipelineContext::InStation { station_index } => station_index,
                };
                if station_index < x as usize {
                    self.error_handler.push_error(SemanticError { kind: SemanticErrorType::MissingStation(station_index as u16)});
                    return;
                }
                let index_in_stations = station_index as u16 - x;
                let SymbolType::Variable { index, variable_index } = self.symbol_table.add_relative_reference(index_in_stations, Kind::Undefined) else { unreachable!() };
                resolved_stations.push(ResolvedNode::RelativeReference(index, y, variable_index))
            },
            Node::Apply {operator, arguments} => {
                let station_context = match pipeline_context {
                    PipelineContext::InPipeline { station_index } => PipelineContext::InStation { station_index },
                    anything_else => anything_else
                };
                match self.symbol_table.resolve(&operator) {
                    Ok(SymbolType::Builtin(index)) => resolved_stations.push(ResolvedNode::BuiltinCall { index, arguments: self.solve(arguments, ast, station_context) }),
                    Ok(SymbolType::Function(function_index)) => {
                        let arguments = self.solve(arguments, ast, station_context);
                        resolved_stations.push(ResolvedNode::Call { arguments, function_index })
                    },
                    Ok(_) => self.error_handler.push_error(TypeError { kind: TypeErrorType::NotAFunction(operator) }),
                    Err(error) => self.error_handler.push_error(error)
                }
            },
            Node::SoftAssignment(name) => {
                match self.symbol_table.add_variable(name, Kind::Undefined) {
                    Ok(SymbolType::Variable { index, variable_index }) => {
                        resolved_stations.push(ResolvedNode::SoftAssignment(index, variable_index));
                        ast.variables_count += 1
                    }
                    Err(SymbolType::Variable { index, variable_index }) => resolved_stations.push(ResolvedNode::SoftAssignment(index, variable_index)),
                    _ => unreachable!()
                }
            },
            Node::Assignment(name, kind_name) => {
                let kind = match self.get_kind(kind_name) {
                    Ok(kind) => kind,
                    Err(error) => { self.error_handler.push_error(error); return; }
                };
                match self.symbol_table.add_variable(name, kind) {
                    Ok(SymbolType::Variable { index, variable_index }) => {
                        resolved_stations.push(ResolvedNode::Assignment(index, variable_index, kind));
                        ast.variables_count += 1
                    }
                    Err(SymbolType::Variable { index, variable_index }) => resolved_stations.push(ResolvedNode::Assignment(index, variable_index, kind)),
                    _ => unreachable!()
                }
            }
            Node::Variable(name) => {
                match self.symbol_table.resolve(&name) {
                    Ok(SymbolType::Variable { index, variable_index }) => resolved_stations.push(ResolvedNode::Variable(index, variable_index)),
                    Err(error) => self.error_handler.push_error(error),
                    _ => self.error_handler.push_error(SemanticError { kind: SemanticErrorType::UndefinedIdentifier(name)}),
                }
            },
            Node::DefineFunction { operator, parameters, body, result_kind_name } => {
                let mut child_ast = AST { nodes: Vec::with_capacity(body.len()), .. AST::default() };
                self.total_define_function_count += 1;
                self.symbol_table.new_scope();
                let mut parameters_kind = Vec::with_capacity(parameters.len());
                for parameter in parameters {
                    let Node::Assignment(name, kind_name) = parameter else { unreachable!() };
                    let kind = match self.get_kind(kind_name) {
                        Ok(kind) => kind,
                        Err(error) => { self.error_handler.push_error(error); return; }
                    };
                    match self.symbol_table.add_variable(name.clone(), kind) {
                        Ok(SymbolType::Variable { .. }) => {
                            child_ast.arity += 1;
                            parameters_kind.push(kind);
                        },
                        Err(SymbolType::Variable { .. }) => self.error_handler.push_error(SemanticError { kind: SemanticErrorType::DuplicateParameter(name)}),
                        _ => unreachable!()
                    }
                }
                self.collect_declarations(&body);
                let body = self.solve(body, &mut child_ast, PipelineContext::NotInPipeline);
                child_ast.nodes = body;
                self.symbol_table.pop_scope();
                let Ok(SymbolType::Function(function_id)) = self.symbol_table.resolve(&operator) else { return; };
                let function = self.symbol_table.find_function(function_id, parameters_kind).unwrap();
                let result = match self.get_kind(result_kind_name) {
                    Ok(kind) => kind,
                    Err(error) => { self.error_handler.push_error(error); return; },
                };
                resolved_stations.push(ResolvedNode::DefineFunction { function_index: function.index, body: child_ast, result })
            },
            Node::Pipeline(stations) => {
                self.symbol_table.pipeline.clear();
                let mut stations = self.solve(stations, ast, PipelineContext::InPipeline { station_index: 0 });
                self.solve_relative_reference(&mut stations);
                ast.max_relative_reference = std::cmp::max(ast.max_relative_reference, self.symbol_table.pipeline.len() as u8);
                resolved_stations.push(ResolvedNode::Pipeline(stations))
            },
            Node::Condition {branches, final_branch} => {
                let mut resolved_branches = Vec::with_capacity(branches.len());
                for branch in branches {
                    resolved_branches.push(ConditionBranch {
                        condition: self.solve(branch.condition, ast, pipeline_context),
                        body: self.solve(branch.body, ast, pipeline_context)
                    })
                }
                let final_branch = self.solve(final_branch, ast, pipeline_context);
                resolved_stations.push(ResolvedNode::Condition {branches: resolved_branches, final_branch})
            },
            Node::Return(value) => {
                let value = match self.solve(vec![*value], ast, pipeline_context).pop() {
                    Some(value) => value,
                    None => return
                };
                resolved_stations.push(ResolvedNode::Return(Box::new(value)))
            },
            Node::Array(elements) => {
                let elements = self.solve(elements, ast, pipeline_context);
                resolved_stations.push(ResolvedNode::Array(elements))
            },
            Node::Struct { .. } => {},
            Node::StructInstantiation { name, field_names, field_values } => {
                let station_context = match pipeline_context {
                    PipelineContext::InPipeline { station_index } => PipelineContext::InStation { station_index },
                    anything_else => anything_else
                };
                let index = match self.symbol_table.resolve_type(&name) {
                    Ok(SymbolType::Structure(index)) => index,
                    Ok(_) => { self.error_handler.push_error(TypeError { kind: TypeErrorType::NotAStruct(name) }); return; },
                    Err(error) => { self.error_handler.push_error(error); return; },
                };
                let mut unique_field_names = HashSet::with_capacity(field_names.len());
                for field_name in &field_names {
                    if !unique_field_names.insert(field_name) {
                        self.error_handler.push_error(SemanticError { kind: SemanticErrorType::DuplicateParameter(field_name.clone()) });
                    }
                }
                match self.symbol_table.resolve_struct(name, index, &field_names) {
                    Ok(field_kind_indices) => resolved_stations.push(ResolvedNode::StructInstantiation { index, field_kind_indices, field_values: self.solve(field_values, ast, station_context) }),
                    Err(errors) => self.error_handler.errors.extend(errors),
                }
            },
            Node::FieldAccess { name, fields_name } => {
                match self.symbol_table.resolve(&name) {
                    Ok(SymbolType::Variable { index, variable_index }) => resolved_stations.push(ResolvedNode::FieldAccess { index, variable_index, struct_name: name, fields_name }),
                    Ok(_) => { self.error_handler.push_error(TypeError { kind: TypeErrorType::NotAStruct(name) }) },
                    Err(error) => { self.error_handler.push_error(error) },
                };
            },
        }
    }

    fn solve_relative_reference(&self, stations: &mut Vec<ResolvedNode>) {
        for (index, relative_reference) in self.symbol_table.pipeline.iter().enumerate().rev() {
            stations.insert(relative_reference.index_in_stations as usize + 1, ResolvedNode::StationCapture(index as u16, relative_reference.variable_index));
        }
    }

    fn get_kind(&mut self, kind: TypeExpression) -> Result<Kind, Error> {
        match kind {
            TypeExpression::Primitive(name) => self.get_primitive_kind(&name),
            TypeExpression::Generic { name, arguments } => self.get_generic_kind(name, arguments),
        }
    }

    fn get_primitive_kind(&self, name: &str) -> Result<Kind, Error> {
        match name {
            "nil" => Ok(Kind::Nil),
            "boolean" => Ok(Kind::Boolean),
            "integer" => Ok(Kind::Integer),
            "float" => Ok(Kind::Float),
            "string" => Ok(Kind::String),
            struct_name => match self.symbol_table.resolve_type(struct_name) {
                Ok(SymbolType::Structure(index)) => Ok(Kind::Struct(index)),
                _ => Err(TypeError { kind: TypeErrorType::InvalidTypeError(name.to_string()) }.into()),
            }
        }
    }

    fn get_generic_kind(&mut self, name: String, arguments: Vec<TypeExpression>) -> Result<Kind, Error> {
        match name.as_str() {
            "array" => {
                if arguments.len() != 1 {
                    return Err(SemanticError { kind: SemanticErrorType::GenericArityMismatch { name, expected_arity: 1, found_arity: arguments.len() } }.into() );
                }
                let arguments_kind = arguments.into_iter().map(|argument| self.get_kind(argument)).collect::<Result<_, _>>()?;
                let index = self.symbol_table.add_generic_type(arguments_kind) as u16;
                Ok(Kind::Array(index))
            },
            _ => Err(TypeError { kind: TypeErrorType::InvalidTypeError(name) }.into())
        }
    }
}
