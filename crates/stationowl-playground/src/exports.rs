// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What JavaScript calls. A text goes in by `bench_input(length)`, which gives the place to write its
//! bytes to, and comes out as a length and `bench_output()`, the place to read them from. Rust itself
//! follows no pointer here; only the exported names need `unsafe`.
#![allow(unsafe_code)]

use crate::Bench;
use std::cell::RefCell;

#[derive(Default)]
struct Desk {
    bench: Bench,
    input: Vec<u8>,
    output: String,
}

thread_local! {
    static DESK: RefCell<Desk> = RefCell::default();
}

/// Gives the text that was put in to `work` and keeps what it says.
fn answer(work: impl FnOnce(&mut Bench, &str) -> String) -> usize {
    DESK.with_borrow_mut(|desk| {
        let text = String::from_utf8_lossy(&desk.input);
        desk.output = work(&mut desk.bench, &text);
        desk.output.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_input(length: usize) -> *mut u8 {
    DESK.with_borrow_mut(|desk| {
        desk.input = vec![0; length];
        desk.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_output() -> *const u8 {
    DESK.with_borrow(|desk| desk.output.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_read() -> usize {
    answer(|bench, text| bench.read(text).to_string())
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_step(seconds: f64) -> usize {
    answer(|bench, _| bench.step(seconds).to_string())
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_draw() -> usize {
    answer(|bench, screen| bench.draw(screen))
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_act() -> usize {
    answer(|bench, what| bench.act(what).to_string())
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_restart() {
    DESK.with_borrow_mut(|desk| desk.bench.restart());
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_style() -> usize {
    answer(|_, _| Bench::style())
}
