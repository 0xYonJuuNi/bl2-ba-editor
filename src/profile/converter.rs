use anyhow::{Context, Result, bail, ensure};

use super::{
    customizations::{CUSTOMIZATIONS_ENTRY_ID, ProfileCustomizations},
    data::{MAX_BADASS_TOKENS, ProfileData},
    entry::{EntryValue, ProfileEntry},
    golden_keys, stats,
};

const BADASS_RANK_ID: i32 = 136;
const BADASS_TOKENS_ID: i32 = 138;
const STATS_ID: i32 = 143;
const GOLDEN_KEYS_ID: i32 = 162;

#[derive(Debug, Default)]
pub struct ProfileDataConverter;

impl ProfileDataConverter {
    pub fn new() -> Self {
        Self
    }

    pub fn decode_entries(&self, entries: &[ProfileEntry]) -> Result<ProfileData> {
        let golden_keys = match &get_entry(entries, GOLDEN_KEYS_ID)?.value {
            EntryValue::Binary(data) => {
                golden_keys::decode(data).context("Failed to decode Golden Keys")?
            }
            _ => bail!("Golden Keys entry has incorrect data type"),
        };

        let stats = match &get_entry(entries, STATS_ID)?.value {
            EntryValue::String(data) => {
                stats::decode(data).context("Failed to decode profile stats")?
            }
            _ => bail!("Stats entry has incorrect data type"),
        };

        let badass_rank = match &get_entry(entries, BADASS_RANK_ID)?.value {
            EntryValue::Int32(value) => *value,
            _ => bail!("Badass Rank entry has incorrect data type"),
        };

        let badass_tokens = match &get_entry(entries, BADASS_TOKENS_ID)?.value {
            EntryValue::Int32(value) => *value,
            _ => bail!("Badass Tokens entry has incorrect data type"),
        };
        ensure!(
            badass_tokens <= MAX_BADASS_TOKENS,
            "Badass Tokens entry exceeds the maximum of {MAX_BADASS_TOKENS}"
        );

        let customizations =
            ProfileCustomizations::new(match &get_entry(entries, CUSTOMIZATIONS_ENTRY_ID)?.value {
                EntryValue::Binary(data) => data.clone(),
                _ => bail!("Customizations entry has incorrect data type"),
            });

        Ok(ProfileData::new(
            golden_keys,
            stats,
            badass_rank,
            badass_tokens,
            customizations,
        ))
    }

    pub fn encode_entries(
        &self,
        data: &ProfileData,
        entries: &[ProfileEntry],
    ) -> Result<Vec<ProfileEntry>> {
        ensure!(
            data.badass_tokens() <= MAX_BADASS_TOKENS,
            "Badass token balance exceeds the maximum of {MAX_BADASS_TOKENS}"
        );
        let mut result = entries.to_vec();

        set_entry(
            &mut result,
            GOLDEN_KEYS_ID,
            EntryValue::Binary(golden_keys::encode(data.golden_keys())?),
        );

        set_entry(
            &mut result,
            STATS_ID,
            EntryValue::String(stats::encode(data.stats())?),
        );

        set_entry(
            &mut result,
            BADASS_RANK_ID,
            EntryValue::Int32(data.badass_rank()),
        );

        set_entry(
            &mut result,
            BADASS_TOKENS_ID,
            EntryValue::Int32(data.badass_tokens()),
        );

        set_entry(
            &mut result,
            CUSTOMIZATIONS_ENTRY_ID,
            EntryValue::Binary(data.customizations().values().to_vec()),
        );

        Ok(result)
    }

    pub fn encode_new_entries(&self, data: &ProfileData) -> Result<Vec<ProfileEntry>> {
        self.encode_entries(data, &[])
    }
}

fn get_entry(entries: &[ProfileEntry], id: i32) -> Result<&ProfileEntry> {
    entries
        .iter()
        .find(|entry| entry.id == id)
        .with_context(|| format!("Required profile entry {id} not found"))
}

fn set_entry(entries: &mut Vec<ProfileEntry>, id: i32, value: EntryValue) {
    if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
        entry.set_value(value);
    } else {
        entries.push(ProfileEntry::new(id, value));
    }
}
