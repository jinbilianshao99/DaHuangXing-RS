//! Simulation error type with stable machine-readable codes for the bridge.

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SimError {
    #[error("人物档案非法: {0}")]
    InvalidProfile(String),
    #[error("未知地图: {0}")]
    UnknownMap(String),
    #[error("存档数据非法: {0}")]
    InvalidSave(String),
    #[error("命令队列已满")]
    QueueFull,
    #[error("内容注册表缺失定义: {0}")]
    MissingDefinition(String),
}

impl SimError {
    pub const fn code(&self) -> &'static str {
        match self {
            SimError::InvalidProfile(_) => "invalid_profile",
            SimError::UnknownMap(_) => "unknown_map",
            SimError::InvalidSave(_) => "invalid_save",
            SimError::QueueFull => "queue_full",
            SimError::MissingDefinition(_) => "missing_definition",
        }
    }
}
