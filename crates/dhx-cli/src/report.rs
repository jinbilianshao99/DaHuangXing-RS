//! 模拟报告与回放 fixture 的 JSON 结构。

use dhx_model::character::CharacterProfile;
use serde::{Deserialize, Serialize};

/// `dhx simulate --out` 写出的报告。
#[derive(Debug, Clone, Serialize)]
pub struct SimulateReport {
    pub seed: u64,
    pub content_digest: String,
    pub ticks: u64,
    pub picked: Vec<String>,
    pub equipped: Vec<String>,
    pub kills: Vec<String>,
    pub deaths: u32,
    pub karma: i32,
    pub copper: u32,
    pub completed: bool,
    pub boss_defeated: bool,
    pub quest_claimed: bool,
    /// 槽 1 当前保留的世代号（本次连存两次以覆盖世代轮换）。
    pub save_generations: Vec<u32>,
    pub reload_verified: bool,
    pub state_hash: String,
}

/// `dhx replay --file` 读取的回放 fixture。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayFixture {
    pub seed: u64,
    pub profile: CharacterProfile,
    pub expected_hash: String,
    pub expected_karma: i32,
    pub expected_copper: u32,
    pub expected_ticks: u64,
    #[serde(default)]
    pub note: String,
}
