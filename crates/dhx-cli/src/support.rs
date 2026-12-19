//! 共享支撑：标准验收角色、内容目录解析与内容加载。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};

use crate::error::CliError;

/// 标准验收角色：林青 / 修仙世家 / 18 / 木灵根 / 根骨 60 其余 50。
pub fn standard_profile() -> CharacterProfile {
    let mut attributes = Attributes::balanced();
    attributes.constitution = 60;
    CharacterProfile {
        name: "林青".to_string(),
        origin: Origin::CultivationClan,
        age: 18,
        spiritual_root: SpiritualRoot::Single {
            element: Element::Wood,
        },
        attributes,
    }
}

/// 解析内容目录：显式 `--data` 优先；否则依次尝试 `./data` 与仓库内 `data/`。
pub fn resolve_data_dir(explicit: Option<&Path>) -> Result<PathBuf, CliError> {
    if let Some(dir) = explicit {
        return Ok(dir.to_path_buf());
    }
    let cwd_data = PathBuf::from("data");
    if cwd_data.is_dir() {
        return Ok(cwd_data);
    }
    // 集成测试与在 crate 目录内直接运行时，工作目录不是仓库根。
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("data");
    if bundled.is_dir() {
        return Ok(bundled);
    }
    Err(CliError::Config(
        "找不到内容目录 data：请在仓库根运行，或用 --data <DIR> 指定".to_string(),
    ))
}

/// 加载并校验内容目录；任何解析/校验/IO 错误都归为内容错误（退出码 2）。
pub fn load_registry(dir: &Path) -> Result<Arc<ContentRegistry>, CliError> {
    ContentRegistry::load_dir(dir)
        .map(Arc::new)
        .map_err(|e| CliError::Content(format!("加载内容目录 {} 失败: {e}", dir.display())))
}
