//! Has Cargo build the crate again when a translation changes: the macro that
//! reads the files cannot tell Cargo about them.

fn main() {
    println!("cargo:rerun-if-changed=../../locales");
}
