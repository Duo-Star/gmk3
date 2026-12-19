use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_gmk3"))
}

fn manifest(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gmk3_cli_{}_{}", std::process::id(), name))
}

#[test]
fn check_success_is_quiet_and_json_error_is_machine_readable() {
    let out = bin()
        .args(["check", "examples/sample.gmk3"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    assert!(out.stderr.is_empty());

    let path = temp_path("bad.gmk3");
    std::fs::write(&path, "// gmk3 0.0.5\n[geometry]\nA : d_zzz 1 2\n").unwrap();
    let out = bin()
        .args(["check", "--json", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"schema\":\"gmk3.error.v1\""), "{text}");
    assert!(text.contains("\"code\":\"unknown_method\""), "{text}");
    assert!(text.contains("\"line\":3"), "{text}");
    assert!(text.contains("\"column\":5"), "{text}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn solve_outputs_structured_geometry_from_stdin() {
    let dsl = "// gmk3 0.0.5\n// t\n[geometry]\nA : d_xy_f_f 1 2 # sun\n// note\nB : d_xy_f_f 3 4\nl : l_join_d_d A B\n[views]\nactive 0\nview mode=projective image=320x240@1 export_theme=atom-night\n";
    let mut child = bin()
        .args(["solve", "-", "--pretty"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(dsl.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"schema\": \"gmk3.solve.v1\""));
    assert!(text.contains("\"active_geometry\": \"main\""));
    assert!(text.contains("\"name\": \"A\""));
    assert!(text.contains("\"color\": \"sun\""));
    assert!(text.contains("\"homogeneous\""));
    assert!(text.contains("\"affine\""));
    assert!(text.contains("\"notes\""));
    assert!(text.contains("\"views\""));
    assert!(text.contains("\"theme\": \"atom-night\""));
    assert!(text.contains("\"source\": {"));
}

#[test]
fn solve_failure_uses_error_envelope() {
    let path = temp_path("bad_solve.gmk3");
    std::fs::write(&path, "[geometry]\na : no_such_method\n").unwrap();
    let out = bin()
        .args(["solve", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"schema\":\"gmk3.error.v1\""), "{text}");
    assert!(text.contains("unknown_method"), "{text}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn search_uses_shared_catalog_and_variants() {
    let out = bin()
        .args(["search", "d_meet_l_l", "--json", "--full"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"schema\":\"gmk3.search.v1\""), "{text}");
    assert!(
        text.contains("\"wiki_url\":\"https://geomky.cloud/wiki/d_meet_l_l/\""),
        "{text}"
    );
    assert!(text.contains("\"math\":"), "{text}");
    assert!(text.contains("\"example_dsl\":"), "{text}");
    assert!(text.contains("\"rust\":"), "{text}");
    assert!(text.contains("\"cores\":"), "{text}");

    let out = bin()
        .args(["search", "l_par_l_d", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"name\":\"l_par_d_l\""), "{text}");
    assert!(text.contains("\"matched_variant\":\"l_par_l_d\""), "{text}");
}

#[test]
fn render_validates_options_and_png_when_gpu_exists() {
    let out = bin()
        .args([
            "render",
            "examples/sample.gmk3",
            "-o",
            "/tmp/gmk3_cli_bad.png",
            "--size",
            "not-a-size",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));

    if gmk3::export::png::create_headless_device().is_none() {
        eprintln!("跳过 CLI PNG 测试：无可用 wgpu 适配器");
        return;
    }
    let out_path = temp_path("render.png");
    let out = bin()
        .args([
            "render",
            "examples/sample.gmk3",
            "-o",
            out_path.to_str().unwrap(),
            "--size",
            "96x64@1",
            "--theme",
            "gruvbox-night",
            "--geometry",
            "双曲情形",
            "--view",
            "0",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = std::fs::read(&out_path).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let _ = std::fs::remove_file(out_path);
    let _ = manifest("examples/sample.gmk3");
}
