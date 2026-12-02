// src/gmk3_app/clipboard.rs
//! 「粘贴」按钮用的系统剪贴板读取。
//!
//! 桌面端用 `arboard` 同步读取；网页端 `navigator.clipboard.readText()` 是异步的，
//! 结果经进程内信箱在后续帧交给对话框；Android 端暂未接入（按钮隐藏）。

use std::sync::Mutex;

/// 异步剪贴板结果的交接信箱（网页端读取完成后写入，下一帧取走）。
static INBOX: Mutex<Option<String>> = Mutex::new(None);

/// 该平台是否支持「粘贴」按钮。
pub const fn read_supported() -> bool {
    true
}

/// 写入信箱（Android 原生回调等异步来源使用）。
pub fn store_text(text: &str) {
    if let Ok(mut slot) = INBOX.lock() {
        *slot = Some(text.to_owned());
    }
}

/// 请求读取系统剪贴板；结果放入信箱，随后用 [`take_text`] 取走。
pub fn request_text(ctx: &egui::Context) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen_futures::{JsFuture, spawn_local};
        let ctx = ctx.clone();
        spawn_local(async move {
            let text = async {
                let nav = web_sys::window()?.navigator();
                let promise = nav.clipboard().read_text();
                let value = JsFuture::from(promise).await.ok()?;
                value.as_string()
            }
            .await;
            if let Some(s) = text {
                if let Ok(mut slot) = INBOX.lock() {
                    *slot = Some(s);
                }
            }
            // 让对话框在结果到达后重绘
            ctx.request_repaint();
        });
    }

    #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
    {
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            if let Ok(s) = clipboard.get_text() {
                if let Ok(mut slot) = INBOX.lock() {
                    *slot = Some(s);
                }
            }
        }
        ctx.request_repaint();
    }

    #[cfg(target_os = "android")]
    {
        crate::android::request_clipboard_text();
        ctx.request_repaint();
    }
}

/// 取走信箱中最近的剪贴板文本（无则 `None`）。
pub fn take_text() -> Option<String> {
    INBOX.lock().ok().and_then(|mut slot| slot.take())
}
