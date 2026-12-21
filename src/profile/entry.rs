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

    /// Exact serialized record bytes, including marker, header, payload and separator.
    /// `None` for entries created by the application.
    #[serde(default)]
    pub original_record: Option<Vec<u8>>,

    /// Set whenever the semantic value is deliberately changed.
    #[serde(default)]
    pub modified: bool,
}

impl ProfileEntry {
    pub fn new(id: i32, value: EntryValue) -> Self {
        Self {
            entry_type: 2,
            id,
            offset: u64::MAX,
            length: u64::MAX,
            value,
            original_record: None,
            modified: true,
        }
    }

    /// Replace the value and mark this entry for re-serialization.
    pub fn set_value(&mut self, value: EntryValue) {
        self.value = value;
        self.modified = true;
    }

    /// Mark an entry as modified after changing its value directly.
    pub fn mark_modified(&mut self) {
        self.modified = true;
    }
}
