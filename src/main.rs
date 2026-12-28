#![windows_subsystem = "windows"]
use serde_json::{json, Value};
use std::{
    ptr::{null, null_mut},
    sync::mpsc::*,
    thread,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus as gp},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
mod diagnostics;
mod player;
mod server;
use server::*;
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
type Res<T> = Result<T, String>;
type Section = (String, Vec<Value>);
#[derive(Clone)]
enum Page {
    Home,
    Browse(String, String, usize),
    Series(String, String),
}
fn txt<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn num(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}
mod paint;
mod settings;
mod style;
use paint::*;
mod ui;
use ui::*;
mod frame_clock;
mod runtime;
mod update;
mod window;
fn main() {
    if update::launch().is_some() {
        return;
    }
    diagnostics::install();
    unsafe { window::launch() }
    player::drain_on_exit();
}
mod activity;
#[cfg(test)]
mod check;
mod context;
mod deck;
mod desktop;
mod hub;
mod preview;
mod session;
mod web;
