//! `dhx` 命令行入口：M1 内容校验、无头模拟、回放校验与存档查看。
//!
//! 退出码：0 通过；2 参数/配置/内容/存档错误；1 运行或验证失败。

mod commands;
mod error;
mod report;
mod support;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use crate::error::CliError;

#[derive(Debug, Parser)]
#[command(
    name = "dhx",
    version,
    about = "大荒行 CLI：内容校验、无头模拟、回放校验与存档查看"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// 加载并校验内容目录（skills/items/enemies/quests/maps）
    Validate(ValidateArgs),
    /// 用标准角色运行 M1 验收循环，并做存读档往返校验
    Simulate(SimulateArgs),
    /// 按 fixture 回放验收流程并校验期望结果
    Replay(ReplayArgs),
    /// 查看存档槽位的清单摘要
    #[command(name = "inspect-save")]
    InspectSave(InspectSaveArgs),
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// 内容目录（含 skills.toml/items.toml/enemies.toml/quests.toml/maps.toml）
    #[arg(long, value_name = "DIR")]
    pub data: PathBuf,
}

#[derive(Debug, Args)]
pub struct SimulateArgs {
    /// 世界种子
    #[arg(long, value_name = "U64")]
    pub seed: u64,
    /// 模拟报告输出路径（JSON）
    #[arg(long, value_name = "FILE")]
    pub out: PathBuf,
    /// 存档根目录；缺省用系统临时目录并在结束后清理，显式指定则保留
    #[arg(long, value_name = "DIR")]
    pub saves_root: Option<PathBuf>,
    /// 内容目录；缺省依次尝试 ./data 与仓库内 data/
    #[arg(long, value_name = "DIR")]
    pub data: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct ReplayArgs {
    /// 回放 fixture（JSON）
    #[arg(long, value_name = "FILE")]
    pub file: PathBuf,
    /// 逐项校验 expected_hash / expected_karma / expected_copper / expected_ticks
    #[arg(long)]
    pub verify_hash: bool,
    /// 内容目录；缺省依次尝试 ./data 与仓库内 data/
    #[arg(long, value_name = "DIR")]
    pub data: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct InspectSaveArgs {
    /// 存档根目录（含 slots/slot_<n>/）
    #[arg(long, value_name = "DIR")]
    pub root: PathBuf,
    /// 槽位号（1–3）
    #[arg(long, value_name = "N")]
    pub slot: u8,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("错误: {err}");
            ExitCode::from(err.exit_code())
        }
    }
}

fn run(command: &Command) -> Result<(), CliError> {
    match command {
        Command::Validate(args) => commands::validate(args),
        Command::Simulate(args) => commands::simulate(args),
        Command::Replay(args) => commands::replay(args),
        Command::InspectSave(args) => commands::inspect_save(args),
    }
}
