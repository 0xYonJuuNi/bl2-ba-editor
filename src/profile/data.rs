use super::customizations::ProfileCustomizations;
use super::stats::{ProfileStats, STAT_COUNT};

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

    pub fn with_golden_keys(mut self, value: i32) -> Self {
        self.golden_keys = value;
        self
    }

    pub fn with_badass_rank(mut self, value: u32) -> Self {
        self.badass_rank = value;
        self
    }

    pub fn with_badass_tokens(mut self, value: u32) -> Self {
        self.badass_tokens = value;
        self
    }

    pub fn with_stat(mut self, index: usize, value: f64) -> anyhow::Result<Self> {
        anyhow::ensure!(index < STAT_COUNT, "Invalid stat index: {index}");
        anyhow::ensure!(
            value.is_finite() && value >= 0.0,
            "Stat value must be finite and non-negative"
        );

        let mut values = *self.stats.values();
        values[index] = value;
        self.stats = ProfileStats::new(values);
        Ok(self)
    }

    pub fn with_all_stats(mut self, stats: ProfileStats) -> Self {
        self.stats = stats;
        self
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
