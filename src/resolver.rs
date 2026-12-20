use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use crate::error_handler::{Error, ErrorHandler, SemanticError, SemanticErrorType, TypeError, TypeErrorType};
use crate::node::{NodeType, ResolvedType, AST, ConditionBranch, TypeExpression, Node, ResolvedNode, Parameter};
use crate::program_metadata::ProgramMetadata;
use crate::reader::SourceCode;
use crate::symbol_table::{SymbolTable, SymbolType};
use crate::value::{Kind, RelativeReference};

pub struct ResolverOutput {
    pub source_code: SourceCode,
    pub error_handler: ErrorHandler,
    pub program_metadata: ProgramMetadata,
    pub ast: AST,
    pub total_define_function_count: u32,
    pub main_define_function_count: u32,
    pub main_variables_count: u16,
}

#[derive(Debug, Clone)]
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
    source_code: SourceCode,
    error_handler: ErrorHandler,
    symbol_table: SymbolTable,
    program_metadata: ProgramMetadata,
    total_define_function_count: u32,
    pipelines: Vec<Vec<RelativeReference>>,
}
impl Resolver {
    pub fn new(source_code: SourceCode, error_handler: ErrorHandler, symbol_table: SymbolTable, program_metadata: ProgramMetadata) -> Self {
        Self { source_code, error_handler, symbol_table, program_metadata, total_define_function_count: 0, pipelines: vec![] }
    }

    pub fn resolve(mut self, nodes: Vec<Node>) -> ResolverOutput {
        let mut ast = AST { nodes: Vec::with_capacity(nodes.len()), .. AST::default() };
        let main_define_function_count = self.collect_declarations(&nodes);
        ast.nodes = self.solve(nodes, &mut ast, &mut PipelineContext::NotInPipeline);
        if !self.error_handler.errors.is_empty() { self.error_handler.report_exit() }
        ResolverOutput { source_code: self.source_code, error_handler: self.error_handler, program_metadata: self.program_metadata, main_variables_count: ast.variables_count, ast, total_define_function_count: self.total_define_function_count, main_define_function_count }
    }

    fn collect_declarations(&mut self, stations: &Vec<Node>) -> u32 {
        let mut define_function_count = 0;
        for station in stations {
            match &station.kind {
                NodeType::Pipeline(stations) => { self.collect_declarations(stations); },
                NodeType::DefineFunction { operator, parameters, result_name, .. } => {
                    let mut parameters_kind = Vec::with_capacity(parameters.len());
                    for parameter in parameters {
                        if let Ok(kind) = self.get_kind(parameter.kind.clone()) {
                            parameters_kind.push(kind)
                        }
                    }
                    let Ok(result) = self.get_kind(result_name.clone()) else { continue };
                    if let Some(error_type) = self.symbol_table.add_function(&mut self.program_metadata, operator, parameters_kind, result) {
                        self.semantic_error_pusher(station.start, error_type);
                    }
                    define_function_count += 1;
                },
                NodeType::Condition { branches, final_branch } => {
                    for branch in branches {
                        { self.collect_declarations(&branch.body); }
                    }
                    self.collect_declarations(final_branch);
                },
                NodeType::Struct { name, fields } => {
                    let mut field_kind_indices = HashMap::with_capacity(fields.len());
                    let mut field_kinds = Vec::with_capacity(fields.len());
                    for field in fields {
                        let NodeType::Assignment(name, kind_name) = &field.kind else { unreachable!() };
                        match field_kind_indices.entry(name.clone()) {
                            Entry::Vacant(entry) => {
                                entry.insert(field_kinds.len() as u8);
                                match self.get_kind(kind_name.clone()) {
                                    Ok(kind) => field_kinds.push(kind),
                                    Err(error) => self.error_handler.push_error(error),
                                }
                            }
                            Entry::Occupied(_) => self.semantic_error_pusher(station.start, SemanticErrorType::DuplicateParameter(name.clone())),
                        }
                    }
                    if let Some(error_type) = self.symbol_table.add_struct(&mut self.program_metadata, name, field_kind_indices, field_kinds) {
                        self.semantic_error_pusher(station.start, error_type);
                    }
                },
                _ => {}
            }
        }
        define_function_count
    }

    fn solve(&mut self, stations: Vec<Node>, ast: &mut AST, pipeline_context: &mut PipelineContext) -> Vec<ResolvedNode> {
        let mut resolved_stations = Vec::with_capacity(stations.len());
        for (index, station) in stations.into_iter().enumerate() {
            if let PipelineContext::InPipeline { station_index } = pipeline_context {
                *station_index = index
            }
            self.solve_node(station, ast, &mut resolved_stations, pipeline_context)
        }
        resolved_stations
    }

    fn solve_node(&mut self, station: Node, ast: &mut AST, resolved_stations: &mut Vec<ResolvedNode>, pipeline_context: &mut PipelineContext) {
        resolved_stations.push(ResolvedNode { start: station.start, end: station.end, kind: match station.kind {
            NodeType::Literal(value) => ResolvedType::Literal(value),
            NodeType::HeavyLiteral(value) => ResolvedType::HeavyLiteral(value),
            NodeType::RelativeReference(x, y) => {
                let station_index = match pipeline_context {
                    PipelineContext::NotInPipeline => {
                        self.semantic_error_pusher(station.start, SemanticErrorType::RelativeReferenceNotInPipeline);
                        return;
                    },
                    PipelineContext::InPipeline { station_index } => *station_index,
                    PipelineContext::InStation { station_index } => *station_index,
                };
                if station_index < x as usize {
                    self.semantic_error_pusher(station.start, SemanticErrorType::MissingStation(station_index as u16));
                    return;
                }
                let index_in_stations = station_index as u16 - x;
                let SymbolType::Variable { index, variable_index } = self.add_relative_reference(index_in_stations) else { unreachable!() };
                ResolvedType::RelativeReference(index, y, variable_index)
            },
            NodeType::Apply {operator, arguments} => {
                let station_context = match pipeline_context {
                    PipelineContext::InPipeline { station_index } => &mut PipelineContext::InStation { station_index: *station_index },
                    anything_else => anything_else
                };
                match self.symbol_table.resolve(&operator) {
                    Ok(SymbolType::Builtin(index)) => ResolvedType::BuiltinCall { index, arguments: self.solve(arguments, ast, station_context) },
                    Ok(SymbolType::Function(function_index)) => {
                        let arguments = self.solve(arguments, ast, station_context);
                        ResolvedType::Call { operator, arguments, function_index }
                    },
                    Ok(_) => { self.type_error_pusher(station.start, TypeErrorType::NotAFunction(operator)); return; },
                    Err(error_type) => { self.semantic_error_pusher(station.start, error_type); return; },
                }
            },
            NodeType::SoftAssignment(name) => {
                match self.symbol_table.add_variable(&mut self.program_metadata, name, Kind::Undefined) {
                    Ok(SymbolType::Variable { index, variable_index }) => {
                        ast.variables_count += 1;
                        ResolvedType::SoftAssignment(index, variable_index)
                    }
                    Err(SymbolType::Variable { index, variable_index }) => ResolvedType::SoftAssignment(index, variable_index),
                    _ => unreachable!()
                }
            },
            NodeType::Assignment(name, kind_name) => {
                let kind = match self.get_kind(kind_name) {
                    Ok(kind) => kind,
                    Err(error) => { self.error_handler.push_error(error); return; }
                };
                match self.symbol_table.add_variable(&mut self.program_metadata, name, kind) {
                    Ok(SymbolType::Variable { index, variable_index }) => {
                        ast.variables_count += 1;
                        ResolvedType::Assignment(index, variable_index, kind)
                    }
                    Err(SymbolType::Variable { index, variable_index }) => ResolvedType::Assignment(index, variable_index, kind),
                    _ => unreachable!()
                }
            }
            NodeType::Variable(name) => {
                match self.symbol_table.resolve(&name) {
                    Ok(SymbolType::Variable { index, variable_index }) => ResolvedType::Variable(index, variable_index),
                    Err(error_type) => { self.semantic_error_pusher(station.start, error_type); return; },
                    _ => { self.semantic_error_pusher(station.start, SemanticErrorType::UndefinedIdentifier(name)); return; },
                }
            },
            NodeType::DefineFunction { operator, parameters, body, result_name: result_kind_name } => {
                let mut child_ast = AST { nodes: Vec::with_capacity(body.len()), .. AST::default() };
                self.total_define_function_count += 1;
                self.symbol_table.new_scope();
                let errors_before = self.error_handler.errors.len();
                let parameters_kind = self.collect_parameter_kind(parameters, &mut child_ast, station.start);
                self.collect_declarations(&body);
                let body = self.solve(body, &mut child_ast, &mut PipelineContext::NotInPipeline);
                child_ast.nodes = body;
                self.symbol_table.pop_scope();
                if self.error_handler.errors.len() > errors_before {
                    return;
                }
                let Ok(SymbolType::Function(function_id)) = self.symbol_table.resolve(&operator) else { return; };
                let function = self.program_metadata.find_function(operator, function_id, parameters_kind).unwrap();
                let result = match self.get_kind(result_kind_name) {
                    Ok(kind) => kind,
                    Err(error) => { self.error_handler.push_error(error); return; },
                };
                ResolvedType::DefineFunction { function_index: function.signature_index, body: child_ast, result }
            },
            NodeType::Pipeline(stations) => {
                self.pipelines.push(vec![]);
                let mut stations = self.solve(stations, ast, &mut PipelineContext::InPipeline { station_index: 0 });
                self.solve_relative_reference(&mut stations);
                let pipeline = self.pipelines.pop().unwrap();
                ast.max_relative_reference = std::cmp::max(ast.max_relative_reference, pipeline.len() as u8);
                ResolvedType::Pipeline(stations)
            },
            NodeType::Condition {branches, final_branch} => {
                let mut resolved_branches = Vec::with_capacity(branches.len());
                for branch in branches {
                    resolved_branches.push(ConditionBranch {
                        condition: self.solve(branch.condition, ast, pipeline_context),
                        body: self.solve(branch.body, ast, pipeline_context)
                    })
                }
                let final_branch = self.solve(final_branch, ast, pipeline_context);
                ResolvedType::Condition {branches: resolved_branches, final_branch}
            },
            NodeType::Return(value) => {
                let value = match self.solve(vec![*value], ast, pipeline_context).pop() {
                    Some(value) => value,
                    None => return
                };
                ResolvedType::Return(Box::new(value))
            },
            NodeType::Array(elements) => {
                let elements = self.solve(elements, ast, pipeline_context);
                ResolvedType::Array(elements)
            },
            NodeType::Struct { .. } => return,
            NodeType::StructInstantiation { name, field_names, field_values } => {
                let station_context = match pipeline_context {
                    PipelineContext::InPipeline { station_index } => &mut PipelineContext::InStation { station_index: *station_index },
                    anything_else => anything_else
                };
                let index = match self.symbol_table.resolve_type(&name) {
                    Ok(SymbolType::Structure(index)) => index,
                    Ok(_) => { self.type_error_pusher(station.start, TypeErrorType::NotAStruct(name)); return; },
                    Err(error_type) => { self.semantic_error_pusher(station.start, error_type); return; },
                };
                let mut unique_field_names = HashSet::with_capacity(field_names.len());
                for field_name in &field_names {
                    if !unique_field_names.insert(field_name) {
                        self.semantic_error_pusher(station.start, SemanticErrorType::DuplicateParameter(field_name.clone()));
                    }
                }
                match self.program_metadata.resolve_struct(name, index, &field_names) {
                    Ok(mut field_kind_indices) => {
                        let mut field_values = self.solve(field_values, ast, station_context);
                        self.field_reordering(&mut field_kind_indices, &mut field_values);
                        ResolvedType::StructInstantiation { index, field_kind_indices, field_values }
                    },
                    Err(errors) => { errors.into_iter().for_each(|error| self.semantic_error_pusher(station.start, error)); return; },
                }
            },
            NodeType::FieldAccess { name, fields_name } => {
                match self.symbol_table.resolve(&name) {
                    Ok(SymbolType::Variable { index, variable_index }) => ResolvedType::FieldAccess { index, variable_index, struct_name: name, fields_name },
                    Ok(_) => { self.type_error_pusher(station.start, TypeErrorType::NotAStruct(name)); return; },
                    Err(error_type) => { self.semantic_error_pusher(station.start, error_type); return; },
                }
            },
        }})
    }

    fn collect_parameter_kind(&mut self, parameters: Vec<Parameter>, child_ast: &mut AST, start: usize) -> Vec<Kind> {
        let mut parameters_kind = Vec::with_capacity(parameters.len());
        for parameter in parameters {
            let kind = match self.get_kind(parameter.kind) {
                Ok(kind) => kind,
                Err(error) => { self.error_handler.push_error(error); continue; }
            };
            match self.symbol_table.add_variable(&mut self.program_metadata, parameter.name.clone(), kind) {
                Ok(SymbolType::Variable { .. }) => {
                    child_ast.arity += 1;
                    parameters_kind.push(kind);
                },
                Err(SymbolType::Variable { .. }) => self.semantic_error_pusher(start, SemanticErrorType::DuplicateParameter(parameter.name)),
                _ => unreachable!()
            }
        }
        parameters_kind
    }

    fn field_reordering(&self, field_kind_indices: &mut [u8], field_values: &mut [ResolvedNode]) {
        for i in 0..field_values.len() {
            while field_kind_indices[i] as usize != i {
                let target = field_kind_indices[i] as usize;
                field_values.swap(i, target);
                field_kind_indices.swap(i, target);
            }
        }
    }

    fn add_relative_reference(&mut self, index_in_stations: u16) -> SymbolType {
        let pipeline = self.pipelines.last_mut().unwrap();
        for (index, relative_reference) in pipeline.iter().enumerate() {
            if relative_reference.index_in_stations == index_in_stations {
                return SymbolType::Variable { index: index as u16, variable_index: relative_reference.variable_index }
            }
        };
        let index = pipeline.len() as u16;
        let variable_index = self.program_metadata.add_relative_reference();
        pipeline.push(RelativeReference { index_in_stations, variable_index });
        SymbolType::Variable { index, variable_index }
    }

    fn solve_relative_reference(&self, stations: &mut Vec<ResolvedNode>) {
        let pipeline = self.pipelines.last().unwrap();
        for (index, relative_reference) in pipeline.iter().enumerate().rev() {
            stations.insert(
                relative_reference.index_in_stations as usize + 1,
                ResolvedNode { start: 0, end: 0,
                    kind: ResolvedType::StationCapture(index as u16, relative_reference.variable_index)
            });
        }
    }

    fn get_kind(&mut self, kind: TypeExpression) -> Result<Kind, Error> {
        match &kind {
            TypeExpression::Primitive { .. } => self.get_primitive_kind(kind),
            TypeExpression::Generic { .. } => self.get_generic_kind(kind),
        }
    }

    fn get_primitive_kind(&mut self, kind: TypeExpression) -> Result<Kind, Error> {
        let TypeExpression::Primitive { name, start, .. } = kind else { unreachable!() };
        match name.as_str() {
            "nil" => Ok(Kind::Nil),
            "boolean" => Ok(Kind::Boolean),
            "integer" => Ok(Kind::Integer),
            "float" => Ok(Kind::Float),
            "string" => Ok(Kind::String),
            struct_name => match self.symbol_table.resolve_type(struct_name) {
                Ok(SymbolType::Structure(index)) => Ok(Kind::Struct(index)),
                _ => Err(self.make_type_error(start, TypeErrorType::InvalidTypeError(name))),
            }
        }
    }

    fn get_generic_kind(&mut self, kind: TypeExpression) -> Result<Kind, Error> {
        match kind {
            TypeExpression::Generic { arguments, .. } => {
                let argument_kinds = arguments.into_iter().map(|argument| self.get_kind(argument)).collect::<Result<Vec<_>, _>>()?;
                let index = self.program_metadata.add_generic_type(argument_kinds) as u16;
                Ok(Kind::Array(index))
            },
            _ => unreachable!()
        }
    }

    fn semantic_error_pusher(&mut self, start: usize, kind: SemanticErrorType) {
        self.error_handler.push_error(self.make_semantic_error(start, kind))
    }

    fn make_semantic_error(&self, start: usize, kind: SemanticErrorType) -> Error {
        let (line, column) = self.source_code.find_line_column(start);
        SemanticError { line, column, kind }.into()
    }

    fn type_error_pusher(&mut self, start: usize, kind: TypeErrorType) {
        self.error_handler.push_error(self.make_type_error(start, kind));
    }

    fn make_type_error(&self, start: usize, kind: TypeErrorType) -> Error {
        let (line, column) = self.source_code.find_line_column(start);
        TypeError { line, column, kind }.into()
    }
}
