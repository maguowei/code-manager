//! 集成测试：配置写锁的跨进程互斥语义。
//!
//! 桌面应用与 CLI 是不同进程，锁必须在进程内 `Mutex` 之外再对锁文件加独占锁；
//! 这里用第二个文件描述符模拟另一个进程持锁，验证 `lock_config` 会阻塞。
//! 真正的双进程写盘一致性由 `apply` 的并发用例覆盖。

mod common;

use common::IntegrationEnv;
use serial_test::serial;
use std::fs;
use std::sync::mpsc;
use std::time::Duration;

#[test]
#[serial]
fn lock_config_blocks_while_another_holder_owns_the_file_lock() {
    let env = IntegrationEnv::new("config-lock-block");
    let lock_path = env.app_data_dir().join("config.lock");
    fs::create_dir_all(env.app_data_dir()).expect("应可创建应用数据目录");

    let holder = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock_path)
        .expect("应可打开锁文件");
    holder.lock().expect("外部持有者应能拿到文件锁");

    let (sender, receiver) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _guard = code_manager_lib::test_api::utils::lock_config().expect("获取配置写锁失败");
        sender.send(()).expect("应能通知已获得锁");
    });

    assert!(
        receiver.recv_timeout(Duration::from_millis(300)).is_err(),
        "锁被其它持有者占用时，lock_config 必须阻塞"
    );

    drop(holder);
    assert!(
        receiver.recv_timeout(Duration::from_secs(5)).is_ok(),
        "外部锁释放后，lock_config 应能继续"
    );
    worker.join().expect("工作线程不应 panic");
}

#[test]
#[serial]
fn lock_config_creates_the_lock_file_in_app_data_dir() {
    let env = IntegrationEnv::new("config-lock-create");
    let lock_path = env.app_data_dir().join("config.lock");
    assert!(!lock_path.exists(), "初始不应存在锁文件");

    let _guard = code_manager_lib::test_api::utils::lock_config().expect("获取配置写锁失败");

    assert!(lock_path.is_file(), "lock_config 应创建锁文件");
}
