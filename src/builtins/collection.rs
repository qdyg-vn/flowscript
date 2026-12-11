use crate::error_handler::{Error, RuntimeError, RuntimeErrorType, TypeErrorType};
use crate::value::{Kind, Tag, Value};

pub fn length(arguments: Vec<Value>) -> Result<Value, Error> {
    if arguments.len() != 1 {
        return Err(RuntimeError{ kind: RuntimeErrorType::ArityMismatch { function: "length".to_string(), expected_arity: 1, found_arity: arguments.len() } }.into())
    }
    match &arguments[0] {
        Value::Array(array) => Ok(Value::Integer(array.len() as i64)),
        Value::String(string) => Ok(Value::Integer(string.len() as i64)),
        something => Err(RuntimeError{ kind: RuntimeErrorType::NotSequence(something.clone())}.into())
    }
}

pub fn check_push(generic_type: &[Vec<Kind>], arguments: &[Kind]) -> Result<Kind, TypeErrorType> {
    if arguments.len() < 2 {
        return Err(TypeErrorType::InsufficientOperands { function: "push".to_string(), min_arity: 2 });
    }
    let (collection, elements) = arguments.split_first().unwrap();
    let expected_kind = match collection {
        Kind::Array(index) => generic_type[*index as usize][0],
        something_else => return Err(TypeErrorType::TagMismatch { expected_tag: Tag::Array, found_tag: something_else.to_tag()}),
    };
    for &element in elements {
        if expected_kind != element {
            return Err(TypeErrorType::TypeMismatch { expected_kind, found_kind: element })
        }
    }
    Ok(expected_kind)
}

pub fn push(mut arguments: Vec<Value>) -> Result<Value, Error> {
    if arguments.len() < 2 {
        return Err(RuntimeError { kind: RuntimeErrorType::InsufficientOperands { function: "push".to_string(), min_arity: 2 } }.into());
    }
    let value = arguments.remove(0);
    let mut array = match value {
        Value::Array(array) => array,
        something_else => return Err(RuntimeError{ kind: RuntimeErrorType::NotSequence(something_else.clone()) }.into())
    };
    arguments.into_iter().for_each(|element| array.push(element));
    Ok(Value::Array(array))
}

pub fn pop(mut arguments: Vec<Value>) -> Result<Value, Error> {
    if arguments.len() != 1 {
        return Err(RuntimeError{ kind: RuntimeErrorType::ArityMismatch { function: "pop".to_string(), expected_arity: 1, found_arity: arguments.len() } }.into())
    }
    let value = arguments.pop().unwrap();
    let mut array = match value {
        Value::Array(array) => array,
        something_else => return Err(RuntimeError{ kind: RuntimeErrorType::NotSequence(something_else.clone()) }.into())
    };
    array.pop();
    Ok(Value::Array(array))
}
