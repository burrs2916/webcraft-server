//! build.rs —— 在编译期注入版本溯源信息（git commit / 构建时间）
//!
//! 生成的常量通过 `env!` 在运行时读取，使 `/healthz` 能返回精确的
//! commit 与构建时间，支撑运维端「检查远程服务器当前运行的是哪个构建版本」。

use std::process::Command;

fn main() {
    // git commit 短哈希（CI 也可用 GITHUB_SHA 覆盖）
    let commit = std::env::var("GITHUB_SHA")
        .ok()
        .and_then(|s| {
            if s.is_empty() {
                None
            } else {
                Some(s.chars().take(7).collect())
            }
        })
        .or_else(|| {
            Command::new("git")
                .args(["rev-parse", "--short", "HEAD"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string());

    // 构建时间（UTC, RFC3339）
    let build_time = chrono::Utc::now().to_rfc3339();

    println!("cargo:rustc-env=BUILD_COMMIT={}", commit);
    println!("cargo:rustc-env=BUILD_TIME={}", build_time);

    // 告诉 cargo 在 git  HEAD 变化时重新运行（避免 commit 信息过期）
    println!("cargo:rerun-if-changed=../.git/HEAD");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
}
