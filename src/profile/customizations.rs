pub const CUSTOMIZATIONS_ENTRY_ID: i32 = 300;
pub const DEFAULT_CUSTOMIZATION_LENGTH: usize = 1001;

pub const LOCKED: u8 = 0;
pub const UNLOCKED: u8 = 255;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileCustomizations {
    values: Vec<u8>,
}

impl ProfileCustomizations {
    pub fn new(values: Vec<u8>) -> Self {
        Self { values }
    }

    pub fn all_unlocked() -> Self {
        Self::new(vec![UNLOCKED; DEFAULT_CUSTOMIZATION_LENGTH])
    }

    pub fn all_locked() -> Self {
        Self::new(vec![LOCKED; DEFAULT_CUSTOMIZATION_LENGTH])
    }

    pub fn values(&self) -> &[u8] {
        &self.values
    }

    pub fn into_values(self) -> Vec<u8> {
        self.values
    }

    pub fn unlock_all(&self) -> Self {
        Self::new(vec![UNLOCKED; self.values.len()])
    }

    pub fn lock_all(&self) -> Self {
        Self::new(vec![LOCKED; self.values.len()])
    }

    pub fn is_all_unlocked(&self) -> bool {
        self.values.iter().all(|&value| value == UNLOCKED)
    }

    pub fn is_all_locked(&self) -> bool {
        self.values.iter().all(|&value| value == LOCKED)
    }
}
