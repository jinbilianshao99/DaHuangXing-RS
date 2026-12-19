//! CLI 错误类型与退出码约定。
//!
//! 退出码：0 通过；2 参数/配置/内容/存档错误；1 运行或验证失败。

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CliError {
    /// 参数、fixture 或内容目录定位等配置错误。
    #[error("{0}")]
    Config(String),
    /// 内容目录加载或校验失败。
    #[error("{0}")]
    Content(String),
    /// 存档不存在、损坏或槽位非法。
    #[error("{0}")]
    Save(String),
    /// 模拟/回放运行期失败（IO、未完成等）。
    #[error("{0}")]
    Runtime(String),
    /// 校验失败（hash/期望值不匹配、存读档往返不一致）。
    #[error("{0}")]
    Verification(String),
}

impl CliError {
    pub const fn exit_code(&self) -> u8 {
        match self {
            CliError::Config(_) | CliError::Content(_) | CliError::Save(_) => 2,
            CliError::Runtime(_) | CliError::Verification(_) => 1,
        }
    }
}
