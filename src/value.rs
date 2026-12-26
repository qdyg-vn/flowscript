use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

pub const BOOLEAN_SIZE: usize = size_of::<bool>();
pub const FLOAT_SIZE: usize = size_of::<f64>();
pub const INTEGER_SIZE: usize = size_of::<i64>();
pub const INDEX_SIZE: usize = size_of::<usize>();
pub const LENGTH_SIZE: usize = INDEX_SIZE;
pub const NIL_SIZE: usize = 0;
pub const TAG_SIZE: usize = 1;

pub type KindDisplay = String;

pub fn get_kind_display(structures: &[Structure], generic_types: &[GenericType], kind: Kind) -> KindDisplay {
    match kind {
        Kind::Nil => "nil".to_string(),
        Kind::Boolean => "boolean".to_string(),
        Kind::Float => "float".to_string(),
        Kind::Integer => "integer".to_string(),
        Kind::String => "string".to_string(),
        Kind::Struct(index) => structures[index as usize].name.clone(),
        Kind::Array(index) => {
            let mut display = String::from("array[");
            let elements = &generic_types[index as usize].elements;
            let element_displays: Vec<KindDisplay> = elements.iter().map(|&kind| get_kind_display(structures, generic_types, kind)).collect();
            display.push_str(&element_displays.join(","));
            display.push(']');
            display
        },
        _ => unreachable!()
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Tag {
    Nil,
    Boolean,
    Integer,
    Float,
    String,
    StringPointer,
    StringHeapPointer,
    Array,
    ArrayPointer,
    Struct,
    StructPointer,
    Forwarded,
}

impl Tag {
    pub const BOOLEAN_SIZE: usize = TAG_SIZE + BOOLEAN_SIZE;
    pub const NIL_SIZE: usize = TAG_SIZE;
    pub const FLOAT_SIZE: usize = TAG_SIZE + FLOAT_SIZE;
    pub const INTEGER_SIZE: usize = TAG_SIZE + INTEGER_SIZE;
    pub const STRING_POINTER_SIZE: usize = TAG_SIZE + INDEX_SIZE;
    pub const ARRAY_POINTER_SIZE: usize = TAG_SIZE + INDEX_SIZE;
    pub const STRUCT_POINTER_SIZE: usize = TAG_SIZE + INDEX_SIZE;
    pub const NIL: u8 = Self::Nil as u8;
    pub const BOOLEAN: u8 = Self::Boolean as u8;
    pub const INTEGER: u8 = Self::Integer as u8;
    pub const FLOAT: u8 = Self::Float as u8;
    pub const STRING: u8 = Self::String as u8;
    pub const STRING_POINTER: u8 = Self::StringPointer as u8;
    pub const STRING_HEAP_POINTER: u8 = Self::StringHeapPointer as u8;
    pub const ARRAY: u8 = Self::Array as u8;
    pub const ARRAY_POINTER: u8 = Self::ArrayPointer as u8;
    pub const STRUCT: u8 = Self::Struct as u8;
    pub const STRUCT_POINTER: u8 = Self::StructPointer as u8;
    pub fn to_kind(&self) -> Kind {
        match self {
            Tag::Nil => Kind::Nil,
            Tag::Boolean => Kind::Boolean,
            Tag::Integer => Kind::Integer,
            Tag::Float => Kind::Float,
            Tag::String => Kind::String,
            _ => unreachable!()
        }
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Boolean => write!(f, "boolean"),
            Self::Float => write!(f, "float"),
            Self::Integer => write!(f, "integer"),
            Self::String => write!(f, "string"),
            Self::Nil => write!(f, "nil"),
            Self::Array => write!(f, "array"),
            _ => unreachable!()
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum Kind {
    Boolean,
    Float,
    Integer,
    String,
    Array(u16),
    Struct(u16),
    Nil,
    Undefined,
    Error,
}

impl Kind {
    pub fn to_byte(&self) -> u8 {
        match self {
            Self::Boolean => Tag::BOOLEAN,
            Self::Float => Tag::FLOAT,
            Self::Integer => Tag::INTEGER,
            Self::String => Tag::STRING,
            Self::Array(_) => Tag::ARRAY,
            Self::Struct(_) => Tag::STRUCT,
            Self::Nil => Tag::NIL,
            _ => unreachable!(),
        }
    }

    pub fn size(&self) -> u16 {
        match self {
            Self::Boolean => Tag::BOOLEAN_SIZE as u16,
            Self::Float => Tag::FLOAT_SIZE as u16,
            Self::Integer => Tag::INTEGER_SIZE as u16,
            Self::String => Tag::STRING_POINTER_SIZE as u16,
            Self::Array(_) => Tag::ARRAY_POINTER_SIZE as u16,
            Self::Struct(_) => Tag::STRUCT_POINTER_SIZE as u16,
            _ => unreachable!(),
        }
    }

    pub fn to_tag(&self) -> Tag {
        match self {
            Self::Boolean => Tag::Boolean,
            Self::Float => Tag::Float,
            Self::Integer => Tag::Integer,
            Self::String => Tag::String,
            Self::Array(_) => Tag::Array,
            Self::Struct(_) => Tag::Struct,
            Self::Nil => Tag::Nil,
            _ => unreachable!(),
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Boolean => write!(f, "boolean"),
            Self::Float => write!(f, "float"),
            Self::Integer => write!(f, "integer"),
            Self::String => write!(f, "string"),
            Self::Nil => write!(f, "nil"),
            something_else => write!(f, "{:?}", something_else)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum LightValue {
    Boolean(bool),
    Nil,
    Float(f64),
    Integer(i64),
    StringPointer(usize),
    StringHeapPointer(usize),
    ArrayPointer(usize),
    StructPointer(usize),
}

impl LightValue {
    pub fn get_kind(&self) -> Kind {
        match self {
            Self::Nil => Kind::Nil,
            Self::Boolean(_) => Kind::Boolean,
            Self::Integer(_) => Kind::Integer,
            Self::Float(_) => Kind::Float,
            _ => unreachable!(),
        }
    }
}

impl Eq for LightValue {}

impl Hash for LightValue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Boolean(boolean) => boolean.hash(state),
            Self::Integer(integer) => integer.hash(state),
            Self::Float(float) => float.to_bits().hash(state),
            Self::StringPointer(string) => string.hash(state),
            Self::Nil => 0.hash(state),
            _ => unreachable!(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Boolean(bool),
    Nil,
    Float(f64),
    Integer(i64),
    String(String),
    Array(Vec<Value>),
    Struct(Vec<Value>),
}

impl Value {
    pub fn get_kind(&self) -> Kind {
        match self {
            Self::Boolean(_) => Kind::Boolean,
            Self::Float(_) => Kind::Float,
            Self::Integer(_) => Kind::Integer,
            Self::String(_) => Kind::String,
            _ => unreachable!(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Boolean(boolean) => write!(f, "{}", boolean),
            Self::Nil => write!(f, ""),
            Self::Float(float) => write!(f, "{}", float),
            Self::Integer(integer) => write!(f, "{}", integer),
            Self::String(string) => write!(f, "{}", string),
            Self::Array(elements) => {
                write!(f, "[")?;
                for (index, element) in elements.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", element)?;
                }
                write!(f, "]")
            },
            _ => unreachable!()
        }
    }
}

impl Eq for Value {}

impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::String(string) => string.hash(state),
            _ => unreachable!(),
        }
    }
}

#[derive(Debug, Hash, Eq, PartialEq)]
pub struct FunctionSignature {
    pub function_id: usize,
    pub parameters_kind: Vec<Kind>,
}

#[derive(Debug, Copy, Clone)]
pub struct Function {
    pub signature_index: usize,
    pub result: Kind,
}

#[derive(Debug, Clone)]
pub struct FunctionInformation {
    pub function_id: usize,
    pub parameter_displays: Vec<KindDisplay>,
    pub result_display: KindDisplay,
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct GenericType {
    pub elements: Vec<Kind>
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
    pub field_kind_indices: HashMap<String, u8>,
    pub field_kinds: Vec<Kind>,
    pub fields_offset: Vec<u16>,
}

#[derive(Debug, Default)]
pub struct GenericTypeInterner {
    pub indices: HashMap<GenericType, usize>,
    pub types: Vec<GenericType>,
}

#[derive(Debug, Clone, Copy)]
pub struct RelativeReference {
    pub index_in_stations: u16,
    pub variable_index: u32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Upvalue {
    Open(usize),
    Closed(LightValue)
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Closure {
    pub function: Rc<LightValue>,
    pub upvalue: Vec<Rc<RefCell<Upvalue>>>,
}
