//! Links WPE WebKit's web process extension API through pkg-config and
//! writes the Rust declarations of the calls this extension makes with
//! bindgen from the installed headers, as the browser's own build.rs does
//! for the UI process.

use std::env;
use std::path::PathBuf;

fn main() {
    let library = pkg_config::Config::new()
        .atleast_version("2.54")
        .probe("wpe-web-process-extension-2.0")
        .unwrap_or_else(|error| panic!("{error}"));

    // The extension header is what a web process extension includes; it
    // brings in GLib, GObject, libsoup and JavaScriptCore's GLib API.
    let header = "#include <wpe/webkit-web-process-extension.h>\n";
    let bindings = bindgen::Builder::default()
        .header_contents("danube-gpc.h", header)
        .clang_args(library.include_paths.iter().map(|p| format!("-I{}", p.display())))
        .allowlist_function(
            "webkit_(script_world_get_default|frame_get_js_context_for_script_world|uri_request_get_http_headers)",
        )
        .allowlist_function("jsc_(context_evaluate|context_get_exception|exception_get_message|value_get_context)")
        .allowlist_function("soup_message_headers_replace")
        .allowlist_function("g_(signal_connect_data|object_unref|warning|log)")
        .allowlist_type("(WebKit|JSC|Soup).*")
        // C enums as plain integer constants, as GLib's API takes them.
        .prepend_enum_name(false)
        .layout_tests(false)
        .generate_comments(false)
        .generate()
        .expect("bindgen reads WPE WebKit's headers");
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    bindings
        .write_to_file(out.join("bindings.rs"))
        .expect("bindings.rs is written");
}
