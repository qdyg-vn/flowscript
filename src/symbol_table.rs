use crate::builtins::BUILTIN_TABLE;
use crate::error_handler::SemanticErrorType;
use std::collections::HashMap;
use crate::program_metadata::ProgramMetadata;
use crate::value::Kind;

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
    Function(usize),
    Structure(u16),
    Builtin(u16),
}

#[derive(Debug, Default)]
pub struct SymbolTable {
    builtins: HashMap<String, u16>,
    scopes: Vec<Scope>,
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

    pub fn add_variable(&mut self, program_metadata: &mut ProgramMetadata, variable: String, kind: Kind) -> Result<SymbolType, SymbolType> {
        let last_scope = self.scopes.last_mut().unwrap();
        if let Some(&symbol) = last_scope.values.get(&variable) && matches!(symbol, SymbolType::Variable { .. }) {
            return Err(symbol)
        }
        let variable_index = program_metadata.push_variable(kind);
        let index = last_scope.scope_variable_index;
        last_scope.scope_variable_index += 1;
        let new_symbol = SymbolType::Variable { index, variable_index };
        last_scope.values.insert(variable, new_symbol);
        Ok(new_symbol)
    }

    pub fn add_struct(&mut self, program_metadata: &mut ProgramMetadata, name: &str, field_kind_indices: HashMap<String, u8>, field_kinds: Vec<Kind>) -> Option<SemanticErrorType> {
        let last_scope = self.scopes.last_mut().unwrap();
        if last_scope.types.contains_key(name) {
            return Some(SemanticErrorType::DuplicateStructDefinition)
        }
        let index = program_metadata.push_structure(name.to_string(), field_kind_indices, field_kinds);
        let new_symbol = SymbolType::Structure(index);
        last_scope.types.insert(name.to_string(), new_symbol);
        None
    }

    pub fn add_function(&mut self, program_metadata: &mut ProgramMetadata, function_name: &str, parameters_kind: Vec<Kind>, result: Kind) -> Option<SemanticErrorType> {
        let last_scope = self.scopes.last_mut().unwrap();
        let existing_function_id = match last_scope.values.get(function_name) {
            Some(SymbolType::Function(function_id)) => Some(*function_id),
            Some(_) => todo!(),
            None => None,
        };
        match program_metadata.add_function(existing_function_id, parameters_kind, result) {
            Ok(Some(new_function_id)) => {
                let new_symbol = SymbolType::Function(new_function_id);
                last_scope.values.insert(function_name.to_string(), new_symbol);
                None
            },
            Ok(None) => None,
            Err(error) => Some(error)
        }
    }

    pub fn resolve_variable(&self, name: &str) -> Result<SymbolType, SemanticErrorType> {
        if let Some(symbol) = self.scopes.last().unwrap().values.get(name) {
            return Ok(*symbol)
        }
        Err(SemanticErrorType::UndefinedIdentifier(name.into()))
    }

    pub fn resolve_function(&self, name: &str) -> Result<SymbolType, SemanticErrorType> {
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
}