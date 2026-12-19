//! 四个 M1 命令的实现：validate / simulate / replay / inspect-save。

use std::fs;
use std::path::{Path, PathBuf};

use dhx_save::{SaveStore, SlotInfo};
use dhx_sim::Game;
use dhx_sim::bot::{Bot, BotReport};

use crate::error::CliError;
use crate::report::{ReplayFixture, SimulateReport};
use crate::support;
use crate::{InspectSaveArgs, ReplayArgs, SimulateArgs, ValidateArgs};

/// `dhx validate --data <dir>`：加载并校验内容，成功打印数量与 digest。
pub fn validate(args: &ValidateArgs) -> Result<(), CliError> {
    let registry = support::load_registry(&args.data)?;
    let report = registry.report();
    println!("内容校验通过: {}", args.data.display());
    println!("  skills:  {}", report.skills);
    println!("  items:   {}", report.items);
    println!("  enemies: {}", report.enemies);
    println!("  quests:  {}", report.quests);
    println!("  maps:    {}", report.maps);
    println!("  digest:  {}", report.digest);
    Ok(())
}

/// 缺省 saves-root 用临时目录时，离开作用域即清理；显式目录保留给 inspect-save。
struct CleanupGuard(PathBuf);

impl Drop for CleanupGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn prepare_saves_root(args: &SimulateArgs) -> Result<(PathBuf, Option<CleanupGuard>), CliError> {
    if let Some(dir) = &args.saves_root {
        return Ok((dir.clone(), None));
    }
    let dir = std::env::temp_dir().join(format!("dhx-cli-sim-{}", args.seed));
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| {
            CliError::Runtime(format!("清理旧临时存档目录 {} 失败: {e}", dir.display()))
        })?;
    }
    Ok((dir.clone(), Some(CleanupGuard(dir))))
}

fn write_report(path: &Path, report: &SimulateReport) -> Result<(), CliError> {
    let mut bytes = serde_json::to_vec_pretty(report)
        .map_err(|e| CliError::Runtime(format!("序列化模拟报告失败: {e}")))?;
    bytes.push(b'\n');
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| {
            CliError::Runtime(format!("创建输出目录 {} 失败: {e}", parent.display()))
        })?;
    }
    fs::write(path, &bytes)
        .map_err(|e| CliError::Runtime(format!("写入报告 {} 失败: {e}", path.display())))
}

/// `dhx simulate --seed <u64> --out <report.json> [--saves-root <dir>]`。
pub fn simulate(args: &SimulateArgs) -> Result<(), CliError> {
    let data_dir = support::resolve_data_dir(args.data.as_deref())?;
    let registry = support::load_registry(&data_dir)?;
    let profile = support::standard_profile();
    let mut game = Game::new(registry.clone(), args.seed, &profile)
        .map_err(|e| CliError::Config(format!("创建游戏失败: {e}")))?;
    let bot_report = Bot::new(&mut game).run_acceptance();

    // 与 replay 完全相同的取哈希时机：Bot 结束后、未再推进任何 tick。
    let state_hash = game.state_hash();
    let snapshot = game.snapshot();

    let (saves_root, _cleanup) = prepare_saves_root(args)?;
    let store = SaveStore::new(&saves_root);
    // 槽 1 连存两次以覆盖世代轮换（KEEP_GENERATIONS = 2），槽 2/3 各存一次。
    for slot in [1u8, 1, 2, 3] {
        store
            .save(slot, &snapshot)
            .map_err(|e| CliError::Runtime(format!("写入存档槽位 {slot} 失败: {e}")))?;
    }

    let slot1 = store
        .inspect(1)
        .map_err(|e| CliError::Runtime(format!("检查存档槽位 1 失败: {e}")))?;
    let loaded = store
        .load(1)
        .map_err(|e| CliError::Runtime(format!("读取存档槽位 1 失败: {e}")))?;
    let reloaded = Game::from_save(registry.clone(), &loaded.data)
        .map_err(|e| CliError::Runtime(format!("从存档重建游戏失败: {e}")))?;
    let reloaded_hash = reloaded.state_hash();
    let reload_verified = reloaded_hash == state_hash;

    let BotReport {
        ticks,
        picked,
        equipped,
        boss_defeated,
        quest_claimed,
        karma,
        copper,
        deaths,
        completed,
        kills,
        ..
    } = bot_report;

    let report = SimulateReport {
        seed: args.seed,
        content_digest: registry.digest.clone(),
        ticks,
        picked,
        equipped,
        kills,
        deaths,
        karma,
        copper,
        completed,
        boss_defeated,
        quest_claimed,
        save_generations: slot1.generations.clone(),
        reload_verified,
        state_hash: state_hash.clone(),
    };
    write_report(&args.out, &report)?;

    println!(
        "模拟完成: seed={} ticks={} karma={} copper={} completed={}",
        report.seed, report.ticks, report.karma, report.copper, report.completed
    );
    println!("  content_digest: {}", report.content_digest);
    println!(
        "  picked: {} 项, equipped: {} 项, kills: {} 个, deaths: {}",
        report.picked.len(),
        report.equipped.len(),
        report.kills.len(),
        report.deaths
    );
    println!(
        "  boss_defeated: {}, quest_claimed: {}",
        report.boss_defeated, report.quest_claimed
    );
    println!(
        "  saves_root: {} ({})",
        saves_root.display(),
        if args.saves_root.is_some() {
            "已保留"
        } else {
            "临时目录，结束后清理"
        }
    );
    println!(
        "  slot 1 generations: {:?}, slot 1 payload_verified: {}",
        report.save_generations, slot1.payload_verified
    );
    println!(
        "  reload_verified: {} (saved {}, reloaded {})",
        report.reload_verified, report.state_hash, reloaded_hash
    );
    println!("  report: {}", args.out.display());

    if !report.completed {
        return Err(CliError::Runtime(format!(
            "验收循环未完成（boss_defeated={} quest_claimed={} karma={}），报告已写入 {}",
            report.boss_defeated,
            report.quest_claimed,
            report.karma,
            args.out.display()
        )));
    }
    if !report.reload_verified {
        return Err(CliError::Verification(format!(
            "存读档往返校验失败：重建后的 state_hash 与保存前不一致（保存前 {}，重建后 {}）",
            report.state_hash, reloaded_hash
        )));
    }
    Ok(())
}

fn read_fixture(path: &Path) -> Result<ReplayFixture, CliError> {
    let text = fs::read_to_string(path)
        .map_err(|e| CliError::Config(format!("读取 fixture {} 失败: {e}", path.display())))?;
    serde_json::from_str(&text)
        .map_err(|e| CliError::Config(format!("解析 fixture {} 失败: {e}", path.display())))
}

/// `dhx replay --file <fixture.json> [--verify-hash]`。
pub fn replay(args: &ReplayArgs) -> Result<(), CliError> {
    let fixture = read_fixture(&args.file)?;
    fixture
        .profile
        .validate()
        .map_err(|e| CliError::Config(format!("fixture 中的人物档案非法: {e}")))?;
    let data_dir = support::resolve_data_dir(args.data.as_deref())?;
    let registry = support::load_registry(&data_dir)?;
    let mut game = Game::new(registry, fixture.seed, &fixture.profile)
        .map_err(|e| CliError::Config(format!("创建游戏失败: {e}")))?;
    let bot_report = Bot::new(&mut game).run_acceptance();
    // 与 simulate 相同：Bot 结束后直接取 state_hash，不额外推进 tick。
    let actual_hash = game.state_hash();
    let actual_karma = bot_report.karma;
    let actual_copper = bot_report.copper;
    let actual_ticks = bot_report.ticks;

    println!("回放完成: seed={}", fixture.seed);
    if !fixture.note.is_empty() {
        println!("  note:       {}", fixture.note);
    }
    println!("  state_hash: {actual_hash}");
    println!("  karma:      {actual_karma}");
    println!("  copper:     {actual_copper}");
    println!("  ticks:      {actual_ticks}");
    println!("  completed:  {}", bot_report.completed);

    if !args.verify_hash {
        return Ok(());
    }

    let mut mismatches: Vec<String> = Vec::new();
    if actual_hash != fixture.expected_hash {
        mismatches.push(format!(
            "state_hash 不匹配: 期望 {} 实际 {actual_hash}",
            fixture.expected_hash
        ));
    }
    if actual_karma != fixture.expected_karma {
        mismatches.push(format!(
            "karma 不匹配: 期望 {} 实际 {actual_karma}",
            fixture.expected_karma
        ));
    }
    if actual_copper != fixture.expected_copper {
        mismatches.push(format!(
            "copper 不匹配: 期望 {} 实际 {actual_copper}",
            fixture.expected_copper
        ));
    }
    if actual_ticks != fixture.expected_ticks {
        mismatches.push(format!(
            "ticks 不匹配: 期望 {} 实际 {actual_ticks}",
            fixture.expected_ticks
        ));
    }
    if mismatches.is_empty() {
        println!("回放校验通过: state_hash / karma / copper / ticks 全部一致");
        Ok(())
    } else {
        Err(CliError::Verification(format!(
            "回放校验失败:\n  {}",
            mismatches.join("\n  ")
        )))
    }
}

fn slot_overview(list: &[SlotInfo]) -> String {
    list.iter()
        .map(|info| {
            if !info.exists {
                format!("{}=empty", info.slot)
            } else if info.corrupt {
                format!("{}=corrupt", info.slot)
            } else {
                match &info.manifest {
                    Some(manifest) => format!("{}=gen{}", info.slot, manifest.generation),
                    None => format!("{}=unknown", info.slot),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `dhx inspect-save --root <dir> --slot <n>`：用 SaveStore::inspect 与 list 打印槽位摘要。
pub fn inspect_save(args: &InspectSaveArgs) -> Result<(), CliError> {
    let store = SaveStore::new(&args.root);
    let inspect = store
        .inspect(args.slot)
        .map_err(|e| CliError::Save(format!("检查存档槽位 {} 失败: {e}", args.slot)))?;
    let list = store.list();
    let manifest = &inspect.manifest;

    println!("存档槽位 {} (root: {})", inspect.slot, args.root.display());
    println!("  player:           {}", manifest.summary.player_name);
    println!("  map:              {}", manifest.summary.map_name);
    println!("  calendar:         {}", manifest.calendar.text_zh());
    println!("  tick:             {}", manifest.tick);
    println!("  generation:       {}", manifest.generation);
    println!("  hash:             {}", manifest.hash);
    println!("  generations:      {:?}", inspect.generations);
    println!("  payload_verified: {}", inspect.payload_verified);
    println!("  slots:            {}", slot_overview(&list));

    if !inspect.payload_verified {
        return Err(CliError::Save(format!(
            "存档槽位 {} 负载校验失败（world.json 缺失、长度或哈希与清单不一致）",
            args.slot
        )));
    }
    Ok(())
}
