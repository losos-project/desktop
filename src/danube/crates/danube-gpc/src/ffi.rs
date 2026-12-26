//! The C API this extension calls: WebKit's, JavaScriptCore's and
//! libsoup's few functions, declared by bindgen from the installed headers
//! (build.rs). Only lib.rs calls into it.

#![allow(
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case,
    dead_code,
    unsafe_op_in_unsafe_fn,
    clippy::all,
    clippy::pedantic
)]

include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
