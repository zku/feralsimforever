//! Rotations become code while the page runs (shared/jit.rs), and that code goes into the module's table of functions.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for a in ["--export-table", "--growable-table"] { println!("cargo:rustc-cdylib-link-arg={a}") }
}
