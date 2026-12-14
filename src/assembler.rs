use crate::instructions::{Bytecode, Instruction};
use crate::memory::Memory;
use crate::constants_pool::ConstantsPool;
use crate::value::{LightValue, Value};
use crate::virmac::VMConfig;

#[derive(Default)]
pub struct Assembler {
    memory: Memory,
    constants_pool: ConstantsPool,
    heavy_constants_offset: Vec<u32>,
}

impl Assembler {
    pub fn new(memory: Memory, constants_pool: ConstantsPool) -> Self {
        Self {
            memory,
            constants_pool,
            ..Self::default()
        }
    }

    pub fn assemble_map(mut self) -> VMConfig {
        self.assemble_heavy_constants();
        let a = self.assemble_function();
        let main_function_index = *a.last().unwrap() as usize;
        VMConfig {
            memory: self.memory,
            main_function_index
        }
    }

    fn assemble_heavy_constants(&mut self) {
        for constant in std::mem::take(&mut self.constants_pool.heavy_constants) {
            match constant {
                Value::String(string) => {
                    self.heavy_constants_offset.push(self.memory.permanent_space.len() as u32);
                    let string_bytes = string.into_bytes();
                    self.memory.permanent_space.extend_from_slice(&string_bytes.len().to_le_bytes());
                    self.memory.permanent_space.extend_from_slice(&string_bytes)
                },
                _ => unreachable!()
            }
        };
    }

    fn assemble_function(&mut self) -> Vec<u32> {
        let mut function_offsets = Vec::new();
        let mut call_instructions_position = Vec::new();
        for function in std::mem::take(&mut self.constants_pool.functions) {
            function_offsets.push(self.memory.functions.len() as u32);
            let variables_count_length = 2;
            let arity_length = 1;
            let max_relative_reference_length = 1;
            let length_length = 8;
            let mut byte_position = self.memory.functions.len() + variables_count_length + arity_length + max_relative_reference_length + length_length;
            let mut byte_chunk = function.variables_count.to_le_bytes().to_vec();
            byte_chunk.extend_from_slice(&[function.arity, function.max_relative_reference]);
            self.assemble_instruction(function.instructions, &mut byte_position, &mut byte_chunk, &mut call_instructions_position);
            self.memory.functions.extend_from_slice(&(byte_chunk.len() - variables_count_length - arity_length - max_relative_reference_length).to_le_bytes());
            self.memory.functions.extend_from_slice(&byte_chunk)
        };
        for position in call_instructions_position {
            let function_index = u32::from_le_bytes(self.memory.functions[position as usize + 1..=position as usize + 4].try_into().unwrap());
            let function_offset = function_offsets[function_index as usize].to_le_bytes();
            self.memory.functions[position as usize + 1..=position as usize + 4].copy_from_slice(&function_offset);
        }
        function_offsets
    }

    fn assemble_instruction(&mut self, instructions: Vec<Instruction>, byte_position: &mut usize, byte_chunk: &mut Vec<u8>, call_instructions_position: &mut Vec<u32>) {
        let chunk_size = instructions.len();
        let mut position = 0;
        while position < chunk_size {
            let instruction = instructions[position];
            match instruction {
                Instruction::Load(value) => {
                    byte_chunk.push(Bytecode::Load as u8);
                    byte_chunk.push(value.get_kind().to_byte());
                    match value {
                        LightValue::Boolean(boolean) => byte_chunk.push(boolean as u8),
                        LightValue::Nil => {},
                        LightValue::Float(float) => byte_chunk.extend_from_slice(&float.to_le_bytes()),
                        LightValue::Integer(integer) => byte_chunk.extend_from_slice(&integer.to_le_bytes()),
                        _ => unreachable!(),
                    };
                    *byte_position += instruction.get_byte_size();
                },
                Instruction::HeavyLoad(index, kind) => {
                    byte_chunk.push(Bytecode::Load as u8);
                    byte_chunk.push(kind.to_byte());
                    byte_chunk.extend_from_slice(&self.heavy_constants_offset[index as usize].to_le_bytes());
                },
                Instruction::BuiltinCall(index, arity) => {
                    byte_chunk.push(Bytecode::BuiltinCall as u8);
                    byte_chunk.extend_from_slice(&index.to_le_bytes());
                    byte_chunk.extend_from_slice(&arity.to_le_bytes());
                },
                Instruction::Call(index) => {
                    call_instructions_position.push(*byte_position as u32);
                    byte_chunk.push(Bytecode::Call as u8);
                    byte_chunk.extend_from_slice(&index.to_le_bytes());
                },
                Instruction::RelativeReference(x, y) => {
                    byte_chunk.push(Bytecode::RelativeReference as u8);
                    byte_chunk.extend_from_slice(&x.to_le_bytes());
                    byte_chunk.extend_from_slice(&y.to_le_bytes());
                },
                Instruction::Store(index) => {
                    byte_chunk.push(Bytecode::Store as u8);
                    byte_chunk.extend_from_slice(&index.to_le_bytes());
                },
                Instruction::StationCapture(index) => {
                    byte_chunk.push(Bytecode::StationCapture as u8);
                    byte_chunk.extend_from_slice(&index.to_le_bytes());
                },
                Instruction::LoadVariable(index) => {
                    byte_chunk.push(Bytecode::LoadVariable as u8);
                    byte_chunk.extend_from_slice(&index.to_le_bytes());
                },
                Instruction::Return => {
                    byte_chunk.push(Bytecode::Return as u8);
                },
                Instruction::Array(count) => {
                    byte_chunk.push(Bytecode::Array as u8);
                    byte_chunk.extend_from_slice(&count.to_le_bytes());
                },
                Instruction::Jump(index) => {
                    let instruction_byte_length = Bytecode::JUMP_SIZE;
                    byte_chunk.push(Bytecode::Jump as u8);
                    byte_chunk.extend_from_slice(&((*byte_position + instruction_byte_length + self.get_byte_distance(&instructions, position + 1, index)) as u16).to_le_bytes());
                },
                Instruction::JumpIfFalse(index) => {
                    let instruction_byte_length = Bytecode::JUMP_IF_FALSE_SIZE;
                    byte_chunk.push(Bytecode::JumpIfFalse as u8);
                    byte_chunk.extend_from_slice(&((*byte_position + instruction_byte_length + self.get_byte_distance(&instructions, position + 1, index)) as u16).to_le_bytes());
                },
                Instruction::Not => {
                    byte_chunk.push(Bytecode::Not as u8);
                },
                Instruction::Reverse(arity) => {
                    byte_chunk.push(Bytecode::Reverse as u8);
                    byte_chunk.extend_from_slice(&arity.to_le_bytes());
                },
                Instruction::Add(arity, kind) => {
                    byte_chunk.push(Bytecode::Add as u8);
                    byte_chunk.extend_from_slice(&arity.to_le_bytes());
                    byte_chunk.push(kind.to_byte());
                }
                Instruction::Minus(arity, kind) => {
                    byte_chunk.push(Bytecode::Minus as u8);
                    byte_chunk.extend_from_slice(&arity.to_le_bytes());
                    byte_chunk.push(kind.to_byte());
                },
                Instruction::Multiply(arity, kind) => {
                    byte_chunk.push(Bytecode::Multiply as u8);
                    byte_chunk.extend_from_slice(&arity.to_le_bytes());
                    byte_chunk.push(kind.to_byte());
                },
                Instruction::Equal(arity, kind) => {
                    byte_chunk.push(Bytecode::Equal as u8);
                    byte_chunk.extend_from_slice(&arity.to_le_bytes());
                    byte_chunk.push(kind.to_byte());
                },
                Instruction::LessThan(arity, kind) => {
                    byte_chunk.push(Bytecode::LessThan as u8);
                    byte_chunk.extend_from_slice(&arity.to_le_bytes());
                    byte_chunk.push(kind.to_byte());
                },
                Instruction::StructInstantiation(fields_count) => {
                    byte_chunk.push(Bytecode::StructInstantiation as u8);
                    byte_chunk.extend_from_slice(&fields_count.to_le_bytes());
                },
                Instruction::FieldAccess(field_offset) => {
                    byte_chunk.push(Bytecode::FieldAccess as u8);
                    byte_chunk.extend_from_slice(&field_offset.to_le_bytes());
                },
            }
            *byte_position += instruction.get_byte_size();
            position += 1
        }
    }

    fn get_byte_distance(&self, instructions: &[Instruction], mut position: usize, target: u16) -> usize {
        let mut distance = 0;
        while position < target as usize {
            distance += instructions[position].get_byte_size();
            position += 1
        }
        distance
    }
}
