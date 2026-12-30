//! Linux-PAM's API as Rust: the few functions and constants the module and
//! its tests use, generated from the system's headers so they can never
//! drift from the libpam the module is loaded into.

use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=src/pam.h");
    let bindings = bindgen::Builder::default()
        .header("src/pam.h")
        .allowlist_function("pam_get_user|pam_get_authtok|pam_prompt")
        // What an application calls, for the tests.
        .allowlist_function("pam_start_confdir|pam_authenticate|pam_setcred|pam_end")
        .allowlist_type("pam_handle_t")
        .allowlist_var("PAM_.*")
        // The functions take and return them as C's int.
        .default_macro_constant_type(bindgen::MacroTypeVariation::Signed)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect(
            "Linux-PAM's headers (security/pam_modules.h, security/pam_ext.h) are needed to build",
        );
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    // The names and habits are C's, so Rust's lints don't hold for them. The
    // link is inside, so that a test that includes the module links too.
    let module = format!(
        "#[allow(dead_code, missing_docs, non_camel_case_types, non_upper_case_globals, \
         non_snake_case, clippy::all, clippy::pedantic)]\nmod sys {{\n\
         #[link(name = \"pam\")]\nextern \"C\" {{}}\n{bindings}\n}}\n"
    );
    std::fs::write(out.join("pam.rs"), module).expect("OUT_DIR is writable");
}
