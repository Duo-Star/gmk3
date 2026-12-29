// Copyright (C) 2026 Duo-Star
// SPDX-License-Identifier: AGPL-3.0-only

// Windows 发布版不弹出额外的控制台窗口
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// src/main.rs
use eframe::AppCreator;
use gmk3::document::Document;
use gmk3::gmk3_app::app::Gmk3App;

/// 以给定初始文档启动应用；`start_overview` 用于打开内置示例后直接进总览。
fn se(initial_doc: Document, start_overview: bool) -> AppCreator<'static> {
    Box::new(move |cc| {
        let mut app = Gmk3App::new(cc, initial_doc);
        if start_overview {
            app.open_overview_on_start();
        }
        Ok(Box::new(app))
    })
}

// 桌面端原生入口
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn main() -> eframe::Result {
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("gmk3")
        .with_inner_size([1100.0, 760.0]);
    let viewport =
        match eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/gmk3-256.png")) {
            Ok(icon) => viewport.with_icon(std::sync::Arc::new(icon)),
            Err(_) => viewport,
        };
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native("gmk3", options, se(Document::new(), false))
}

// Android 端入口在 lib 的 android_main（见 src/android.rs），此 bin 仅占位保证可编译
#[cfg(target_os = "android")]
fn main() {}

// 网页端 (WebAssembly) 入口
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    // 把 Rust 的 log / panic 转发到浏览器控制台
    eframe::WebLogger::init(log::LevelFilter::Debug).ok();

    // 网页端没有 NativeOptions，使用 WebOptions 默认会在可用时优先使用 wgpu，否则自动回退到 WebGL
    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("没有 window")
            .document()
            .expect("没有 document");

        let canvas = document
            .get_element_by_id("pakoo_canvas")
            .expect("找不到 id 为 the_canvas_id 的 canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the_canvas_id 不是一个 HtmlCanvasElement");

        // 网页地址 query：`?ex=calculate.gmk3` 启动时直接加载对应内置示例并进入总览。
        let example_doc = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .and_then(|search| gmk3::gmk3_app::app::example_from_query(&search));
        let start_overview = example_doc.is_some();
        let initial_doc = example_doc.unwrap_or_else(Document::new);

        let start_result = eframe::WebRunner::new()
            .start(canvas, web_options, se(initial_doc, start_overview))
            .await;

        let loading_text = document.get_element_by_id("loading_text");
        match start_result {
            Ok(_) => {
                if let Some(el) = loading_text {
                    el.remove();
                }
            }
            Err(e) => {
                if let Some(el) = loading_text {
                    el.set_inner_html("<p>应用崩溃了，请查看浏览器控制台。</p>");
                }
                panic!("启动 eframe 应用失败: {e:?}");
            }
        }
    });
}
