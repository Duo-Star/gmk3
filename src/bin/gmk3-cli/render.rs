//! `gmk3-cli render`：无头 wgpu + 无头 egui 标签 PNG 渲染。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{ViewportId, ViewportInfo};
use gmk3::document::Document;
use gmk3::export::labels::draw_canvas_labels;
use gmk3::export::png::{ExportGpu, RenderError, snapshot_font_definitions};
use gmk3::export::{
    ExportFrame, ExportOverrides, export_geometry_active_view, export_geometry_view,
};
use gmk3::view::export::CanvasSpec;
use gmk3::view::line_style::LineStyleId;
use gmk3::view::theme::ThemeId;

use crate::diag::text_diagnostic;
use crate::util::{read_input, write_output};

pub struct RenderOptions {
    pub input: String,
    pub output: Option<PathBuf>,
    pub geometry: Option<String>,
    pub view: Option<usize>,
    pub size: Option<String>,
    pub theme: Option<String>,
    pub line_style: LineStyleId,
    pub format: Option<String>,
    pub fonts: Vec<String>,
    pub lang: gmk3::lang::Lang,
}

pub fn run(opts: RenderOptions) -> i32 {
    let display = if opts.input == "-" {
        "<stdin>"
    } else {
        opts.input.as_str()
    };

    // 1. 输出路径与格式
    let out_path = match &opts.output {
        Some(p) => p.clone(),
        None => {
            if opts.input == "-" {
                eprintln!("gmk3-cli render: 从 stdin 读取时必须指定 -o");
                return 2;
            }
            Path::new(&opts.input).with_extension("png")
        }
    };
    if let Some(fmt) = &opts.format {
        if !fmt.eq_ignore_ascii_case("png") {
            eprintln!("gmk3-cli render: 仅支持 png 格式，得到 {fmt}");
            return 2;
        }
    }
    if let Some(ext) = out_path.extension().and_then(|e| e.to_str()) {
        if !ext.eq_ignore_ascii_case("png") && opts.format.is_none() {
            eprintln!("gmk3-cli render: 输出扩展名必须为 .png（得到 .{ext}）");
            return 2;
        }
        if !ext.eq_ignore_ascii_case("png") && opts.format.is_some() {
            eprintln!("gmk3-cli render: 输出扩展名 .{ext} 与 --format png 不一致");
            return 2;
        }
    }

    // 2. 参数解析/校验
    let canvas = match &opts.size {
        Some(s) => match CanvasSpec::parse_token(s) {
            Some(c) => Some(c),
            None => {
                eprintln!("gmk3-cli render: 无效 --size：{s}");
                return 2;
            }
        },
        None => None,
    };
    let theme = match &opts.theme {
        Some(s) => match ThemeId::from_dsl_name(s) {
            Some(t) => Some(t),
            None => {
                eprintln!("gmk3-cli render: 无效 --theme：{s}");
                return 2;
            }
        },
        None => None,
    };
    let mut font_blobs = Vec::new();
    for path in &opts.fonts {
        match fs::read(path) {
            Ok(bytes) => font_blobs.push((path.clone(), bytes)),
            Err(e) => {
                eprintln!("gmk3-cli render: 读取字体 {path} 失败：{e}");
                return 2;
            }
        }
    }

    // 3. 读取并解析文档
    let text = match read_input(&opts.input) {
        Ok(t) => t,
        Err(err) => {
            eprintln!("gmk3-cli render: {display}: {err}");
            return 2;
        }
    };
    let doc = match Document::from_dsl(&text) {
        Ok(d) => d,
        Err(diags) => {
            for d in diags {
                eprintln!("{}", text_diagnostic(display, &d, opts.lang));
            }
            return 1;
        }
    };
    let geo_index = match &opts.geometry {
        Some(name) => match doc.geometries().iter().position(|g| g.name == *name) {
            Some(i) => i,
            None => {
                eprintln!("gmk3-cli render: 几何图表 {name} 不存在");
                return 1;
            }
        },
        None => doc.active_geometry_index(),
    };
    let overrides = ExportOverrides {
        canvas,
        theme,
        line_style: Some(opts.line_style),
    };
    let frame = match opts.view {
        Some(v) => export_geometry_view(&doc, geo_index, v, overrides),
        None => export_geometry_active_view(&doc, geo_index, overrides),
    };
    let frame = match frame {
        Ok(f) => f,
        Err(err) => {
            eprintln!("gmk3-cli render: {err}");
            return 1;
        }
    };

    // 4. 无头设备 + 字体（Jost + 系统/CJK 回退 + 显式 --font）
    let (device, queue) = match gmk3::export::png::request_headless_device() {
        Ok(dq) => dq,
        Err(err) => {
            eprintln!("gmk3-cli render: {err}");
            return 3;
        }
    };
    let ctx = egui::Context::default();
    ctx.add_font_provider(Arc::new(
        egui_system_font_provider::SystemFontProvider::new(),
    ));
    gmk3::canvas::fonts::install(&ctx);
    if opts.line_style != LineStyleId::Ink {
        gmk3::canvas::fonts::set_line_style(&ctx, opts.line_style);
    }
    for (path, bytes) in font_blobs {
        ctx.add_font(egui::FontInsert {
            name: format!("cli-font:{path}"),
            data: egui::FontData::from_owned(bytes),
            families: vec![egui::InsertFontFamily {
                family: egui::FontFamily::Proportional,
                priority: egui::FontPriority::Highest,
            }],
        });
    }
    // 预热一次布局，让系统字体提供者按标签字符发现 CJK 字形，再快照给离屏上下文。
    warmup_labels(&ctx, &frame);
    let font_defs = snapshot_font_definitions(&ctx);

    // 5. 离屏渲染
    let mut gpu = ExportGpu::new(Some(device), Some(queue));
    if let Err(err) = gpu.start(&frame, || font_defs) {
        eprintln!("gmk3-cli render: {err}");
        return 3;
    }
    let deadline = Instant::now() + Duration::from_secs(60);
    let image = loop {
        if let Some(result) = gpu.poll() {
            match result {
                Ok(img) => break img,
                Err(err) => {
                    eprintln!("gmk3-cli render: {err}");
                    return 3;
                }
            }
        }
        if Instant::now() >= deadline {
            eprintln!(
                "gmk3-cli render: {}",
                RenderError::Gpu("渲染超时".to_owned())
            );
            return 3;
        }
        std::thread::sleep(Duration::from_millis(2));
    };

    let png = match image.encode_png() {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("gmk3-cli render: {err}");
            return 3;
        }
    };
    if let Err(err) = write_output(&out_path, &png) {
        eprintln!("gmk3-cli render: {err}");
        return 2;
    }
    0
}

fn warmup_labels(ctx: &egui::Context, frame: &ExportFrame) {
    let rect = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(frame.logical_size_pt[0], frame.logical_size_pt[1]),
    );
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(rect);
    raw.viewports.insert(
        ViewportId::ROOT,
        ViewportInfo {
            native_pixels_per_point: Some(frame.pixels_per_point),
            ..Default::default()
        },
    );
    let labels = &frame.labels;
    let output = ctx.run_ui(raw, |ui| {
        let painter = ui.painter_at(rect);
        draw_canvas_labels(&painter, rect, labels);
    });
    output.drop_without_applying_deltas();
}
