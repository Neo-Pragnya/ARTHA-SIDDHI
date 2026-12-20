//! Rebuild this crate whenever the built console (`web/dist`) appears or changes.
//!
//! In a release build rust-embed copies `web/dist` into the binary at compile time and tracks only
//! the files that existed then. A binary compiled before the console was built (for example by
//! `make cases` early in `make gate` on a fresh clone) would otherwise keep serving the
//! "console not built" page after `npm run build`, because nothing told cargo to recompile. Cargo
//! scans a directory named here recursively, and reruns the script (and so recompiles the crate)
//! on every build while the directory does not exist.

fn main() {
    println!("cargo:rerun-if-changed=../../web/dist");
    println!("cargo:rerun-if-changed=build.rs");
}
