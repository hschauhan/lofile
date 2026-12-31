// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! LoFile: sends files to nearby phones and computers, with the engine of
//! LocalSend.

pub mod art;
pub mod engine;
pub mod files;
pub mod licences;
pub mod net;
pub mod once;
pub mod send;
pub mod store;
pub mod theme;
pub mod tray;
pub mod ui;
#[cfg(test)]
mod ui_tests;
