//! Gives the IDE's main thread on Windows a stack of 8 MB, as it has on Linux and macOS.

/// Windows gives a main thread 1 MB. gpui draws panel within panel by calls within calls, and a debug build at a
/// program's stop needs more than that: it ended with "has overflowed its stack" (measured 2026-12-27). The space is
/// only set aside, not used, until the thread needs it.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        println!("cargo::rustc-link-arg-bins=/STACK:8388608");
    }
}
