use crate::constants_pool::ConstantsPool;
use crate::instructions::{Chunk, Instruction};
use crate::node::{ConditionBranch, TypedAST, TypedNode, TypedType};
use crate::value::{Kind, LightValue};

pub struct Emitter {
    constants_pool: ConstantsPool,
}

impl Emitter {
    pub fn new(constants_pool: ConstantsPool) -> Self {
        Self {
            constants_pool,
        }
    }

    pub fn emit(mut self, ast: TypedAST) -> ConstantsPool {
        let mut chunk = Chunk { instructions: Vec::with_capacity(ast.nodes.len()), arity: ast.arity, variables_count: ast.variables_count, max_relative_reference: ast.max_relative_reference };
        self.create_chunk(ast.nodes, &mut chunk);
        self.constants_pool.write_function_body(self.constants_pool.functions.len() - 1, chunk);
        self.constants_pool
    }

    fn create_chunk(&mut self, stations: Vec<TypedNode>, chunk: &mut Chunk) {
        for station in stations {
            self.emit_single_node(station, chunk);
        }
    }

    fn emit_single_node(&mut self, station: TypedNode, chunk: &mut Chunk) {
        match station.kind {
            TypedType::Literal(value) => {
                chunk.instructions.push(Instruction::Load(value))
            },
            TypedType::HeavyLiteral(heavy_value) => {
                let index = self.constants_pool.add_heavy_constant(&heavy_value);
                chunk.instructions.push(Instruction::HeavyLoad(index as u32, heavy_value.get_kind()))
            },
            TypedType::BuiltinCall {index, arguments, ..} => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::BuiltinCall(index, arity))
            },
            TypedType::Call { function_index, arguments, ..} => {
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::Call(function_index))
            },
            TypedType::RelativeReference(x, y, _) => chunk.instructions.push(Instruction::RelativeReference(x, y)),
            TypedType::StationCapture(index, _) => chunk.instructions.push(Instruction::StationCapture(index)),
            TypedType::Assignment(index, _) => chunk.instructions.push(Instruction::Store(index)),
            TypedType::Variable(index, _) => chunk.instructions.push(Instruction::LoadVariable(index)),
            TypedType::DefineFunction { function_index, body, result } => {
                let mut child_chunk = Chunk { instructions: Vec::with_capacity(body.nodes.len()), arity: body.arity, variables_count: body.variables_count, max_relative_reference: body.max_relative_reference };
                self.create_chunk(body.nodes, &mut child_chunk);
                let need_implicit_return = !matches!(child_chunk.instructions.last(), Some(Instruction::Return));
                if need_implicit_return && result == Kind::Nil {
                    child_chunk.instructions.push(Instruction::Load(LightValue::Nil));
                    child_chunk.instructions.push(Instruction::Return);
                }
                self.constants_pool.write_function_body(function_index as usize, child_chunk);
            },
            TypedType::Pipeline(stations) => self.create_chunk(stations, chunk),
            TypedType::Condition {branches, final_branch} => self.emit_condition(branches, final_branch, chunk),
            TypedType::Return(value) => {
                self.emit_single_node(*value, chunk);
                chunk.instructions.push(Instruction::Return)
            },
            TypedType::Array(elements, _) => {
                let count = elements.len() as u32;
                self.create_chunk(elements, chunk);
                chunk.instructions.push(Instruction::Array(count))
            },
            TypedType::Add(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::Add(arity, kind))
            },
            TypedType::Minus(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::Minus(arity, kind))
            },
            TypedType::Multiply(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::Multiply(arity, kind))
            },
            TypedType::Equal(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::Equal(arity, kind))
            },
            TypedType::LessThan(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::LessThan(arity, kind))
            },
            TypedType::GreaterThan(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::Reverse(arity));
                chunk.instructions.push(Instruction::LessThan(arity, kind))
            },
            TypedType::LessThanOrEqual(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::Reverse(arity));
                chunk.instructions.push(Instruction::LessThan(arity, kind));
                chunk.instructions.push(Instruction::Not);
            },
            TypedType::GreaterThanOrEqual(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::LessThan(arity, kind));
                chunk.instructions.push(Instruction::Not);
            },
            TypedType::NotEqual(arguments, kind, _) => {
                let arity = arguments.len() as u16;
                self.create_chunk(arguments, chunk);
                chunk.instructions.push(Instruction::Equal(arity, kind));
                chunk.instructions.push(Instruction::Not);
            },
            TypedType::StructInstantiation { field_values, .. } => {
                let fields_count = field_values.len() as u8;
                for field_value in field_values {
                    self.emit_single_node(field_value, chunk);
                }
                chunk.instructions.push(Instruction::StructInstantiation(fields_count));
            },
            TypedType::FieldAccess { index, fields_offset, .. } => {
                chunk.instructions.push(Instruction::LoadVariable(index));
                fields_offset.into_iter().for_each(|field_offset| chunk.instructions.push(Instruction::FieldAccess(field_offset)));
            },
        }
    }

    fn emit_condition(&mut self, branches: Vec<ConditionBranch<TypedNode>>, final_branch: Vec<TypedNode>, chunk: &mut Chunk) {
        let mut complete_positions = Vec::with_capacity(branches.len());
        for branch in branches {
            self.create_chunk(branch.condition, chunk);
            let branch_position = chunk.instructions.len();
            chunk.instructions.push(Instruction::JumpIfFalse(0));
            self.create_chunk(branch.body, chunk);
            complete_positions.push(chunk.instructions.len());
            chunk.instructions.push(Instruction::Jump(0));
            let next_branch = chunk.instructions.len();
            if let Instruction::JumpIfFalse(target) = &mut chunk.instructions[branch_position] { *target = next_branch as u16 };
        }
        self.create_chunk(final_branch, chunk);
        let end_position = chunk.instructions.len();
        for index in complete_positions {
            if let Instruction::Jump(target) = &mut chunk.instructions[index] { *target = end_position as u16 };
        }
    }
}
