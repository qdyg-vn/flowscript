use crate::builtins::BUILTIN_TABLE;
use crate::error_handler::{SemanticErrorType, TypeErrorType};
use std::collections::{hash_map::Entry, HashMap};
use std::fmt;
use crate::value::{get_kind_display, Kind, KindDisplay};

#[derive(Debug, Hash, Eq, PartialEq)]
struct FunctionSignature {
    id: u32,
    parameters_kind: Vec<Kind>,
}

#[derive(Debug, Copy, Clone)]
pub struct Function {
    pub index: u32,
    pub result: Kind,
}

#[derive(Debug, Clone)]
pub struct FunctionInformation {
    pub id: u32,
    pub parameter_displays: Vec<KindDisplay>,
    pub result_display: KindDisplay,
}

impl fmt::Display for FunctionInformation {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "(")?;
        for (index, kind) in self.parameter_displays.iter().enumerate() {
            if index > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{}", kind)?;
        }
        write!(f, "): {}", self.result_display)
    }
}

#[derive(Debug)]
pub struct Structure {
    pub name: String,
    field_kind_indices: HashMap<String, u8>,
    field_kinds: Vec<Kind>,
    fields_offset: Vec<u16>,
}

#[derive(Debug, Clone, Copy)]
pub struct RelativeReference {
    pub index_in_stations: u16,
    pub variable_index: u32,
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct GenericType {
    pub elements: Vec<Kind>
}

#[derive(Debug, Default)]
struct Scope {
    values: HashMap<String, SymbolType>,
    types: HashMap<String, SymbolType>,
    scope_variable_index: u16,
}

#[derive(Copy, Clone, Debug)]
pub enum SymbolType {
    Variable {
        index: u16,
        variable_index: u32,
    },
    Function(u32),
    Structure(u16),
    Builtin(u16),
}

#[derive(Debug, Default)]
pub struct SymbolTable {
    builtins: HashMap<String, u16>,
    scopes: Vec<Scope>,
    pub all_variable: Vec<Kind>,
    functions: HashMap<FunctionSignature, Function>,
    function_list: Vec<FunctionInformation>, // for error handler only
    pub structures: Vec<Structure>,
    pub generic_type_indices: HashMap<GenericType, usize>,
    pub generic_types: Vec<GenericType>,
    pub pipeline: Vec<RelativeReference>,
}

impl SymbolTable {
    pub fn with_builtins() -> Self {
        let mut table = Self {
            scopes: vec![Scope::default()],
            ..Self::default()
        };
        for (index, &function) in BUILTIN_TABLE.iter().enumerate() {
            table.builtins.insert(function.name.to_string(), index as u16);
        }
        table
    }

    pub fn new_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    pub fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub fn add_variable(&mut self, variable: String, kind: Kind) -> Result<SymbolType, SymbolType> {
        let scope = self.scopes.len() as u16 - 1;
        let last_scope = self.scopes.last_mut().unwrap();
        match last_scope.values.entry(variable) {
            Entry::Vacant(entry) => {
                let variable_index = self.all_variable.len() as u32;
                let index = last_scope.scope_variable_index;
                self.all_variable.push(kind);
                last_scope.scope_variable_index += 1;
                let new_symbol = SymbolType::Variable { index, variable_index };
                entry.insert(new_symbol);
                Ok(new_symbol)
            }
            Entry::Occupied(mut entry) => {
                match entry.get() {
                    SymbolType::Variable { .. } => Err(*entry.get()),
                    SymbolType::Function(_) | SymbolType::Builtin(_) => {
                        let variable_index = self.all_variable.len() as u32;
                        let index = last_scope.scope_variable_index;
                        self.all_variable.push(kind);
                        last_scope.scope_variable_index += 1;
                        let new_symbol = SymbolType::Variable { index, variable_index };
                        entry.insert(new_symbol);
                        Ok(new_symbol)
                    }
                    _ => unreachable!()
                }
            }
        }
    }

    pub fn add_struct(&mut self, name: &str, field_kind_indices: HashMap<String, u8>, field_kinds: Vec<Kind>) -> Option<SemanticErrorType> {
        let fields_offset = self.compute_field_offsets(&field_kinds);
        let last_scope = self.scopes.last_mut().unwrap();
        match last_scope.types.entry(name.to_string()) {
            Entry::Vacant(entry) => {
                let index = self.structures.len() as u16;
                self.structures.push(Structure { name: name.to_string(), field_kind_indices, field_kinds, fields_offset });
                let new_symbol = SymbolType::Structure(index);
                entry.insert(new_symbol);
                None
            }
            Entry::Occupied(_) => Some(SemanticErrorType::DuplicateStructDefinition)
        }
    }

    fn compute_field_offsets(&self, field_kinds: &[Kind]) -> Vec<u16> {
        let mut current_offset = 0;
        field_kinds.iter().map(|&kind| {
            let offset = current_offset;
            current_offset += kind.size();
            offset
        }).collect()
    }

    pub fn resolve_struct(&self, struct_name: String, struct_index: u16, field_names: &Vec<String>) -> Result<Vec<u8>, Vec<SemanticErrorType>> {
        let structure = &self.structures[struct_index as usize];
        let mut field_kind_indices = Vec::new();
        let mut errors = Vec::new();
        for field_name in field_names {
            if let Some(index) = structure.field_kind_indices.get(field_name) {
                field_kind_indices.push(*index);
            } else {
                errors.push(SemanticErrorType::NoFieldFound { struct_name: struct_name.clone(), field_name: field_name.clone() });
            }
        }
        for field_name in structure.field_kind_indices.keys() {
            if !field_names.contains(field_name) {
                errors.push(SemanticErrorType::MissingField { struct_name: struct_name.clone(), field_name: field_name.clone() });
            }
        }
        if errors.is_empty() { Ok(field_kind_indices) } else { Err(errors) }
    }

    pub fn find_struct_index(&self, variable_name: &str, variable_index: u32) -> Result<u16, TypeErrorType> {
        let Kind::Struct(struct_index) = self.all_variable[variable_index as usize] else {
            return Err(TypeErrorType::NotAStruct(variable_name.to_string()))
        };
        Ok(struct_index)
    }

    pub fn find_field_index(&self, struct_name: &str, struct_index: u16, field_name: &str) -> Result<u8, SemanticErrorType> {
        let structure = &self.structures[struct_index as usize];
        match structure.field_kind_indices.get(field_name) {
            Some(index) => Ok(*index),
            None => Err(SemanticErrorType::NoFieldFound { struct_name: struct_name.to_string(), field_name: field_name.to_string() }),
        }
    }

    pub fn get_field_offset(&self, struct_index: u16, field_index: u8) -> u16 {
        let structure = &self.structures[struct_index as usize];
        structure.fields_offset[field_index as usize]
    }

    pub fn get_field_kind(&self, struct_index: u16, field_index: u8) -> Kind {
        let structure = &self.structures[struct_index as usize];
        structure.field_kinds[field_index as usize]
    }

    pub fn check_struct_fields(&self, struct_index: u16, field_kind_indices: &[u8], field_kinds: &[Kind]) -> Vec<TypeErrorType> {
        let mut errors = Vec::with_capacity(field_kind_indices.len());
        let structure = &self.structures[struct_index as usize];
        for (index, field_kind) in field_kind_indices.iter().zip(field_kinds) {
            let expected_kind = structure.field_kinds[*index as usize];
            if expected_kind != *field_kind {
                errors.push(TypeErrorType::TypeMismatch { expected_kind: self.get_kind_display(expected_kind), found_kind: self.get_kind_display(*field_kind) })
            }
        }
        errors
    }

    pub fn add_relative_reference(&mut self, index_in_stations: u16, kind: Kind) -> SymbolType {
        for (index, relative_reference) in self.pipeline.iter().enumerate() {
            if relative_reference.index_in_stations == index_in_stations {
                return SymbolType::Variable { index: index as u16, variable_index: relative_reference.variable_index }
            }
        };
        let index = self.pipeline.len() as u16;
        let variable_index = self.all_variable.len() as u32;
        self.pipeline.push(RelativeReference { index_in_stations, variable_index });
        self.all_variable.push(kind);
        SymbolType::Variable { index, variable_index }
    }

    pub fn add_function(&mut self, function_name: &str, parameters_kind: Vec<Kind>, result: Kind) -> Option<SemanticErrorType> {
        let function_index = self.functions.len() as u32;
        let parameter_displays = parameters_kind.iter().map(|&kind| self.get_kind_display(kind)).collect();
        let result_display = self.get_kind_display(result);
        let last_scope = self.scopes.last_mut().unwrap();
        match last_scope.values.entry(function_name.to_string()) {
            Entry::Vacant(entry) => {
                let function_signature = FunctionSignature { id: function_index, parameters_kind: parameters_kind.clone() };
                let function = Function { index: function_index, result };
                let function_information = FunctionInformation { id: function_index, parameter_displays, result_display };
                self.functions.insert(function_signature, function);
                self.function_list.push(function_information);
                let new_symbol = SymbolType::Function(function_index);
                entry.insert(new_symbol);
                None
            }
            Entry::Occupied(entry) => {
                let SymbolType::Function(id) = entry.get() else { todo!() };
                let function_signature = FunctionSignature { id: *id, parameters_kind: parameters_kind.clone() };
                match self.functions.entry(function_signature) {
                    Entry::Vacant(entry) => {
                        entry.insert(Function { index: function_index, result });
                        self.function_list.push(FunctionInformation { id: *id, parameter_displays, result_display });
                        None
                    },
                    Entry::Occupied(_) => Some(SemanticErrorType::DuplicateFunctionDefinition),
                }
            }
        }
    }

    pub fn find_function(&self, name: String, id: u32, parameters_kind: Vec<Kind>) -> Result<Function, TypeErrorType> {
        let function = FunctionSignature { id, parameters_kind: parameters_kind.clone() };
        match self.functions.get(&function) {
            Some(function_index) => Ok(*function_index),
            None => {
                let signatures = self.function_list.iter().filter(|function| function.id == id).cloned().collect();
                let parameter_displays = parameters_kind.into_iter().map(|kind| self.get_kind_display(kind)).collect();
                Err(TypeErrorType::NoFunctionFound { name, arguments: parameter_displays, signatures } )
            },
        }
    }

    pub fn add_generic_type(&mut self, elements: Vec<Kind>) -> usize {
        let generic_type = GenericType { elements };
        let index = self.generic_types.len();
        match self.generic_type_indices.entry(generic_type.clone()) {
            Entry::Vacant(entry) => {
                entry.insert(index);
                self.generic_types.push(generic_type);
                index
            }
            Entry::Occupied(entry) => *entry.get()
        }
    }

    pub fn resolve(&self, name: &str) -> Result<SymbolType, SemanticErrorType> {
        for scope in self.scopes.iter().rev() {
            if let Some(symbol) = scope.values.get(name) {
                return Ok(*symbol)
            }
        }
        if let Some(&index) = self.builtins.get(name) {
            return Ok(SymbolType::Builtin(index))
        }
        Err(SemanticErrorType::UndefinedIdentifier(name.into()))
    }

    pub fn resolve_type(&self, name: &str) -> Result<SymbolType, SemanticErrorType> {
        for scope in self.scopes.iter().rev() {
            if let Some(symbol) = scope.types.get(name) {
                return Ok(*symbol)
            }
        }
        Err(SemanticErrorType::UndefinedIdentifier(name.into()))
    }

    pub fn get_kind_display(&self, kind: Kind) -> KindDisplay {
        get_kind_display(&self.structures, &self.generic_types, kind)
    }
}