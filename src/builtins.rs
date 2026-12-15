mod casting;
mod io;
mod math;
mod compare;
mod collection;

use std::fmt;
use crate::value::{Kind, Tag, Value};
use casting::{to_string, to_integer, to_float, to_boolean};
use io::print;
use math::{add, minus, multiply};
use compare::{equal, lower_than, greater_than, lower_than_or_equal, greater_than_or_equal, not_equal};
use collection::{length, push, pop};
use crate::builtins::collection::{check_pop, check_push};
use crate::error_handler::{Error, TypeErrorType};
use crate::symbol_table::{GenericType, Structure};

#[derive(Copy, Clone, Debug)]
pub enum BuiltinFunction {
    Math(fn(Vec<Value>) -> Result<Value, Error>),
    IO(fn(Vec<Value>)),
    Casting(fn(Vec<Value>) -> Result<Value, Error>),
    Compare(fn(Vec<Value>) -> Result<Value, Error>),
    Collection(fn(Vec<Value>) -> Result<Value, Error>),
}

#[derive(Copy, Clone, Debug)]
pub struct Builtin {
    pub name: &'static str,
    pub function: BuiltinFunction,
    pub have_instruction: bool,
    pub type_check: TypeCheck,
    pub types: &'static [Signature],
}

impl fmt::Display for Builtin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, signature) in self.types.iter().enumerate() {
            if index > 0 {
                writeln!(f)?;
            }
            write!(f, "fun {}({}", self.name, signature)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Signature {
    pub fixed: &'static [Tag],
    pub variadic: &'static [Tag],
    pub result: Tag,
}

impl fmt::Display for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, tag) in self.fixed.iter().enumerate() {
            if index > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{}", tag)?;
        }
        for tag in self.variadic {
            write!(f, ", ...{}", tag)?;
        }
        write!(f, "): {}", self.result)
    }
}

#[derive(Debug, Copy, Clone)]
pub enum TypeCheck {
    Normal,
    Custom(fn(&[Structure], &[GenericType], &[Kind]) -> Result<Kind, TypeErrorType>),
}

pub const BUILTIN_TABLE: &[Builtin] = &[
    Builtin { name: "+", function: BuiltinFunction::Math(add), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer], variadic: &[Tag::Integer], result: Tag::Integer },
            Signature { fixed: &[Tag::Float], variadic: &[Tag::Float], result: Tag::Float },
            Signature { fixed: &[Tag::String, Tag::String], variadic: &[Tag::String], result: Tag::String },
        ]
    },
    Builtin { name: "-", function: BuiltinFunction::Math(minus), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer], variadic: &[Tag::Integer], result: Tag::Integer },
            Signature { fixed: &[Tag::Float], variadic: &[Tag::Float], result: Tag::Float },
        ]
    },
    Builtin { name: "*", function: BuiltinFunction::Math(multiply), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer, Tag::Integer], variadic: &[Tag::Integer], result: Tag::Integer },
            Signature { fixed: &[Tag::Float, Tag::Float], variadic: &[Tag::Float], result: Tag::Float },
        ]
    },
    Builtin { name: "print", function: BuiltinFunction::IO(print), have_instruction: false, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[], variadic: &[], result: Tag::Nil },
            Signature { fixed: &[Tag::Integer], variadic: &[], result: Tag::Nil },
            Signature { fixed: &[Tag::Float], variadic: &[], result: Tag::Nil },
            Signature { fixed: &[Tag::String], variadic: &[], result: Tag::Nil },
            Signature { fixed: &[Tag::Boolean], variadic: &[], result: Tag::Nil },
            Signature { fixed: &[Tag::Nil], variadic: &[], result: Tag::Nil },
            Signature { fixed: &[Tag::Array], variadic: &[], result: Tag::Nil },
        ]
    },
    Builtin { name: "to_string", function: BuiltinFunction::Casting(to_string), have_instruction: false, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer], variadic: &[], result: Tag::String },
            Signature { fixed: &[Tag::Float], variadic: &[], result: Tag::String },
            Signature { fixed: &[Tag::String], variadic: &[], result: Tag::String },
            Signature { fixed: &[Tag::Boolean], variadic: &[], result: Tag::String },
            Signature { fixed: &[Tag::Nil], variadic: &[], result: Tag::String },
        ]
    },
    Builtin { name: "to_integer", function: BuiltinFunction::Casting(to_integer), have_instruction: false, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer], variadic: &[], result: Tag::Integer },
            Signature { fixed: &[Tag::Float], variadic: &[], result: Tag::Integer },
            Signature { fixed: &[Tag::String], variadic: &[], result: Tag::Integer },
            Signature { fixed: &[Tag::Boolean], variadic: &[], result: Tag::Integer },
        ]
    },
    Builtin { name: "to_float", function: BuiltinFunction::Casting(to_float), have_instruction: false, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer], variadic: &[], result: Tag::Float },
            Signature { fixed: &[Tag::Float], variadic: &[], result: Tag::Float },
            Signature { fixed: &[Tag::String], variadic: &[], result: Tag::Float },
            Signature { fixed: &[Tag::Boolean], variadic: &[], result: Tag::Float },
        ]
    },
    Builtin { name: "to_boolean", function: BuiltinFunction::Casting(to_boolean), have_instruction: false, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer], variadic: &[], result: Tag::Boolean },
            Signature { fixed: &[Tag::Float], variadic: &[], result: Tag::Boolean },
            Signature { fixed: &[Tag::String], variadic: &[], result: Tag::Boolean },
            Signature { fixed: &[Tag::Boolean], variadic: &[], result: Tag::Boolean },
            Signature { fixed: &[Tag::Nil], variadic: &[], result: Tag::Boolean },
        ]
    },
    Builtin { name: "==", function: BuiltinFunction::Compare(equal), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer, Tag::Integer], variadic: &[Tag::Integer], result: Tag::Boolean },
            Signature { fixed: &[Tag::Float, Tag::Float], variadic: &[Tag::Float], result: Tag::Boolean },
            Signature { fixed: &[Tag::String, Tag::String], variadic: &[Tag::String], result: Tag::Boolean },
            Signature { fixed: &[Tag::Boolean, Tag::Boolean], variadic: &[Tag::Boolean], result: Tag::Boolean },
        ]
    },
    Builtin { name: "<", function: BuiltinFunction::Compare(lower_than), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer, Tag::Integer], variadic: &[Tag::Integer], result: Tag::Boolean },
            Signature { fixed: &[Tag::Float, Tag::Float], variadic: &[Tag::Float], result: Tag::Boolean },
            Signature { fixed: &[Tag::String, Tag::String], variadic: &[Tag::String], result: Tag::Boolean },
        ]
    },
    Builtin { name: ">", function: BuiltinFunction::Compare(greater_than), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer, Tag::Integer], variadic: &[Tag::Integer], result: Tag::Boolean },
            Signature { fixed: &[Tag::Float, Tag::Float], variadic: &[Tag::Float], result: Tag::Boolean },
            Signature { fixed: &[Tag::String, Tag::String], variadic: &[Tag::String], result: Tag::Boolean },
        ]
    },
    Builtin { name: "<=", function: BuiltinFunction::Compare(lower_than_or_equal), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer, Tag::Integer], variadic: &[Tag::Integer], result: Tag::Boolean },
            Signature { fixed: &[Tag::Float, Tag::Float], variadic: &[Tag::Float], result: Tag::Boolean },
            Signature { fixed: &[Tag::String, Tag::String], variadic: &[Tag::String], result: Tag::Boolean },
        ]
    },
    Builtin { name: ">=", function: BuiltinFunction::Compare(greater_than_or_equal), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer, Tag::Integer], variadic: &[Tag::Integer], result: Tag::Boolean },
            Signature { fixed: &[Tag::Float, Tag::Float], variadic: &[Tag::Float], result: Tag::Boolean },
            Signature { fixed: &[Tag::String, Tag::String], variadic: &[Tag::String], result: Tag::Boolean },
        ]
    },
    Builtin { name: "!=", function: BuiltinFunction::Compare(not_equal), have_instruction: true, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::Integer, Tag::Integer], variadic: &[Tag::Integer], result: Tag::Boolean },
            Signature { fixed: &[Tag::Float, Tag::Float], variadic: &[Tag::Float], result: Tag::Boolean },
            Signature { fixed: &[Tag::String, Tag::String], variadic: &[Tag::String], result: Tag::Boolean },
            Signature { fixed: &[Tag::Boolean, Tag::Boolean], variadic: &[Tag::Boolean], result: Tag::Boolean },
        ]
    },
    Builtin { name: "length", function: BuiltinFunction::Collection(length), have_instruction: false, type_check: TypeCheck::Normal,
        types: &[
            Signature { fixed: &[Tag::String], variadic: &[], result: Tag::Integer },
            Signature { fixed: &[Tag::Array], variadic: &[], result: Tag::Integer },
        ]
    },
    Builtin { name: "push", function: BuiltinFunction::Collection(push), have_instruction: false, type_check: TypeCheck::Custom(check_push),
        types: &[
            Signature { fixed: &[Tag::Array, Tag::Integer], variadic: &[Tag::Integer], result: Tag::Array },
            Signature { fixed: &[Tag::Array, Tag::Float], variadic: &[Tag::Float], result: Tag::Array },
            Signature { fixed: &[Tag::Array, Tag::String], variadic: &[Tag::String], result: Tag::Array },
            Signature { fixed: &[Tag::Array, Tag::Boolean], variadic: &[Tag::Boolean], result: Tag::Array },
            Signature { fixed: &[Tag::Array, Tag::Nil], variadic: &[Tag::Nil], result: Tag::Array },
            Signature { fixed: &[Tag::Array, Tag::Array], variadic: &[Tag::Array], result: Tag::Array },
        ]
    },
    Builtin { name: "pop", function: BuiltinFunction::Collection(pop), have_instruction: false, type_check: TypeCheck::Custom(check_pop),
        types: &[
            Signature { fixed: &[Tag::Array], variadic: &[], result: Tag::Array },
        ]
    },
];

pub fn get_builtin(index: u16) -> Builtin { BUILTIN_TABLE[index as usize] }

pub fn get_signatures(index: u16) -> &'static [Signature] { BUILTIN_TABLE[index as usize].types }
