# `openvr-driver-sys`

[![OpenVR SDK v2.18.4](https://img.shields.io/badge/OpenVR-v2.18.4-blue)](https://github.com/ValveSoftware/openvr/tree/v2.18.4)
[![openvr-driver-sys on crates.io](https://img.shields.io/crates/v/openvr-driver-sys?label=openvr-driver-sys)](https://crates.io/crates/openvr-driver-sys)
[![GitHub repository](https://img.shields.io/badge/source-GitHub-181717?logo=github)](https://github.com/chipnertkj/openvr-freeze-controllers-disconnect)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

Raw Rust bindings to [Valve's OpenVR 2.18.4 driver header](https://github.com/ValveSoftware/openvr/blob/v2.18.4/headers/openvr_driver.h).

This library exposes the generated driver declarations through `openvr_driver_sys::vr`. Virtual methods are exposed through typed vtable fields. Callers must supply a live object implementing the matching interface version and comply with the target C++ ABI.

## Build requirements

The build script automatically downloads Valve's `OpenVR` 2.18.4 driver header into Cargo's build output directory and generates bindings with libclang and [`bindgen`](https://github.com/rust-lang/rust-bindgen).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../../LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](../../LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

The downloaded Valve header is available under the [BSD 3-Clause license](../../LICENSE-OpenVR).
