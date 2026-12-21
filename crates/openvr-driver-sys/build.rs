//! Pulls in definitions from the `OpenVR` driver header and generates bindings
//! for them via bindgen.

use std::{
    fs,
    path::{Path, PathBuf},
};

mod post_process;

/// Valve SDK release used to generate the Rust bindings.
const OPENVR_VERSION: &str = "v2.18.4";

/// Downloads the matching public driver header into Cargo's build output
/// directory.
fn download_header(path: &Path) {
    let url = format!(
        "https://raw.githubusercontent.com/ValveSoftware/openvr/{OPENVR_VERSION}/headers/openvr_driver.h"
    );
    let mut response = ureq::get(&url).call().expect("download openvr_driver.h");
    let header = response
        .body_mut()
        .read_to_string()
        .expect("read openvr_driver.h response");
    fs::create_dir_all(path.parent().expect("header output directory"))
        .expect("create header output directory");
    fs::write(path, header).expect("cache openvr_driver.h");
}

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    let path = out.join(OPENVR_VERSION).join("openvr_driver.h");
    println!("cargo:rerun-if-changed={}", path.display());
    if !path.is_file() {
        download_header(&path);
    }
    let bindings = bindgen::Builder::default()
        .header(path.to_string_lossy())
        .clang_args(["-x", "c++", "-std=c++17", "-fparse-all-comments"])
        .allowlist_file(r".*[/\\]?openvr_driver\.h")
        .opaque_type("std::.*")
        .enable_cxx_namespaces()
        .generate_comments(true)
        .vtable_generation(true)
        .derive_default(true)
        .derive_copy(true)
        .derive_debug(true)
        .prepend_enum_name(false)
        .layout_tests(true)
        .parse_callbacks(Box::new(post_process::OpenVrDocCallbacks::default()));
    // Write the bindings to the module file.
    let first_pass = bindings
        .generate()
        .expect("generate openvr driver bindings")
        .to_string();
    let post = self::post_process::post_process_bindings(&first_pass);
    fs::write(out.join("openvr_driver.rs"), post).expect("write openvr_driver.rs");
}
