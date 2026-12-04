//! `code-manager-cli` 的进程入口。
//!
//! 只委托给 `code_manager_lib::cli::run()`，方便 CLI 逻辑复用库内的配置能力。

fn main() {
    std::process::exit(code_manager_lib::cli::run());
}
