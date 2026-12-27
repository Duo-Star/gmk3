//! gmk3-cli 命令行入口（桌面专用；不初始化 GUI/winit/eframe）。

#[cfg(any(target_os = "android", target_arch = "wasm32"))]
fn main() {}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod check;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod diag;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod generated_method_catalog;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod json;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod render;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod search;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod solve;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod util;

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(real_main(&args));
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn print_main_help() {
    println!(
        "gmk3-cli {} — GeoMKY 3 headless CLI\n\
\n\
USAGE:\n\
    gmk3-cli <command> [options]\n\
\n\
COMMANDS:\n\
    check <file...>               检查 .gmk3 语法/语义错误\n\
    solve <file>                  输出结构化几何解算数据（JSON）\n\
    render <file> -o <out.png>    无头渲染 PNG\n\
    search [query]                查询共享方法目录（与方法维基同源）\n\
\n\
GLOBAL:\n\
    -h, --help                    帮助\n\
    -V, --version                 版本\n\
\n\
Exit codes: 0=成功, 1=内容错误, 2=用法/IO, 3=渲染后端错误",
        env!("CARGO_PKG_VERSION")
    );
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn print_check_help() {
    println!(
        "USAGE: gmk3-cli check <file...> [--json] [--lang zh|en]\n\
文件可为 - 表示 stdin。成功安静退出；失败诊断输出到 stderr（--json 输出 gmk3.error.v1 到 stdout）。"
    );
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn print_solve_help() {
    println!(
        "USAGE: gmk3-cli solve <file> [--geometry <name>] [--pretty] [-o <file>] [--lang zh|en]\n\
输出 gmk3.solve.v1 JSON；失败时输出 gmk3.error.v1 JSON 到 stdout。"
    );
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn print_search_help() {
    println!(
        "USAGE: gmk3-cli search [query] [--kind <type_code>] [--limit <n>] [--full] [--json] [--lang zh|en]\n\
查询共享方法目录；--full 返回数学说明、示例 DSL、注意事项与 Rust 源码片段。"
    );
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn print_render_help() {
    println!(
        "USAGE: gmk3-cli render <file> [-o <output.png>] [--geometry <name>] [--view <index>]\n\
       [--size <WxH[@scale]>] [--theme <id>] [--line-style ink|normal] [--format png]\n\
       [--font <path>]... [--lang zh|en]\n\
默认输出与输入同基名的 .png；主题/尺寸覆写优先于视图 DSL 预设；线型默认 normal（应用级，不写入 DSL）。"
    );
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn parse_lang(s: &str) -> Result<gmk3::lang::Lang, String> {
    match s {
        "zh" | "zh-CN" | "zh_CN" => Ok(gmk3::lang::Lang::Zh),
        "en" | "en-US" | "en_US" => Ok(gmk3::lang::Lang::En),
        _ => Err(format!("无效 --lang：{s}（可选 zh|en）")),
    }
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn need_value(args: &[String], i: &mut usize, opt: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{opt} 缺少参数"))
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn real_main(args: &[String]) -> i32 {
    if args.is_empty() {
        print_main_help();
        return 2;
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print_main_help();
            0
        }
        "-V" | "--version" | "version" => {
            println!("gmk3-cli {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "check" => run_check(&args[1..]),
        "solve" => run_solve(&args[1..]),
        "render" => run_render(&args[1..]),
        "search" => run_search(&args[1..]),
        other => {
            eprintln!("gmk3-cli: 未知命令 \"{other}\"（运行 gmk3-cli --help 查看帮助）");
            2
        }
    }
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn run_check(args: &[String]) -> i32 {
    let mut files = Vec::new();
    let mut json = false;
    let mut lang = gmk3::lang::Lang::En;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_check_help();
                return 0;
            }
            "--json" => json = true,
            "--lang" => match need_value(args, &mut i, "--lang").and_then(|s| parse_lang(&s)) {
                Ok(l) => lang = l,
                Err(e) => {
                    eprintln!("gmk3-cli check: {e}");
                    return 2;
                }
            },
            s if s.starts_with('-') && s != "-" => {
                eprintln!("gmk3-cli check: 未知选项 {s}");
                return 2;
            }
            s => files.push(s.to_owned()),
        }
        i += 1;
    }
    check::run(check::CheckOptions { files, json, lang })
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn run_solve(args: &[String]) -> i32 {
    let mut input = None;
    let mut geometry = None;
    let mut pretty = false;
    let mut output = None;
    let mut lang = gmk3::lang::Lang::En;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_solve_help();
                return 0;
            }
            "--pretty" => pretty = true,
            "--json" => {}
            "--geometry" => match need_value(args, &mut i, "--geometry") {
                Ok(s) => geometry = Some(s),
                Err(e) => {
                    eprintln!("gmk3-cli solve: {e}");
                    return 2;
                }
            },
            "-o" | "--output" => match need_value(args, &mut i, "--output") {
                Ok(s) => output = Some(std::path::PathBuf::from(s)),
                Err(e) => {
                    eprintln!("gmk3-cli solve: {e}");
                    return 2;
                }
            },
            "--lang" => match need_value(args, &mut i, "--lang").and_then(|s| parse_lang(&s)) {
                Ok(l) => lang = l,
                Err(e) => {
                    eprintln!("gmk3-cli solve: {e}");
                    return 2;
                }
            },
            s if s.starts_with('-') && s != "-" => {
                eprintln!("gmk3-cli solve: 未知选项 {s}");
                return 2;
            }
            s => {
                if input.is_some() {
                    eprintln!("gmk3-cli solve: 只能指定一个输入文件");
                    return 2;
                }
                input = Some(s.to_owned());
            }
        }
        i += 1;
    }
    let Some(input) = input else {
        eprintln!("gmk3-cli solve: 缺少输入文件");
        return 2;
    };
    solve::run(solve::SolveOptions {
        input,
        geometry,
        pretty,
        output,
        lang,
    })
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn run_search(args: &[String]) -> i32 {
    let mut query_parts = Vec::new();
    let mut kind = None;
    let mut limit = None;
    let mut json = false;
    let mut full = false;
    let mut lang = gmk3::lang::Lang::En;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_search_help();
                return 0;
            }
            "--json" => json = true,
            "--full" => full = true,
            "--kind" => match need_value(args, &mut i, "--kind") {
                Ok(s) => kind = Some(s),
                Err(e) => {
                    eprintln!("gmk3-cli search: {e}");
                    return 2;
                }
            },
            "--limit" => match need_value(args, &mut i, "--limit").and_then(|s| {
                s.parse::<usize>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| format!("无效 --limit：{s}"))
            }) {
                Ok(n) => limit = Some(n),
                Err(e) => {
                    eprintln!("gmk3-cli search: {e}");
                    return 2;
                }
            },
            "--lang" => match need_value(args, &mut i, "--lang").and_then(|s| parse_lang(&s)) {
                Ok(l) => lang = l,
                Err(e) => {
                    eprintln!("gmk3-cli search: {e}");
                    return 2;
                }
            },
            s if s.starts_with('-') && s != "-" => {
                eprintln!("gmk3-cli search: 未知选项 {s}");
                return 2;
            }
            s => query_parts.push(s.to_owned()),
        }
        i += 1;
    }
    let query = if query_parts.is_empty() {
        None
    } else {
        Some(query_parts.join(" "))
    };
    search::run(search::SearchOptions {
        query,
        kind,
        limit,
        json,
        full,
        lang,
    })
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn run_render(args: &[String]) -> i32 {
    let mut input = None;
    let mut output = None;
    let mut geometry = None;
    let mut view = None;
    let mut size = None;
    let mut theme = None;
    let mut line_style = gmk3::view::LineStyleId::Normal;
    let mut format = None;
    let mut fonts = Vec::new();
    let mut lang = gmk3::lang::Lang::En;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_render_help();
                return 0;
            }
            "--geometry" => match need_value(args, &mut i, "--geometry") {
                Ok(s) => geometry = Some(s),
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            "--view" => match need_value(args, &mut i, "--view")
                .and_then(|s| s.parse::<usize>().map_err(|_| format!("无效 --view：{s}")))
            {
                Ok(v) => view = Some(v),
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            "--size" => match need_value(args, &mut i, "--size") {
                Ok(s) => size = Some(s),
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            "--theme" => match need_value(args, &mut i, "--theme") {
                Ok(s) => theme = Some(s),
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            "--line-style" => match need_value(args, &mut i, "--line-style").and_then(|s| {
                gmk3::view::LineStyleId::from_name(&s)
                    .ok_or_else(|| format!("无效 --line-style：{s}"))
            }) {
                Ok(v) => line_style = v,
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            "--format" => match need_value(args, &mut i, "--format") {
                Ok(s) => format = Some(s),
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            "--font" => match need_value(args, &mut i, "--font") {
                Ok(s) => fonts.push(s),
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            "-o" | "--output" => match need_value(args, &mut i, "--output") {
                Ok(s) => output = Some(std::path::PathBuf::from(s)),
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            "--lang" => match need_value(args, &mut i, "--lang").and_then(|s| parse_lang(&s)) {
                Ok(l) => lang = l,
                Err(e) => {
                    eprintln!("gmk3-cli render: {e}");
                    return 2;
                }
            },
            s if s.starts_with('-') && s != "-" => {
                eprintln!("gmk3-cli render: 未知选项 {s}");
                return 2;
            }
            s => {
                if input.is_some() {
                    eprintln!("gmk3-cli render: 只能指定一个输入文件");
                    return 2;
                }
                input = Some(s.to_owned());
            }
        }
        i += 1;
    }
    let Some(input) = input else {
        eprintln!("gmk3-cli render: 缺少输入文件");
        return 2;
    };
    render::run(render::RenderOptions {
        input,
        output,
        geometry,
        view,
        size,
        theme,
        line_style,
        format,
        fonts,
        lang,
    })
}
