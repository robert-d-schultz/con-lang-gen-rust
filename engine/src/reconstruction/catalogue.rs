//! What a reconstruction goes by, from `data/scholarship.toml`.

use serde::Deserialize;

/// `[reconstruction]` in `data/scholarship.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReconstructionData {
    pub usual: u32,
    pub unusual: u32,
    pub per_feature: u32,
    pub loss: u32,
    pub insertion: u32,
    pub gap: u32,
}
