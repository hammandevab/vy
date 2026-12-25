#![no_main]
//! `cargo +nightly fuzz run webp`: see `vy_fuzz::entry::webp`.

libfuzzer_sys::fuzz_target!(|data: &[u8]| vy_fuzz::entry::webp(data));
