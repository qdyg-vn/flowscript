use crate::node::{ResolvedType, AST, ResolvedNode};
use crate::builtins::{get_builtin, BuiltinFunction};
use crate::value::{LightValue, Value};
use crate::error_handler::ErrorHandler;

pub struct Optimizer {
    error_handler: ErrorHandler,
}

impl Optimizer {
    pub fn new(error_handler: ErrorHandler) -> Self {
        Self { error_handler }
    }

    pub fn optimizer(mut self, mut ast: AST) -> (AST, ErrorHandler) {
        self.optimize(&mut ast.nodes);
        if !self.error_handler.errors.is_empty() { self.error_handler.report_exit() }
        (ast, self.error_handler)
    }

    fn optimize(&mut self, stations: &mut Vec<ResolvedNode>) {
        let return_index = stations.iter().position(|station| matches!(station.kind, ResolvedType::Return(_))).map(|index| index + 1);
        if let Some(index) = return_index {
            stations.truncate(index);
        }
        for station in stations {
            self.optimize_node(station)
        }
    }

    fn optimize_node(&mut self, station: &mut ResolvedNode) {
        match &mut station.kind {
            ResolvedType::BuiltinCall { .. } => self.builtin_node(station),
            ResolvedType::DefineFunction { body: AST { nodes, .. }, .. } => self.optimize(nodes),
            ResolvedType::Call { arguments, .. } => self.optimize(arguments),
            ResolvedType::Pipeline(station) => self.optimize(station),
            ResolvedType::Condition { .. } => self.condition_node(station),
            ResolvedType::Array(arguments) => self.optimize(arguments),
            ResolvedType::Return(value) => self.optimize_node(value),
            _ => {}
        }
    }

    fn builtin_node(&mut self, station: &mut ResolvedNode) {
        let ResolvedType::BuiltinCall { index, arguments: argument_nodes } = &mut station.kind else { unreachable!() };
        let builtin = get_builtin(*index);
        let function = match builtin.function {
            BuiltinFunction::Math(function) | BuiltinFunction::Compare(function) | BuiltinFunction::Casting(function) | BuiltinFunction::Collection(function) => function,
            _ => return
        };
        let mut arguments = Vec::with_capacity(argument_nodes.len());
        let mut only_have_literal_node = true;
        for mut argument in argument_nodes {
            arguments.push(match &argument.kind {
                ResolvedType::Literal(LightValue::Float(value)) => Value::Float(*value),
                ResolvedType::Literal(LightValue::Integer(value)) => Value::Integer(*value),
                ResolvedType::HeavyLiteral(Value::String(value)) => Value::String(value.clone()),
                ResolvedType::Condition { .. } => { self.condition_node(&mut argument); only_have_literal_node = false; continue }
                ResolvedType::BuiltinCall { .. } => {
                    self.builtin_node(argument);
                    match &argument.kind {
                        ResolvedType::Literal(LightValue::Float(value)) => Value::Float(*value),
                        ResolvedType::Literal(LightValue::Integer(value)) => Value::Integer(*value),
                        ResolvedType::HeavyLiteral(Value::String(value)) => Value::String(value.clone()),
                        _ => { only_have_literal_node = false; continue }
                    }
                }
                _ => { only_have_literal_node = false; continue }
            })
        }
        if !only_have_literal_node { return }
        station.kind = match function(arguments) {
            Ok(Value::Boolean(value)) => ResolvedType::Literal(LightValue::Boolean(value)),
            Ok(Value::Float(value)) => ResolvedType::Literal(LightValue::Float(value)),
            Ok(Value::Integer(value)) => ResolvedType::Literal(LightValue::Integer(value)),
            Ok(Value::String(value)) => ResolvedType::HeavyLiteral(Value::String(value)),
            Ok(_) => todo!(),
            Err(error) => { self.error_handler.push_error(error); return }
        }
    }

    fn condition_node(&mut self, station: &mut ResolvedNode) {
        let ResolvedType::Condition { branches, final_branch } = &mut station.kind else { unreachable!() };
        for branch in branches.iter_mut() {
            self.optimize(&mut branch.condition);
            self.optimize(&mut branch.body);
        }
        let mut have_condition_always_true = false;
        branches.retain(|branch| {
            if have_condition_always_true { return false }
            match branch.condition.last().unwrap().kind {
                ResolvedType::Literal(LightValue::Boolean(boolean)) => {
                    if boolean { have_condition_always_true = true }
                    boolean
                }
                _ => true
            }
        });
        if have_condition_always_true {
            *final_branch = vec![]
        }
    }
}
