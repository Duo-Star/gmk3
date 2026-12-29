// Copyright (C) 2026 Duo-Star
// SPDX-License-Identifier: AGPL-3.0-only

// src/lib.rs

//! gmk3 —— 交互式几何软件核心库
//!
//! 数学内核位于 [`pakoo_forest`]。

pub mod canvas;
pub mod document;
pub mod export;
pub mod i18n;
pub mod lang;
pub mod monkey;
pub mod pakoo_forest;
pub mod scene;
pub mod view;

pub mod gmk3_app;

// Android 入口（导出 android_main），仅 Android 目标编译
#[cfg(target_os = "android")]
pub mod android;
