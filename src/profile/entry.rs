use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileEntryDataType {
    Int32,
    String,
    Float,
    Binary,
    Int8,
}

impl ProfileEntryDataType {
    pub fn from_byte(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Int32),
            4 => Some(Self::String),
            5 => Some(Self::Float),
            6 => Some(Self::Binary),
            8 => Some(Self::Int8),
            _ => None,
        }
    }

    pub fn as_byte(self) -> u8 {
        match self {
            Self::Int32 => 1,
            Self::String => 4,
            Self::Float => 5,
            Self::Binary => 6,
            Self::Int8 => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EntryValue {
    Int32(u32),
    String(String),
    Float(f32),
    Binary(Vec<u8>),
    Int8(u8),
}

impl EntryValue {
    pub fn data_type(&self) -> ProfileEntryDataType {
        match self {
            Self::Int32(_) => ProfileEntryDataType::Int32,
            Self::String(_) => ProfileEntryDataType::String,
            Self::Float(_) => ProfileEntryDataType::Float,
            Self::Binary(_) => ProfileEntryDataType::Binary,
            Self::Int8(_) => ProfileEntryDataType::Int8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileEntry {
    pub entry_type: u8,
    pub id: i32,
    pub offset: u64,
    pub length: u64,
    pub value: EntryValue,
}

impl ProfileEntry {
    pub fn new(id: i32, value: EntryValue) -> Self {
        Self {
            entry_type: 2,
            id,
            offset: u64::MAX,
            length: u64::MAX,
            value,
        }
    }
}
