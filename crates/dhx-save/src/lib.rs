//! dhx-save: three-slot atomic save store with checksums, generation rotation and
//! fallback to the previous complete generation.
//!
//! Layout:
//! ```text
//! <root>/slots/slot_<1..3>/manifest.json
//! <root>/slots/slot_<1..3>/manifest.prev.json
//! <root>/slots/slot_<1..3>/generations/<gen>/world.json
//! ```
//!
//! The store never lets the simulation touch real paths: `dhx-sim` only produces
//! `SaveData` DTOs, and the Godot bridge passes a platform directory (`user://`).

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dhx_model::save::{Calendar, SAVE_SCHEMA_VERSION, SaveData};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SLOT_COUNT: u8 = 3;
pub const MANIFEST_MAGIC: &str = "DHXSAVE1";
pub const MAX_PAYLOAD_BYTES: u64 = 16 * 1024 * 1024;
pub const KEEP_GENERATIONS: usize = 2;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SaveError {
    #[error("存档槽位非法: {0}（仅允许 1–{SLOT_COUNT}）")]
    InvalidSlot(u8),
    #[error("没有找到存档: 槽位 {0}")]
    NotFound(u8),
    #[error("存档 IO 错误: {0}")]
    Io(String),
    #[error("存档清单损坏: {0}")]
    CorruptManifest(String),
    #[error("存档校验失败: {0}")]
    ChecksumMismatch(String),
    #[error("不支持的存档版本 {0}（当前 {SAVE_SCHEMA_VERSION}）")]
    UnsupportedSchema(u32),
    #[error("存档内容版本与当前内容不一致（content_digest 不匹配）")]
    ContentDigestMismatch,
    #[error("存档负载过大: {0} 字节（上限 {MAX_PAYLOAD_BYTES}）")]
    PayloadTooLarge(u64),
    #[error("存档序列化失败: {0}")]
    Serialize(String),
    #[error("所有存档世代均损坏，拒绝覆盖原档: {0}")]
    AllGenerationsCorrupt(String),
}

impl SaveError {
    pub const fn code(&self) -> &'static str {
        match self {
            SaveError::InvalidSlot(_) => "invalid_slot",
            SaveError::NotFound(_) => "not_found",
            SaveError::Io(_) => "io_error",
            SaveError::CorruptManifest(_) => "corrupt_manifest",
            SaveError::ChecksumMismatch(_) => "checksum_mismatch",
            SaveError::UnsupportedSchema(_) => "unsupported_schema",
            SaveError::ContentDigestMismatch => "content_digest_mismatch",
            SaveError::PayloadTooLarge(_) => "payload_too_large",
            SaveError::Serialize(_) => "serialize_error",
            SaveError::AllGenerationsCorrupt(_) => "all_generations_corrupt",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SlotSummary {
    pub player_name: String,
    pub realm_label: String,
    pub map_name: String,
    pub calendar_text: String,
    pub karma: i32,
    pub copper: u32,
    pub tick: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlotManifest {
    pub magic: String,
    pub slot: u8,
    pub save_schema: u32,
    pub game_version: String,
    pub content_digest: String,
    pub world_seed: u64,
    pub tick: u64,
    pub calendar: Calendar,
    pub generation: u32,
    pub payload_len: u64,
    /// blake3 hex digest of the payload bytes
    pub hash: String,
    pub updated_at_unix: u64,
    pub summary: SlotSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotInfo {
    pub slot: u8,
    pub exists: bool,
    pub corrupt: bool,
    pub manifest: Option<SlotManifest>,
}

#[derive(Debug, Clone)]
pub struct SaveOutcome {
    pub slot: u8,
    pub generation: u32,
    pub hash: String,
    pub payload_len: u64,
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct LoadOutcome {
    pub data: SaveData,
    pub manifest: SlotManifest,
    /// True when the newest generation was corrupt and the previous one was used.
    pub used_fallback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotInspect {
    pub slot: u8,
    pub manifest: SlotManifest,
    pub generations: Vec<u32>,
    pub payload_verified: bool,
}

pub struct SaveStore {
    root: PathBuf,
}

impl SaveStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn slot_dir(&self, slot: u8) -> PathBuf {
        self.root.join("slots").join(format!("slot_{slot}"))
    }

    fn check_slot(slot: u8) -> Result<(), SaveError> {
        if (1..=SLOT_COUNT).contains(&slot) {
            Ok(())
        } else {
            Err(SaveError::InvalidSlot(slot))
        }
    }

    /// Save `data` into `slot` as a new immutable generation, then atomically
    /// switch the manifest. On any failure the previous manifest and generations
    /// stay untouched.
    pub fn save(&self, slot: u8, data: &SaveData) -> Result<SaveOutcome, SaveError> {
        Self::check_slot(slot)?;
        let payload = serde_json::to_vec(data).map_err(|e| SaveError::Serialize(e.to_string()))?;
        let payload_len = payload.len() as u64;
        if payload_len > MAX_PAYLOAD_BYTES {
            return Err(SaveError::PayloadTooLarge(payload_len));
        }
        let hash = blake3::hash(&payload).to_hex().to_string();
        let dir = self.slot_dir(slot);
        let gens_dir = dir.join("generations");
        fs::create_dir_all(&gens_dir).map_err(|e| SaveError::Io(format!("创建目录失败: {e}")))?;

        // Next generation number = max(existing generations, manifest) + 1.
        let mut max_gen = 0u32;
        if let Ok(rd) = fs::read_dir(&gens_dir) {
            for entry in rd.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && let Ok(n) = name.parse::<u32>()
                {
                    max_gen = max_gen.max(n);
                }
            }
        }
        if let Ok(Some(m)) = self.read_manifest_file(&dir.join("manifest.json")) {
            max_gen = max_gen.max(m.generation);
        }
        let generation = max_gen + 1;
        let gen_dir = gens_dir.join(generation.to_string());
        fs::create_dir_all(&gen_dir)
            .map_err(|e| SaveError::Io(format!("创建世代目录失败: {e}")))?;
        write_atomic(&gen_dir.join("world.json"), &payload)?;

        let manifest = SlotManifest {
            magic: MANIFEST_MAGIC.to_string(),
            slot,
            save_schema: data.save_schema,
            game_version: data.game_version.clone(),
            content_digest: data.content_digest.clone(),
            world_seed: data.world_seed,
            tick: data.tick,
            calendar: data.calendar,
            generation,
            payload_len,
            hash: hash.clone(),
            updated_at_unix: now_unix(),
            summary: SlotSummary {
                player_name: data.player.name.clone(),
                realm_label: "凡人".to_string(),
                map_name: data.player.map.clone(),
                calendar_text: data.calendar.text_zh(),
                karma: data.player.karma,
                copper: data.player.copper,
                tick: data.tick,
            },
        };
        let manifest_bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| SaveError::Serialize(e.to_string()))?;

        // Keep the previous valid manifest for fallback, then atomically replace.
        let manifest_path = dir.join("manifest.json");
        let prev_path = dir.join("manifest.prev.json");
        if manifest_path.exists()
            && let Ok(prev_bytes) = fs::read(&manifest_path)
        {
            write_atomic(&prev_path, &prev_bytes)?;
        }
        write_atomic(&manifest_path, &manifest_bytes)?;

        // Prune old generations, keeping the newest KEEP_GENERATIONS.
        let mut gens: Vec<u32> = fs::read_dir(&gens_dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()))
                    .collect()
            })
            .unwrap_or_default();
        gens.sort_unstable();
        while gens.len() > KEEP_GENERATIONS {
            let old = gens.remove(0);
            let _ = fs::remove_dir_all(gens_dir.join(old.to_string()));
        }

        Ok(SaveOutcome {
            slot,
            generation,
            hash,
            payload_len,
            path: gen_dir.join("world.json"),
        })
    }

    /// Load `slot`, verifying schema, length and checksum. If the newest
    /// generation is corrupt, fall back to the previous manifest/payload.
    pub fn load(&self, slot: u8) -> Result<LoadOutcome, SaveError> {
        self.load_with_digest(slot, None)
    }

    /// Load and additionally require the payload's `content_digest` to equal
    /// `expected` (when provided). Older saves written by a different content
    /// version are rejected with `ContentDigestMismatch`.
    pub fn load_with_digest(
        &self,
        slot: u8,
        expected: Option<&str>,
    ) -> Result<LoadOutcome, SaveError> {
        let outcome = self.load_raw(slot)?;
        if let Some(digest) = expected
            && outcome.data.content_digest != digest
        {
            return Err(SaveError::ContentDigestMismatch);
        }
        Ok(outcome)
    }

    fn load_raw(&self, slot: u8) -> Result<LoadOutcome, SaveError> {
        Self::check_slot(slot)?;
        let dir = self.slot_dir(slot);
        let manifest_path = dir.join("manifest.json");
        let prev_path = dir.join("manifest.prev.json");
        if !manifest_path.exists() && !prev_path.exists() {
            return Err(SaveError::NotFound(slot));
        }
        let mut errors: Vec<String> = Vec::new();
        for (index, path) in [manifest_path.clone(), prev_path.clone()]
            .iter()
            .enumerate()
        {
            if !path.exists() {
                continue;
            }
            let attempt = self
                .read_manifest_file(path)
                .and_then(|m| m.ok_or_else(|| SaveError::CorruptManifest("空清单".into())))
                .and_then(|m| self.load_generation(&dir, m, slot));
            match attempt {
                Ok(outcome) => {
                    let mut o = outcome;
                    o.used_fallback = index > 0;
                    return Ok(o);
                }
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            }
        }
        Err(SaveError::AllGenerationsCorrupt(errors.join(" | ")))
    }

    fn load_generation(
        &self,
        dir: &Path,
        manifest: SlotManifest,
        slot: u8,
    ) -> Result<LoadOutcome, SaveError> {
        if manifest.magic != MANIFEST_MAGIC {
            return Err(SaveError::CorruptManifest(format!(
                "magic 非法: {}",
                manifest.magic
            )));
        }
        if manifest.slot != slot {
            return Err(SaveError::CorruptManifest(format!(
                "槽位不匹配: {}",
                manifest.slot
            )));
        }
        if manifest.save_schema != SAVE_SCHEMA_VERSION {
            return Err(SaveError::UnsupportedSchema(manifest.save_schema));
        }
        if manifest.payload_len > MAX_PAYLOAD_BYTES {
            return Err(SaveError::PayloadTooLarge(manifest.payload_len));
        }
        let payload_path = dir
            .join("generations")
            .join(manifest.generation.to_string())
            .join("world.json");
        let bytes = fs::read(&payload_path)
            .map_err(|e| SaveError::Io(format!("读取 {} 失败: {e}", payload_path.display())))?;
        if bytes.len() as u64 != manifest.payload_len {
            return Err(SaveError::ChecksumMismatch(format!(
                "负载长度 {} 与清单 {} 不一致",
                bytes.len(),
                manifest.payload_len
            )));
        }
        let actual = blake3::hash(&bytes).to_hex().to_string();
        if actual != manifest.hash {
            return Err(SaveError::ChecksumMismatch(format!(
                "哈希 {actual} 与清单 {} 不一致",
                manifest.hash
            )));
        }
        let data: SaveData = serde_json::from_slice(&bytes)
            .map_err(|e| SaveError::CorruptManifest(format!("负载解析失败: {e}")))?;
        if data.save_schema != manifest.save_schema {
            return Err(SaveError::CorruptManifest(
                "负载与清单的 save_schema 不一致".into(),
            ));
        }
        if data.world_seed != manifest.world_seed || data.tick != manifest.tick {
            return Err(SaveError::CorruptManifest(
                "负载与清单的种子/时钟不一致".into(),
            ));
        }
        if data.content_digest != manifest.content_digest {
            return Err(SaveError::CorruptManifest(
                "负载与清单的 content_digest 不一致".into(),
            ));
        }
        Ok(LoadOutcome {
            data,
            manifest,
            used_fallback: false,
        })
    }

    fn read_manifest_file(&self, path: &Path) -> Result<Option<SlotManifest>, SaveError> {
        if !path.exists() {
            return Ok(None);
        }
        let bytes = fs::read(path).map_err(|e| SaveError::Io(format!("读取清单失败: {e}")))?;
        let m: SlotManifest = serde_json::from_slice(&bytes)
            .map_err(|e| SaveError::CorruptManifest(format!("清单解析失败: {e}")))?;
        Ok(Some(m))
    }

    /// List the three fixed slots; corrupt manifests are reported, never hidden.
    pub fn list(&self) -> Vec<SlotInfo> {
        let mut out = Vec::new();
        for slot in 1..=SLOT_COUNT {
            let dir = self.slot_dir(slot);
            let path = dir.join("manifest.json");
            if !path.exists() {
                out.push(SlotInfo {
                    slot,
                    exists: false,
                    corrupt: false,
                    manifest: None,
                });
                continue;
            }
            match self.read_manifest_file(&path) {
                Ok(Some(m)) => out.push(SlotInfo {
                    slot,
                    exists: true,
                    corrupt: false,
                    manifest: Some(m),
                }),
                _ => out.push(SlotInfo {
                    slot,
                    exists: true,
                    corrupt: true,
                    manifest: None,
                }),
            }
        }
        out
    }

    /// Inspect a slot without modifying it (verifies payload checksum).
    pub fn inspect(&self, slot: u8) -> Result<SlotInspect, SaveError> {
        Self::check_slot(slot)?;
        let dir = self.slot_dir(slot);
        let manifest = self
            .read_manifest_file(&dir.join("manifest.json"))?
            .ok_or(SaveError::NotFound(slot))?;
        let gens_dir = dir.join("generations");
        let mut generations: Vec<u32> = fs::read_dir(&gens_dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()))
                    .collect()
            })
            .unwrap_or_default();
        generations.sort_unstable();
        let payload_verified = self.load_generation(&dir, manifest.clone(), slot).is_ok();
        Ok(SlotInspect {
            slot,
            manifest,
            generations,
            payload_verified,
        })
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Write bytes to `path` via a temporary sibling file, fsync, then rename.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let tmp = path.with_extension("tmp");
    {
        let mut f =
            File::create(&tmp).map_err(|e| SaveError::Io(format!("创建临时文件失败: {e}")))?;
        f.write_all(bytes)
            .map_err(|e| SaveError::Io(format!("写入临时文件失败: {e}")))?;
        f.sync_all()
            .map_err(|e| SaveError::Io(format!("fsync 失败: {e}")))?;
    }
    fs::rename(&tmp, path).map_err(|e| SaveError::Io(format!("原子替换失败: {e}")))?;
    #[cfg(unix)]
    {
        if let Some(parent) = path.parent() {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }
    }
    Ok(())
}
