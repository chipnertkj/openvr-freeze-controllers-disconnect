#![doc = include_str!("../README.md")]

#[allow(
    // Required for C/C++ naming conventions.
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    // Required for bindgen-generated unsafe blocks & FFI boilerplate.
    clippy::undocumented_unsafe_blocks,
    // Remaining C unions/types that can't auto-derive Debug.
    missing_debug_implementations,
    missing_copy_implementations,
    // Silence noisy lints.
    missing_docs,
    clippy::pedantic,
    clippy::missing_docs_in_private_items,
    clippy::too_long_first_doc_paragraph
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/openvr_driver.rs"));
}

pub use generated::root::vr::*;
