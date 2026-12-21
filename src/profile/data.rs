use super::customizations::ProfileCustomizations;
use super::stats::ProfileStats;

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileData {
    golden_keys: i32,
    stats: ProfileStats,
    badass_rank: u32,
    badass_tokens: u32,
    customizations: ProfileCustomizations,
}

impl ProfileData {
    pub fn new(
        golden_keys: i32,
        stats: ProfileStats,
        badass_rank: u32,
        badass_tokens: u32,
        customizations: ProfileCustomizations,
    ) -> Self {
        Self {
            golden_keys,
            stats,
            badass_rank,
            badass_tokens,
            customizations,
        }
    }

    pub fn golden_keys(&self) -> i32 {
        self.golden_keys
    }

    pub fn stats(&self) -> &ProfileStats {
        &self.stats
    }

    pub fn badass_rank(&self) -> u32 {
        self.badass_rank
    }

    pub fn badass_tokens(&self) -> u32 {
        self.badass_tokens
    }

    pub fn customizations(&self) -> &ProfileCustomizations {
        &self.customizations
    }

    pub fn is_all_customizations_unlocked(&self) -> bool {
        self.customizations.is_all_unlocked()
    }

    pub fn with_unlocked_customizations(mut self) -> Self {
        self.customizations = self.customizations.unlock_all();
        self
    }

    pub fn with_locked_customizations(mut self) -> Self {
        self.customizations = self.customizations.lock_all();
        self
    }

    pub fn with_customizations(mut self, customizations: ProfileCustomizations) -> Self {
        self.customizations = customizations;
        self
    }
}
