//! 集成测试：`code-manager-cli apply` 的进程级行为与并发一致性。

mod common;

use common::IntegrationEnv;
use serde_json::{json, Value};
use serial_test::serial;
use std::fs;
use std::process::{Command, Output};

fn run_cli(env: &IntegrationEnv, args: &[&str], lang: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_code-manager-cli"))
        .args(args)
        .env("CODE_MANAGER_HOME_OVERRIDE", &env.root)
        .env("CODE_MANAGER_APP_DATA_DIR_OVERRIDE", env.app_data_dir())
        .env("LANG", lang)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .output()
        .expect("运行 code-manager-cli 失败")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn seed_registry(env: &IntegrationEnv, profiles: Value, binding: Option<&str>) {
    let bindings = match binding {
        Some(id) => json!({
            "userProfileId": id,
            "userLastAppliedAt": "2026-01-01T00:00:00Z"
        }),
        None => json!({}),
    };
    let registry = json!({
        "$schema": "https://json.schemastore.org/code-manager-config-registry.json",
        "version": 2,
        "app": {},
        "profiles": profiles,
        "bindings": bindings
    });
    env.write_app_data_file(
        "config-registry.json",
        &serde_json::to_string_pretty(&registry).unwrap(),
    );
}

fn profile(id: &str, name: &str, model: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "description": "",
        "settings": {"model": model},
        "createdAt": "2026-01-01T00:00:00Z",
        "updatedAt": "2026-01-01T00:00:00Z"
    })
}

fn demo_profiles() -> Value {
    json!([
        profile("p-demo", "Demo", "claude-opus-4-7"),
        profile("p-backup", "Backup", "claude-sonnet-4-5")
    ])
}

fn read_settings(env: &IntegrationEnv) -> Option<Value> {
    let path = env.claude_dir().join("settings.json");
    let content = fs::read_to_string(path).ok()?;
    Some(serde_json::from_str(&content).expect("settings.json 应是合法 JSON"))
}

fn read_binding(env: &IntegrationEnv) -> Option<String> {
    let path = env.app_data_dir().join("config-registry.json");
    let content = fs::read_to_string(path).ok()?;
    let registry: Value = serde_json::from_str(&content).expect("registry 应是合法 JSON");
    registry["bindings"]["userProfileId"]
        .as_str()
        .map(str::to_string)
}

#[test]
#[serial]
fn apply_by_name_writes_settings_and_updates_binding() {
    let env = IntegrationEnv::new("cli-apply-name");
    seed_registry(&env, demo_profiles(), None);

    let output = run_cli(&env, &["apply", "Demo"], "en_US.UTF-8");
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("Applied profile Demo"),
        "stdout: {}",
        stdout(&output)
    );

    let settings = read_settings(&env).expect("apply 后应写入 settings.json");
    assert_eq!(settings["model"], "claude-opus-4-7");
    assert_eq!(read_binding(&env).as_deref(), Some("p-demo"));
}

#[test]
#[serial]
fn apply_accepts_id_and_matches_name_case_insensitively() {
    let env = IntegrationEnv::new("cli-apply-match");
    seed_registry(&env, demo_profiles(), None);

    let by_id = run_cli(&env, &["apply", "p-backup"], "en_US.UTF-8");
    assert!(by_id.status.success(), "stderr: {}", stderr(&by_id));
    assert_eq!(read_binding(&env).as_deref(), Some("p-backup"));

    let by_case = run_cli(&env, &["apply", "demo"], "en_US.UTF-8");
    assert!(by_case.status.success(), "stderr: {}", stderr(&by_case));
    assert_eq!(read_binding(&env).as_deref(), Some("p-demo"));
}

#[test]
#[serial]
fn apply_reports_ambiguous_names_with_candidates() {
    let env = IntegrationEnv::new("cli-apply-ambiguous");
    seed_registry(
        &env,
        json!([
            profile("p-a", "Same", "claude-opus-4-7"),
            profile("p-b", "same", "claude-sonnet-4-5")
        ]),
        None,
    );

    let output = run_cli(&env, &["apply", "SAME"], "en_US.UTF-8");
    assert_eq!(output.status.code(), Some(1));
    let message = stderr(&output);
    assert!(message.contains("ambiguous"), "stderr: {message}");
    assert!(
        message.contains("p-a") && message.contains("p-b"),
        "stderr: {message}"
    );
    assert!(
        read_settings(&env).is_none(),
        "歧义时不应写入 settings.json"
    );
}

#[test]
#[serial]
fn apply_fails_for_unknown_profile() {
    let env = IntegrationEnv::new("cli-apply-missing");
    seed_registry(&env, demo_profiles(), None);

    let output = run_cli(&env, &["apply", "ghost"], "en_US.UTF-8");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("Profile not found 'ghost'"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
#[serial]
fn apply_dry_run_does_not_change_files() {
    let env = IntegrationEnv::new("cli-apply-dry-run");
    seed_registry(&env, demo_profiles(), Some("p-backup"));

    let output = run_cli(
        &env,
        &["apply", "Demo", "--dry-run", "--json"],
        "en_US.UTF-8",
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    let value: Value = serde_json::from_str(&stdout(&output)).expect("应输出 JSON");
    assert_eq!(value["applied"], false);
    assert_eq!(value["profileId"], "p-demo");
    assert_eq!(value["settings"]["model"], "claude-opus-4-7");
    assert!(value["settingsPath"].as_str().is_some());

    assert!(
        read_settings(&env).is_none(),
        "dry-run 不应写入 settings.json"
    );
    assert_eq!(
        read_binding(&env).as_deref(),
        Some("p-backup"),
        "dry-run 不应改动绑定"
    );
}

#[test]
#[serial]
fn apply_dry_run_compares_target_profile_with_disk() {
    let env = IntegrationEnv::new("cli-apply-dry-run-target");
    seed_registry(&env, demo_profiles(), Some("p-backup"));
    // 磁盘内容与已绑定配置 p-backup 完全一致
    env.write_claude_file("settings.json", r#"{"model":"claude-sonnet-4-5"}"#);

    // 目标配置与磁盘不同：应提示应用会覆盖现有内容
    let different = run_cli(
        &env,
        &["apply", "Demo", "--dry-run", "--json"],
        "en_US.UTF-8",
    );
    assert!(different.status.success(), "stderr: {}", stderr(&different));
    let value: Value = serde_json::from_str(&stdout(&different)).expect("应输出 JSON");
    assert_eq!(value["profileId"], "p-demo");
    assert_eq!(
        value["settingsChanged"], true,
        "目标配置与磁盘不一致时应报告 settingsChanged"
    );

    // 目标配置与磁盘一致：不应提示覆盖
    let same = run_cli(
        &env,
        &["apply", "Backup", "--dry-run", "--json"],
        "en_US.UTF-8",
    );
    assert!(same.status.success(), "stderr: {}", stderr(&same));
    let value: Value = serde_json::from_str(&stdout(&same)).expect("应输出 JSON");
    assert_eq!(value["profileId"], "p-backup");
    assert_eq!(
        value["settingsChanged"], false,
        "目标配置与磁盘一致时不应报告 settingsChanged"
    );

    assert_eq!(
        fs::read_to_string(env.claude_dir().join("settings.json")).unwrap(),
        r#"{"model":"claude-sonnet-4-5"}"#,
        "dry-run 不应改写现有 settings.json"
    );
}

#[test]
#[serial]
fn apply_json_reports_whether_settings_changed() {
    let env = IntegrationEnv::new("cli-apply-changed");
    seed_registry(&env, demo_profiles(), None);

    let first = run_cli(&env, &["apply", "Demo", "--json"], "en_US.UTF-8");
    assert!(first.status.success(), "stderr: {}", stderr(&first));
    let value: Value = serde_json::from_str(&stdout(&first)).expect("应输出 JSON");
    assert_eq!(value["applied"], true);
    assert_eq!(
        value["settingsChanged"], true,
        "首次应用会创建 settings.json"
    );

    let second = run_cli(&env, &["apply", "Demo", "--json"], "en_US.UTF-8");
    assert!(second.status.success(), "stderr: {}", stderr(&second));
    let value: Value = serde_json::from_str(&stdout(&second)).expect("应输出 JSON");
    assert_eq!(
        value["settingsChanged"], false,
        "重复应用同一配置时内容未变"
    );
}

#[test]
#[serial]
fn concurrent_apply_keeps_settings_and_binding_consistent() {
    let env = IntegrationEnv::new("cli-apply-concurrent");
    seed_registry(&env, demo_profiles(), None);

    // 多轮并发：最终 settings.json 的模型必须与注册表绑定的是同一份配置
    for _ in 0..5 {
        let first = Command::new(env!("CARGO_BIN_EXE_code-manager-cli"))
            .args(["apply", "p-demo"])
            .env("CODE_MANAGER_HOME_OVERRIDE", &env.root)
            .env("CODE_MANAGER_APP_DATA_DIR_OVERRIDE", env.app_data_dir())
            .env("LANG", "en_US.UTF-8")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .spawn()
            .expect("启动第一个 apply 失败");
        let second = Command::new(env!("CARGO_BIN_EXE_code-manager-cli"))
            .args(["apply", "p-backup"])
            .env("CODE_MANAGER_HOME_OVERRIDE", &env.root)
            .env("CODE_MANAGER_APP_DATA_DIR_OVERRIDE", env.app_data_dir())
            .env("LANG", "en_US.UTF-8")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .spawn()
            .expect("启动第二个 apply 失败");

        let first_status = first.wait_with_output().expect("等待第一个 apply 失败");
        let second_status = second.wait_with_output().expect("等待第二个 apply 失败");
        assert!(first_status.status.success());
        assert!(second_status.status.success());

        let settings = read_settings(&env).expect("并发 apply 后应存在 settings.json");
        let binding = read_binding(&env).expect("并发 apply 后应存在绑定");
        let expected_model = match binding.as_str() {
            "p-demo" => "claude-opus-4-7",
            "p-backup" => "claude-sonnet-4-5",
            other => panic!("意外的绑定配置：{other}"),
        };
        assert_eq!(
            settings["model"], expected_model,
            "settings.json 与绑定配置不一致，说明跨进程写锁失效"
        );
    }
}
