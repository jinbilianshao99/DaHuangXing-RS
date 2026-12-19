//! `dhx` 命令行端到端测试：直接启动编译出的二进制，校验退出码与输出。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use dhx_content::ContentRegistry;
use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_dhx");
const CONTENT_FILES: [&str; 5] = [
    "skills.toml",
    "items.toml",
    "enemies.toml",
    "quests.toml",
    "maps.toml",
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn data_dir() -> PathBuf {
    workspace_root().join("data")
}

fn fixture_path() -> PathBuf {
    workspace_root().join("fixtures").join("m1.replay.json")
}

fn arg(path: &Path) -> &str {
    path.to_str().expect("path must be valid UTF-8")
}

fn dhx(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .current_dir(workspace_root())
        .output()
        .expect("spawn dhx binary")
}

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// 每个测试独占的临时目录，结束时清理。
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("dhx-cli-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn validate_valid_content_exits_zero() {
    let out = dhx(&["validate", "--data", arg(&data_dir())]);
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    let stdout = stdout_of(&out);
    let report = ContentRegistry::load_dir(&data_dir())
        .expect("content must load")
        .report();
    assert!(
        stdout.contains(&format!("skills:  {}", report.skills)),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("items:   {}", report.items)),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("enemies: {}", report.enemies)),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("quests:  {}", report.quests)),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("maps:    {}", report.maps)),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("digest:  {}", report.digest)),
        "{stdout}"
    );
    assert_eq!(report.digest.len(), 64);
    assert!(stderr_of(&out).is_empty(), "stderr should be empty");
}

#[test]
fn validate_invalid_content_exits_two() {
    let tmp = TempDir::new("invalid-content");
    for name in CONTENT_FILES {
        let bytes = fs::read(data_dir().join(name)).expect("read content file");
        fs::write(tmp.path().join(name), bytes).expect("copy content file");
    }
    let mut skills = fs::read_to_string(tmp.path().join("skills.toml")).expect("read skills");
    skills.push_str("\nthis is not valid toml [[[\n");
    fs::write(tmp.path().join("skills.toml"), skills).expect("corrupt skills");

    let out = dhx(&["validate", "--data", arg(tmp.path())]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_of(&out));
    let stderr = stderr_of(&out);
    assert!(stderr.contains("加载内容目录"), "stderr: {stderr}");
    assert!(
        stdout_of(&out).is_empty(),
        "stdout should stay clean on failure"
    );

    // 内容目录不存在（IO 错误）同样是退出码 2。
    let missing = tmp.path().join("does-not-exist");
    let out = dhx(&["validate", "--data", arg(&missing)]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_of(&out));
    assert!(stderr_of(&out).contains("加载内容目录"));
}

#[test]
fn simulate_writes_report_and_verifies_reload() {
    let tmp = TempDir::new("simulate");
    let out_path = tmp.path().join("report.json");
    let saves = tmp.path().join("saves");
    let out = dhx(&[
        "simulate",
        "--seed",
        "2026",
        "--out",
        arg(&out_path),
        "--saves-root",
        arg(&saves),
    ]);
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("reload_verified: true"), "{stdout}");
    assert!(stdout.contains("completed=true"), "{stdout}");

    let report: Value =
        serde_json::from_str(&fs::read_to_string(&out_path).expect("report exists"))
            .expect("report must be JSON");
    for key in [
        "seed",
        "content_digest",
        "ticks",
        "picked",
        "equipped",
        "kills",
        "deaths",
        "karma",
        "copper",
        "completed",
        "boss_defeated",
        "quest_claimed",
        "save_generations",
        "reload_verified",
        "state_hash",
    ] {
        assert!(
            report.get(key).is_some(),
            "report missing field {key}: {report}"
        );
    }
    assert_eq!(report["seed"], json!(2026));
    assert_eq!(report["completed"], json!(true));
    assert_eq!(report["boss_defeated"], json!(true));
    assert_eq!(report["quest_claimed"], json!(true));
    assert_eq!(report["reload_verified"], json!(true));
    assert_eq!(report["save_generations"], json!([1, 2]));
    assert!(report["karma"].as_i64().expect("karma is int") >= 30);
    assert!(report["copper"].as_u64().expect("copper is int") > 0);
    assert!(report["ticks"].as_u64().expect("ticks is int") > 0);
    assert!(report["deaths"].is_u64());
    assert_eq!(
        report["state_hash"].as_str().expect("hash is string").len(),
        64
    );
    assert_eq!(
        report["content_digest"]
            .as_str()
            .expect("digest is string")
            .len(),
        64
    );
    assert!(
        !report["picked"]
            .as_array()
            .expect("picked is array")
            .is_empty()
    );
    assert!(
        !report["equipped"]
            .as_array()
            .expect("equipped is array")
            .is_empty()
    );
    assert!(
        !report["kills"]
            .as_array()
            .expect("kills is array")
            .is_empty()
    );
    assert!(
        saves
            .join("slots")
            .join("slot_1")
            .join("manifest.json")
            .is_file()
    );
    assert!(
        saves
            .join("slots")
            .join("slot_2")
            .join("manifest.json")
            .is_file()
    );
    assert!(
        saves
            .join("slots")
            .join("slot_3")
            .join("manifest.json")
            .is_file()
    );
}

#[test]
fn simulate_default_saves_root_is_cleaned_up() {
    let tmp = TempDir::new("simulate-default");
    let out_path = tmp.path().join("report.json");
    let default_root = std::env::temp_dir().join("dhx-cli-sim-2027");
    let _ = fs::remove_dir_all(&default_root);
    let out = dhx(&["simulate", "--seed", "2027", "--out", arg(&out_path)]);
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    let report: Value =
        serde_json::from_str(&fs::read_to_string(&out_path).expect("report exists"))
            .expect("report must be JSON");
    assert_eq!(report["reload_verified"], json!(true));
    assert!(stdout_of(&out).contains("临时目录，结束后清理"));
    assert!(
        !default_root.exists(),
        "default temp saves root must be cleaned up"
    );
}

#[test]
fn replay_fixture_with_verify_hash_passes() {
    let out = dhx(&["replay", "--file", arg(&fixture_path()), "--verify-hash"]);
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("回放校验通过"), "{stdout}");
    assert!(stdout.contains("completed:  true"), "{stdout}");
    assert!(stderr_of(&out).is_empty());
}

#[test]
fn replay_tampered_expected_values_exit_one() {
    let tmp = TempDir::new("replay-tampered");
    let original: Value =
        serde_json::from_str(&fs::read_to_string(fixture_path()).expect("read fixture"))
            .expect("fixture must be JSON");

    // 只篡改 expected_hash。
    let mut hash_only = original.clone();
    hash_only["expected_hash"] =
        json!("0000000000000000000000000000000000000000000000000000000000000000");
    let hash_only_path = tmp.path().join("hash_only.json");
    fs::write(
        &hash_only_path,
        serde_json::to_vec_pretty(&hash_only).expect("serialize"),
    )
    .expect("write fixture");

    let out = dhx(&["replay", "--file", arg(&hash_only_path), "--verify-hash"]);
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_of(&out));
    let stderr = stderr_of(&out);
    assert!(stderr.contains("state_hash 不匹配"), "stderr: {stderr}");
    assert!(stderr.contains("期望 0000"), "stderr: {stderr}");
    assert!(stderr.contains("实际 "), "stderr: {stderr}");
    assert!(stdout_of(&out).contains("state_hash:"));

    // 不加 --verify-hash 时只打印实际值，不因期望值不符而失败。
    let out = dhx(&["replay", "--file", arg(&hash_only_path)]);
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    assert!(stdout_of(&out).contains("state_hash:"));

    // 同时篡改 karma/copper/ticks，应逐项报告不匹配。
    let mut all = original;
    all["expected_karma"] = json!(9999);
    all["expected_copper"] = json!(9999);
    all["expected_ticks"] = json!(9999);
    let all_path = tmp.path().join("all_tampered.json");
    fs::write(
        &all_path,
        serde_json::to_vec_pretty(&all).expect("serialize"),
    )
    .expect("write fixture");
    let out = dhx(&["replay", "--file", arg(&all_path), "--verify-hash"]);
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_of(&out));
    let stderr = stderr_of(&out);
    assert!(stderr.contains("karma 不匹配"), "stderr: {stderr}");
    assert!(stderr.contains("copper 不匹配"), "stderr: {stderr}");
    assert!(stderr.contains("ticks 不匹配"), "stderr: {stderr}");
    assert!(!stderr.contains("state_hash 不匹配"), "stderr: {stderr}");
}

#[test]
fn inspect_save_reads_simulate_slots_and_detects_corruption() {
    let tmp = TempDir::new("inspect");
    let out_path = tmp.path().join("report.json");
    let saves = tmp.path().join("saves");
    let out = dhx(&[
        "simulate",
        "--seed",
        "2026",
        "--out",
        arg(&out_path),
        "--saves-root",
        arg(&saves),
    ]);
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    let report: Value =
        serde_json::from_str(&fs::read_to_string(&out_path).expect("report exists"))
            .expect("report must be JSON");
    let hash = report["state_hash"]
        .as_str()
        .expect("hash is string")
        .to_string();
    let ticks = report["ticks"].as_u64().expect("ticks is int");

    let out = dhx(&["inspect-save", "--root", arg(&saves), "--slot", "1"]);
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("存档槽位 1"), "{stdout}");
    assert!(stdout.contains("林青"), "{stdout}");
    assert!(stdout.contains("map.shidengdu"), "{stdout}");
    assert!(
        stdout.contains(&format!("tick:             {ticks}")),
        "{stdout}"
    );
    assert!(stdout.contains("generation:       2"), "{stdout}");
    assert!(
        stdout.contains(&format!("hash:             {hash}")),
        "{stdout}"
    );
    assert!(stdout.contains("generations:      [1, 2]"), "{stdout}");
    assert!(stdout.contains("payload_verified: true"), "{stdout}");
    assert!(stdout.contains("1=gen2, 2=gen1, 3=gen1"), "{stdout}");
    assert!(stdout.contains("大荒历"), "{stdout}");

    // 槽 2 只有一代，且与槽 1 是同一份数据。
    let out = dhx(&["inspect-save", "--root", arg(&saves), "--slot", "2"]);
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("generation:       1"), "{stdout}");
    assert!(stdout.contains("generations:      [1]"), "{stdout}");
    assert!(
        stdout.contains(&format!("hash:             {hash}")),
        "{stdout}"
    );

    // 损坏最新世代的负载：inspect 仍返回摘要，但 payload_verified=false 且退出码 2。
    let payload = saves
        .join("slots")
        .join("slot_1")
        .join("generations")
        .join("2")
        .join("world.json");
    fs::write(&payload, b"corrupted payload").expect("corrupt payload");
    let out = dhx(&["inspect-save", "--root", arg(&saves), "--slot", "1"]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_of(&out));
    assert!(stdout_of(&out).contains("payload_verified: false"));
    assert!(
        stderr_of(&out).contains("负载校验失败"),
        "stderr: {}",
        stderr_of(&out)
    );
}

#[test]
fn inspect_save_missing_invalid_and_corrupt_slot_exit_two() {
    let tmp = TempDir::new("inspect-errors");

    // 空目录：槽位不存在。
    let out = dhx(&["inspect-save", "--root", arg(tmp.path()), "--slot", "1"]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_of(&out));
    assert!(
        stderr_of(&out).contains("检查存档槽位 1 失败"),
        "stderr: {}",
        stderr_of(&out)
    );
    assert!(stdout_of(&out).is_empty());

    // 非法槽位号（仅允许 1–3）。
    let out = dhx(&["inspect-save", "--root", arg(tmp.path()), "--slot", "4"]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_of(&out));
    assert!(
        stderr_of(&out).contains("槽位非法"),
        "stderr: {}",
        stderr_of(&out)
    );

    // 清单损坏。
    let slot_dir = tmp.path().join("slots").join("slot_1");
    fs::create_dir_all(&slot_dir).expect("create slot dir");
    fs::write(slot_dir.join("manifest.json"), b"not a manifest").expect("write corrupt manifest");
    let out = dhx(&["inspect-save", "--root", arg(tmp.path()), "--slot", "1"]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_of(&out));
    assert!(
        stderr_of(&out).contains("清单损坏"),
        "stderr: {}",
        stderr_of(&out)
    );
}

#[test]
fn unknown_subcommand_and_bad_args_exit_two() {
    let out = dhx(&["balance", "--scenario", "breakthrough"]);
    assert_eq!(out.status.code(), Some(2));
    let out = dhx(&["simulate", "--seed", "not-a-number", "--out", "x.json"]);
    assert_eq!(out.status.code(), Some(2));
}
