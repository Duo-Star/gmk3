//! 网页 iframe 嵌入协议：通过 `postMessage` 接收 gmk3 DSL。
//!
//! 普通顶层网页不会安装监听器（`ENABLED=false`），每帧只做一次原子读；
//! 仅在确实被嵌入 iframe 时启用监听、握手并处理消息。

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{MessageEvent, Window};

use super::*;

struct Incoming {
    origin: String,
    kind: IncomingKind,
}

enum IncomingKind {
    LoadDsl {
        dsl: String,
        display: EmbedDisplay,
        geometry: Option<String>,
        view: Option<usize>,
        request_id: Option<String>,
    },
    ProtocolError {
        message: String,
        request_id: Option<String>,
    },
}

static INBOX: Mutex<Vec<Incoming>> = Mutex::new(Vec::new());
static HAS_INBOX: AtomicBool = AtomicBool::new(false);
static ENABLED: AtomicBool = AtomicBool::new(false);

/// 普通网页（非 iframe）调用时直接返回；仅嵌入时安装监听器。
pub(crate) fn install_listener(ctx: &egui::Context) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(Some(parent)) = window.parent() else {
        return;
    };
    let win_js: JsValue = window.clone().into();
    let parent_js: JsValue = parent.into();
    if js_sys::Object::is(&win_js, &parent_js) {
        // 顶层网页：不启用嵌入监听，保持普通访问零额外工作。
        return;
    }
    if ENABLED.swap(true, Ordering::AcqRel) {
        return;
    }
    let ctx_for_msg = ctx.clone();
    let closure = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        handle_message(&event, &ctx_for_msg);
    });
    let _ = window.add_event_listener_with_callback("message", closure.as_ref().unchecked_ref());
    closure.forget();
    log::debug!("gmk3 embed: message listener installed");
    send_ready("*");
}

pub(crate) fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

fn handle_message(event: &MessageEvent, ctx: &egui::Context) {
    let origin = event.origin();
    if !origin_allowed(&origin) {
        log::warn!("gmk3 embed: ignored message from disallowed origin {origin:?}");
        return;
    }
    let Some(parent) = parent_window() else {
        return;
    };
    let parent_js: JsValue = parent.into();
    let Some(source) = event.source() else {
        return;
    };
    let source_js: JsValue = source.into();
    if !js_sys::Object::is(&source_js, &parent_js) {
        log::warn!("gmk3 embed: ignored message not sent by window.parent");
        return;
    }
    let data = event.data();
    if !data.is_object() {
        return;
    }
    let type_val = js_sys::Reflect::get(&data, &JsValue::from_str("type"))
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    match type_val.as_str() {
        "gmk3:ping" => {
            send_ready(&origin);
        }
        "gmk3:load-dsl" => {
            let request_id = request_id_from(&data);
            let Ok(dsl_val) = js_sys::Reflect::get(&data, &JsValue::from_str("dsl")) else {
                push(Incoming {
                    origin,
                    kind: IncomingKind::ProtocolError {
                        message: "missing dsl".to_owned(),
                        request_id,
                    },
                });
                ctx.request_repaint();
                return;
            };
            let Some(dsl) = dsl_val.as_string() else {
                push(Incoming {
                    origin,
                    kind: IncomingKind::ProtocolError {
                        message: "dsl must be a string".to_owned(),
                        request_id,
                    },
                });
                ctx.request_repaint();
                return;
            };
            let display = match optional_string(&data, "display") {
                Ok(None) => EmbedDisplay::Canvas,
                Ok(Some(s)) if s == "canvas" => EmbedDisplay::Canvas,
                Ok(Some(s)) if s == "overview" => EmbedDisplay::Overview,
                Ok(Some(s)) => {
                    push(Incoming {
                        origin,
                        kind: IncomingKind::ProtocolError {
                            message: format!("unknown display: {s}"),
                            request_id,
                        },
                    });
                    ctx.request_repaint();
                    return;
                }
                Err(message) => {
                    push(Incoming {
                        origin,
                        kind: IncomingKind::ProtocolError {
                            message,
                            request_id,
                        },
                    });
                    ctx.request_repaint();
                    return;
                }
            };
            let geometry = match optional_string(&data, "geometry") {
                Ok(v) => v,
                Err(message) => {
                    push(Incoming {
                        origin,
                        kind: IncomingKind::ProtocolError {
                            message,
                            request_id,
                        },
                    });
                    ctx.request_repaint();
                    return;
                }
            };
            let view = match optional_usize(&data, "view") {
                Ok(v) => v,
                Err(message) => {
                    push(Incoming {
                        origin,
                        kind: IncomingKind::ProtocolError {
                            message,
                            request_id,
                        },
                    });
                    ctx.request_repaint();
                    return;
                }
            };
            log::debug!(
                "gmk3 embed: queued load-dsl request (display={display:?}, geometry={geometry:?}, view={view:?})"
            );
            push(Incoming {
                origin,
                kind: IncomingKind::LoadDsl {
                    dsl,
                    display,
                    geometry,
                    view,
                    request_id,
                },
            });
            ctx.request_repaint();
        }
        _ => {}
    }
}

fn push(msg: Incoming) {
    if let Ok(mut inbox) = INBOX.lock() {
        inbox.push(msg);
        HAS_INBOX.store(true, Ordering::Release);
    }
}

fn take_inbox() -> Vec<Incoming> {
    if !HAS_INBOX.swap(false, Ordering::AcqRel) {
        return Vec::new();
    }
    match INBOX.lock() {
        Ok(mut inbox) => std::mem::take(&mut *inbox),
        Err(_) => Vec::new(),
    }
}

fn optional_string(data: &JsValue, key: &str) -> Result<Option<String>, String> {
    let v = js_sys::Reflect::get(data, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED);
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    v.as_string()
        .map(Some)
        .ok_or_else(|| format!("{key} must be a string"))
}

fn optional_usize(data: &JsValue, key: &str) -> Result<Option<usize>, String> {
    let v = js_sys::Reflect::get(data, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED);
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    let n = v
        .as_f64()
        .ok_or_else(|| format!("{key} must be a non-negative integer"))?;
    if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
        return Err(format!("{key} must be a non-negative integer"));
    }
    Ok(Some(n as usize))
}

fn request_id_from(data: &JsValue) -> Option<String> {
    let v = js_sys::Reflect::get(data, &JsValue::from_str("requestId")).ok()?;
    v.as_string().or_else(|| v.as_f64().map(|n| n.to_string()))
}

fn parent_window() -> Option<Window> {
    web_sys::window()?.parent().ok().flatten()
}

fn send_parent(target_origin: &str, msg: &JsValue) {
    if let Some(parent) = parent_window() {
        let _ = parent.post_message(msg, target_origin);
    }
}

fn send_ready(target_origin: &str) {
    let obj = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("type"),
        &JsValue::from_str("gmk3:ready"),
    );
    send_parent(target_origin, &obj.into());
}

fn send_loaded(target_origin: &str, request_id: Option<&str>) {
    let obj = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("type"),
        &JsValue::from_str("gmk3:loaded"),
    );
    if let Some(id) = request_id {
        let _ = js_sys::Reflect::set(
            &obj,
            &JsValue::from_str("requestId"),
            &JsValue::from_str(id),
        );
    }
    send_parent(target_origin, &obj.into());
}

fn send_error(
    target_origin: &str,
    request_id: Option<&str>,
    message: Option<&str>,
    diagnostics: Option<&[crate::monkey::gmk::Diagnostic]>,
) {
    let obj = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("type"),
        &JsValue::from_str("gmk3:error"),
    );
    if let Some(id) = request_id {
        let _ = js_sys::Reflect::set(
            &obj,
            &JsValue::from_str("requestId"),
            &JsValue::from_str(id),
        );
    }
    if let Some(message) = message {
        let _ = js_sys::Reflect::set(
            &obj,
            &JsValue::from_str("message"),
            &JsValue::from_str(message),
        );
    }
    if let Some(diags) = diagnostics {
        let arr = js_sys::Array::new();
        for d in diags {
            let item = js_sys::Object::new();
            let _ = js_sys::Reflect::set(
                &item,
                &JsValue::from_str("line"),
                &JsValue::from_f64(d.line as f64),
            );
            let _ = js_sys::Reflect::set(
                &item,
                &JsValue::from_str("col"),
                &JsValue::from_f64(d.col as f64),
            );
            let text = crate::i18n::diagnostic(Lang::En, d);
            let _ = js_sys::Reflect::set(
                &item,
                &JsValue::from_str("message"),
                &JsValue::from_str(&text),
            );
            arr.push(&item.into());
        }
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("diagnostics"), &arr.into());
    }
    send_parent(target_origin, &obj.into());
}

fn origin_allowed(origin: &str) -> bool {
    if matches!(
        origin,
        "https://geomky.cloud" | "https://www.geomky.cloud" | "https://duo-star.github.io"
    ) {
        return true;
    }
    // 本地调试：
    // - `file://` 页面或 sandboxed iframe 的 opaque origin 是字符串 "null"；
    // - localhost / loopback / 0.0.0.0 与私有局域网 IPv4 的 http(s) 开发服务器
    //   （含任意端口）。
    if origin == "null" {
        return true;
    }
    let Some((scheme, rest)) = origin.split_once("://") else {
        return false;
    };
    if !matches!(scheme, "http" | "https") {
        return false;
    }
    let authority = rest.split('/').next().unwrap_or("");
    let host = if let Some(v6) = authority.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    if matches!(host, "localhost" | "127.0.0.1" | "::1" | "0.0.0.0")
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || (!host.is_empty() && !host.contains('.') && !host.contains(':'))
    {
        // loopback、单标签主机名（如局域网机器名）与 mDNS .local
        return true;
    }
    let octets: Vec<u8> = host
        .split('.')
        .map(|part| part.parse::<u8>())
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_default();
    if octets.len() == 4 {
        return matches!(octets[0], 10 | 127)
            || (octets[0] == 192 && octets[1] == 168)
            || (octets[0] == 172 && (16..=31).contains(&octets[1]));
    }
    false
}

impl Gmk3App {
    /// 每帧在收件箱非空时处理 iframe 消息；普通网页只做一次原子判断。
    pub(crate) fn poll_web_messages(&mut self, is_portrait: bool) {
        if !is_enabled() {
            return;
        }
        for msg in take_inbox() {
            match msg.kind {
                IncomingKind::ProtocolError {
                    message,
                    request_id,
                } => send_error(&msg.origin, request_id.as_deref(), Some(&message), None),
                IncomingKind::LoadDsl {
                    dsl,
                    display,
                    geometry,
                    view,
                    request_id,
                } => {
                    match self.load_embed_dsl(&dsl, display, geometry.as_deref(), view, is_portrait)
                    {
                        Ok(()) => send_loaded(&msg.origin, request_id.as_deref()),
                        Err(EmbedLoadError::Parse(diags)) => send_error(
                            &msg.origin,
                            request_id.as_deref(),
                            Some("DSL parse failed"),
                            Some(&diags),
                        ),
                        Err(EmbedLoadError::UnknownGeometry(name)) => send_error(
                            &msg.origin,
                            request_id.as_deref(),
                            Some(&format!("unknown geometry: {name}")),
                            None,
                        ),
                        Err(EmbedLoadError::ViewOutOfRange(v)) => send_error(
                            &msg.origin,
                            request_id.as_deref(),
                            Some(&format!("view index out of range: {v}")),
                            None,
                        ),
                    }
                }
            }
        }
    }
}
