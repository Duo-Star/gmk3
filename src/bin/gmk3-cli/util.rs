//! CLI 通用工具：输入读取、输出写入与原生 JSON 小工具。

use std::fs;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Debug)]
pub struct CliError(pub String);

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CliError {}

pub fn read_input(path: &str) -> Result<String, CliError> {
    if path == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| CliError(format!("读取标准输入失败：{e}")))?;
        Ok(s)
    } else {
        fs::read_to_string(path).map_err(|e| CliError(format!("读取 {path} 失败：{e}")))
    }
}

pub fn write_output(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|e| CliError(format!("创建输出目录 {} 失败：{e}", parent.display())))?;
        }
    }
    fs::write(path, bytes).map_err(|e| CliError(format!("写入 {} 失败：{e}", path.display())))
}

/// 输出到 stdout；忽略 BrokenPipe（例如 `gmk3-cli solve ... | head`）。
pub fn stdout_text(text: &str) -> bool {
    let mut out = std::io::stdout().lock();
    let ok = out
        .write_all(text.as_bytes())
        .and_then(|_| out.flush())
        .is_ok();
    ok
}

pub fn stdout_line(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}
