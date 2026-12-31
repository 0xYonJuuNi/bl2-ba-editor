use super::customizations::ProfileCustomizations;
use super::stats::{MAX_CATEGORY_TOKENS, ProfileStats, STAT_COUNT, badass_bonus};

pub const MAX_BADASS_TOKENS: u32 = 999_999;
const BONUS_EPSILON: f64 = 1e-9;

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
        self.stats = self.stats.with_percentage(index, value)?;
        Ok(self)
    }

    /// Spend available badass tokens on one category.
    ///
    /// The category's percentage is recalculated from its new whole-token
    /// allocation using [`badass_bonus`].
    pub fn add_bonus_tokens(&mut self, index: usize, tokens: u32) -> anyhow::Result<()> {
        anyhow::ensure!(index < STAT_COUNT, "Invalid category index: {index}");
        if tokens == 0 {
            return Ok(());
        }

        let current = self.stats.token_count(index).expect("valid category index");
        let updated = current
            .checked_add(tokens)
            .ok_or_else(|| anyhow::anyhow!("Badass token allocation overflow"))?;
        anyhow::ensure!(
            updated <= MAX_CATEGORY_TOKENS,
            "Badass token allocation exceeds the profile encoding range"
        );
        anyhow::ensure!(
            self.badass_tokens >= tokens,
            "Not enough badass tokens: required {tokens}, available {}",
            self.badass_tokens
        );

        self.stats = self.stats.clone().with_token_count(index, updated)?;
        self.badass_tokens -= tokens;
        Ok(())
    }

    /// Remove whole tokens from one category and refund them to the available
    /// badass token balance.
    pub fn remove_bonus_tokens(&mut self, index: usize, tokens: u32) -> anyhow::Result<()> {
        anyhow::ensure!(index < STAT_COUNT, "Invalid category index: {index}");
        if tokens == 0 {
            return Ok(());
        }

        let current = self.stats.token_count(index).expect("valid category index");
        let updated = current.checked_sub(tokens).ok_or_else(|| {
            anyhow::anyhow!("Cannot remove {tokens} badass tokens from a category with {current}")
        })?;
        let available = self.badass_tokens.checked_add(tokens).ok_or_else(|| {
            anyhow::anyhow!("Badass token balance overflow while refunding {tokens} tokens")
        })?;
        anyhow::ensure!(
            available <= MAX_BADASS_TOKENS,
            "Badass token balance exceeds the maximum of {MAX_BADASS_TOKENS}"
        );

        self.stats = self.stats.clone().with_token_count(index, updated)?;
        self.badass_tokens = available;
        Ok(())
    }

    /// Add a percentage-point bonus to one category, spending the whole tokens
    /// required by [`badass_bonus`].
    ///
    /// Since allocations are whole tokens, the target is rounded upward to the
    /// first allocation that provides at least the requested bonus. The actual
    /// before/after values can therefore differ slightly from the requested
    /// percentage when a token boundary is crossed.
    pub fn add_bonus(&mut self, index: usize, percentage: f64) -> anyhow::Result<()> {
        anyhow::ensure!(index < STAT_COUNT, "Invalid category index: {index}");
        anyhow::ensure!(
            percentage.is_finite() && percentage >= 0.0,
            "Bonus percentage must be finite and non-negative"
        );
        if percentage == 0.0 {
            return Ok(());
        }

        let current = self.stats.token_count(index).expect("valid category index");
        let current_bonus = self.stats.values()[index];
        anyhow::ensure!(
            current_bonus.is_finite() && current_bonus >= 0.0,
            "Current category bonus must be finite and non-negative"
        );
        let target = current_bonus + percentage;
        let maximum_bonus = badass_bonus(MAX_CATEGORY_TOKENS);
        anyhow::ensure!(
            target.is_finite() && target <= maximum_bonus + BONUS_EPSILON,
            "Bonus percentage exceeds the profile maximum of {maximum_bonus}"
        );

        let updated = token_count_for_target(target, true)?;
        anyhow::ensure!(
            updated > current,
            "Bonus percentage is too small to change the whole-token allocation"
        );
        let cost = updated - current;
        anyhow::ensure!(
            self.badass_tokens >= cost,
            "Not enough badass tokens: required {cost}, available {}",
            self.badass_tokens
        );

        self.stats = self.stats.clone().with_token_count(index, updated)?;
        self.badass_tokens -= cost;
        Ok(())
    }

    /// Subtract a percentage-point bonus from one category and refund the whole
    /// tokens removed according to [`badass_bonus`].
    ///
    /// The target is rounded downward to the last allocation that does not
    /// exceed the requested remaining bonus.
    pub fn remove_bonus(&mut self, index: usize, percentage: f64) -> anyhow::Result<()> {
        anyhow::ensure!(index < STAT_COUNT, "Invalid category index: {index}");
        anyhow::ensure!(
            percentage.is_finite() && percentage >= 0.0,
            "Bonus percentage must be finite and non-negative"
        );
        if percentage == 0.0 {
            return Ok(());
        }

        let current = self.stats.token_count(index).expect("valid category index");
        let current_bonus = self.stats.values()[index];
        anyhow::ensure!(
            current_bonus.is_finite() && current_bonus >= 0.0,
            "Current category bonus must be finite and non-negative"
        );
        anyhow::ensure!(
            percentage <= current_bonus + BONUS_EPSILON,
            "Cannot remove {percentage}% from a category with a {current_bonus}% bonus"
        );
        let target = (current_bonus - percentage).max(0.0);
        let updated = token_count_for_target(target, false)?;
        anyhow::ensure!(
            updated < current,
            "Bonus percentage is too small to change the whole-token allocation"
        );
        let refund = current - updated;
        let available = self.badass_tokens.checked_add(refund).ok_or_else(|| {
            anyhow::anyhow!("Badass token balance overflow while refunding {refund} tokens")
        })?;
        anyhow::ensure!(
            available <= MAX_BADASS_TOKENS,
            "Badass token balance exceeds the maximum of {MAX_BADASS_TOKENS}"
        );

        self.stats = self.stats.clone().with_token_count(index, updated)?;
        self.badass_tokens = available;
        Ok(())
    }

    /// Alias for callers that prefer subtraction terminology.
    pub fn subtract_bonus(&mut self, index: usize, percentage: f64) -> anyhow::Result<()> {
        self.remove_bonus(index, percentage)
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

/// Find the whole-token allocation for a target bonus. Addition rounds upward
/// so the requested increase is fully covered; removal rounds downward so the
/// requested decrease is fully covered.
fn token_count_for_target(target: f64, round_up: bool) -> anyhow::Result<u32> {
    anyhow::ensure!(
        target.is_finite() && target >= 0.0,
        "Target bonus must be finite and non-negative"
    );
    let maximum_bonus = badass_bonus(MAX_CATEGORY_TOKENS);
    anyhow::ensure!(
        target <= maximum_bonus + BONUS_EPSILON,
        "Target bonus exceeds the profile maximum of {maximum_bonus}"
    );

    let mut low = 0;
    let mut high = MAX_CATEGORY_TOKENS;

    if round_up {
        // First allocation whose bonus is at least the target.
        while low < high {
            let middle = low + (high - low) / 2;
            if badass_bonus(middle) + BONUS_EPSILON >= target {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        anyhow::ensure!(
            badass_bonus(low) + BONUS_EPSILON >= target,
            "Target bonus cannot be represented"
        );
    } else {
        // Last allocation whose bonus is at most the target.
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            if badass_bonus(middle) <= target + BONUS_EPSILON {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
    }

    Ok(low)
}
