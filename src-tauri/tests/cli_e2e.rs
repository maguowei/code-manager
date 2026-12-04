//! 集成测试：`code-manager-cli` 的进程级行为。
//!
//! 在隔离的临时 `HOME` / 应用数据目录下运行真实二进制，断言 stdout、JSON
//! 结构与退出码，不触碰内部实现。

mod common;

use common::IntegrationEnv;
use serde_json::{json, Value};
use serial_test::serial;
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

fn demo_profiles() -> Value {
    json!([
        {
            "id": "p-demo",
            "name": "Demo",
            "description": "",
            "providerId": "builtin:deepseek",
            "settings": {},
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        },
        {
            "id": "p-backup",
            "name": "Backup",
            "description": "",
            "settings": {},
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        }
    ])
}

#[test]
#[serial]
fn list_json_reports_profiles_and_active_binding() {
    let env = IntegrationEnv::new("cli-list-json");
    seed_registry(&env, demo_profiles(), Some("p-demo"));

    let output = run_cli(&env, &["list", "--json"], "en_US.UTF-8");
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    let value: Value = serde_json::from_str(&stdout(&output)).expect("list --json 应输出合法 JSON");
    assert_eq!(value["activeProfileId"], "p-demo");
    assert_eq!(value["lastAppliedAt"], "2026-01-01T00:00:00Z");
    assert_eq!(value["settingsMismatch"], false);

    let profiles = value["profiles"].as_array().expect("profiles 应为数组");
    assert_eq!(profiles.len(), 2);
    let demo = profiles
        .iter()
        .find(|profile| profile["id"] == "p-demo")
        .expect("应包含 p-demo");
    assert_eq!(demo["active"], true);
    assert_eq!(demo["providerId"], "builtin:deepseek");
    assert_eq!(demo["providerName"], "DeepSeek");

    let backup = profiles
        .iter()
        .find(|profile| profile["id"] == "p-backup")
        .expect("应包含 p-backup");
    assert_eq!(backup["active"], false);
    assert!(
        backup.get("providerId").is_none(),
        "无供应商时不应输出 providerId"
    );
}

#[test]
#[serial]
fn list_text_follows_language_environment() {
    let env = IntegrationEnv::new("cli-list-lang");
    seed_registry(&env, demo_profiles(), Some("p-demo"));

    let zh = run_cli(&env, &["list"], "zh_CN.UTF-8");
    assert!(zh.status.success());
    assert!(
        stdout(&zh).contains("配置列表："),
        "stdout: {}",
        stdout(&zh)
    );
    assert!(stdout(&zh).contains("供应商: DeepSeek"));

    let en = run_cli(&env, &["list"], "en_US.UTF-8");
    assert!(en.status.success());
    assert!(stdout(&en).contains("Profiles:"), "stdout: {}", stdout(&en));
    assert!(stdout(&en).contains("provider: DeepSeek"));
}

#[test]
#[serial]
fn current_fails_when_nothing_is_bound() {
    let env = IntegrationEnv::new("cli-current-unbound");
    seed_registry(&env, demo_profiles(), None);

    let output = run_cli(&env, &["current"], "en_US.UTF-8");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("No profile is currently bound"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
#[serial]
fn current_prints_the_bound_profile() {
    let env = IntegrationEnv::new("cli-current-bound");
    seed_registry(&env, demo_profiles(), Some("p-demo"));

    let output = run_cli(&env, &["current", "--json"], "zh_CN.UTF-8");
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    let value: Value =
        serde_json::from_str(&stdout(&output)).expect("current --json 应输出合法 JSON");
    assert_eq!(value["id"], "p-demo");
    assert_eq!(value["name"], "Demo");
    assert_eq!(value["providerName"], "DeepSeek");
}

#[test]
#[serial]
fn list_and_current_handle_empty_registry() {
    let env = IntegrationEnv::new("cli-empty-registry");
    seed_registry(&env, json!([]), None);

    let json_output = run_cli(&env, &["list", "--json"], "en_US.UTF-8");
    assert!(
        json_output.status.success(),
        "stderr: {}",
        stderr(&json_output)
    );
    let value: Value = serde_json::from_str(&stdout(&json_output)).expect("应输出合法 JSON");
    assert!(
        value.get("activeProfileId").is_none(),
        "无绑定时不应输出 activeProfileId: {value}"
    );
    assert_eq!(value["settingsMismatch"], false);
    assert_eq!(value["profiles"], json!([]));

    let text = run_cli(&env, &["list"], "zh_CN.UTF-8");
    assert!(text.status.success(), "stderr: {}", stderr(&text));
    assert!(
        stdout(&text).contains("暂无配置"),
        "stdout: {}",
        stdout(&text)
    );

    let current = run_cli(&env, &["current"], "en_US.UTF-8");
    assert_eq!(current.status.code(), Some(1));
    assert!(
        stderr(&current).contains("No profile is currently bound"),
        "stderr: {}",
        stderr(&current)
    );
}

#[test]
#[serial]
fn list_json_reports_settings_mismatch() {
    let env = IntegrationEnv::new("cli-list-mismatch");
    seed_registry(&env, demo_profiles(), Some("p-demo"));
    env.write_claude_file("settings.json", r#"{"model":"claude-sonnet-4-6"}"#);

    let output = run_cli(&env, &["list", "--json"], "en_US.UTF-8");
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    let value: Value = serde_json::from_str(&stdout(&output)).expect("list --json 应输出合法 JSON");
    assert_eq!(value["settingsMismatch"], true);
}
