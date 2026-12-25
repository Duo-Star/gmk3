// build.rs
//! 编译期扫描 `examples/*.gmk3`，生成内嵌示例清单。
//!
//! 以后在 `examples/` 里新增/删除 `.gmk3` 文件即可，重新编译后自动进入
//! 「文件 → 加载示例」。内容通过 `include_str!` 编进二进制，运行时零开销。

use std::env;
use std::fs;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=examples");
    println!("cargo:rerun-if-changed=build.rs");

    let dir = Path::new("examples");
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("读取 examples 目录失败: {e}"))
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("gmk3"))
        })
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();

    let mut out = String::from(
        "// 由 build.rs 自动生成：examples/*.gmk3 的编译期内嵌清单。\n\
         pub static EXAMPLES: &[(&str, &str)] = &[\n",
    );
    for name in &names {
        out.push_str(&format!(
            "    ({name:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/examples/\", {name:?}))),\n"
        ));
    }
    out.push_str("];\n");

    let out_path = Path::new(&env::var("OUT_DIR").expect("缺少 OUT_DIR")).join("examples.rs");
    fs::write(out_path, out).expect("写入 examples.rs 失败");

    embed_windows_icon();
}

/// Windows 可执行文件图标（资源管理器 / 任务栏 / 快捷方式）。
///
/// 直接链接由 `assets/branding/build-platform-icons.mjs` 生成的 `.res`，
/// 不依赖本机是否安装 rc.exe / windres。
fn embed_windows_icon() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    println!("cargo:rerun-if-changed=assets/icons/gmk3.res");
    let res = Path::new("assets/icons/gmk3.res");
    if !res.exists() {
        return;
    }
    let res = env::current_dir()
        .expect("读取当前目录失败")
        .join(res);
    println!("cargo:rustc-link-arg-bin=gmk3-gui={}", res.display());
}
