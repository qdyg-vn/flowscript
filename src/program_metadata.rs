use std::collections::hash_map::Entry;
use std::collections::HashMap;
use crate::error_handler::{SemanticErrorType, TypeErrorType};
use crate::value::{get_kind_display, Kind, KindDisplay, Structure, FunctionSignature, Function, FunctionInformation, GenericType, GenericTypeInterner};

#[derive(Default)]
pub struct ProgramMetadata {
    variables: Vec<Kind>,
    pub structures: Vec<Structure>,
    functions: HashMap<FunctionSignature, Function>,
    function_list: Vec<FunctionInformation>, // for error handler only
    pub generic_types: GenericTypeInterner,
}

impl ProgramMetadata {
    pub fn get_functions_length(&self) -> usize { self.functions.len() }

    pub fn push_variable(&mut self, variable: Kind) -> u32 {
        let index = self.variables.len() as u32;
        self.variables.push(variable);
        index
    }

    pub fn add_relative_reference(&mut self) -> u32 {
        let variable_index = self.variables.len() as u32;
        self.variables.push(Kind::Undefined);
        variable_index
    }

    fn compute_field_offsets(&self, field_kinds: &[Kind]) -> Vec<u16> {
        let mut current_offset = 0;
        field_kinds.iter().map(|&kind| {
            let offset = current_offset;
            current_offset += kind.size();
            offset
        }).collect()
    }

    pub fn push_structure(&mut self, name: String, field_kind_indices: HashMap<String, u8>, field_kinds: Vec<Kind>) -> u16 {
        let fields_offset = self.compute_field_offsets(&field_kinds);
        let index = self.structures.len() as u16;
        self.structures.push(Structure { name, field_kind_indices, field_kinds, fields_offset });
        index
    }

    pub fn add_function(&mut self, existing_function_id: Option<usize>, parameters_kind: Vec<Kind>, result: Kind) -> Result<Option<usize>, SemanticErrorType> {
        let signature_index = self.functions.len();
        let function_id = existing_function_id.unwrap_or(signature_index);
        let parameter_displays = parameters_kind.iter().map(|&kind| self.get_kind_display(kind)).collect();
        let result_display = self.get_kind_display(result);
        let function_signature = FunctionSignature { function_id, parameters_kind };
        let function = Function { signature_index, result };
        let function_information = FunctionInformation { function_id, parameter_displays, result_display };
        if self.functions.contains_key(&function_signature) {
            return Err(SemanticErrorType::DuplicateFunctionDefinition)
        }
        self.functions.insert(function_signature, function);
        self.function_list.push(function_information);
        Ok(if existing_function_id.is_none() { Some(function_id) } else { None })
    }

    pub fn add_generic_type(&mut self, elements: Vec<Kind>) -> usize {
        let generic_type = GenericType { elements };
        let index = self.generic_types.types.len();
        match self.generic_types.indices.entry(generic_type.clone()) {
            Entry::Vacant(entry) => {
                entry.insert(index);
                self.generic_types.types.push(generic_type);
                index
            }
            Entry::Occupied(entry) => *entry.get()
        }
    }

    pub fn get_variable_kind(&self, index: usize) -> Kind {
        self.variables[index]
    }

    pub fn replace_variable_kind(&mut self, index: usize, kind: Kind) {
        self.variables[index] = kind;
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
        let Kind::Struct(struct_index) = self.variables[variable_index as usize] else {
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

    pub fn find_function(&self, name: String, id: usize, parameters_kind: Vec<Kind>) -> Result<Function, TypeErrorType> {
        let function = FunctionSignature { function_id: id, parameters_kind: parameters_kind.clone() };
        match self.functions.get(&function) {
            Some(function_index) => Ok(*function_index),
            None => {
                let signatures = self.function_list.iter().filter(|function| function.function_id == id).cloned().collect();
                let parameter_displays = parameters_kind.into_iter().map(|kind| self.get_kind_display(kind)).collect();
                Err(TypeErrorType::NoFunctionFound { name, arguments: parameter_displays, signatures } )
            },
        }
    }

    pub fn get_kind_display(&self, kind: Kind) -> KindDisplay {
        get_kind_display(&self.structures, &self.generic_types.types, kind)
    }
}
