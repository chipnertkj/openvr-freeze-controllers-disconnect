# `OpenVR` Freeze Controllers Disconnect

[![GitHub releases](https://img.shields.io/badge/download-GitHub%20Releases-blue)](https://github.com/chipnertkj/openvr-freeze-controllers-disconnect/releases/latest)
[![GitHub repository](https://img.shields.io/badge/source-GitHub-181717?logo=github)](https://github.com/chipnertkj/openvr-freeze-controllers-disconnect)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

A `SteamVR` driver that freezes a disconnected controller at its last valid position and orientation.
It forwards incoming poses again after the device reconnects.
Devices other than controllers and controllers without a saved pose pass through unchanged.

## Usage

For Windows x64, extract the project's GitHub release ZIP and run the included `install.bat` with `SteamVR` closed. If building from the workspace, run `deploy.ps1` to build and install locally.

This crate builds a `cdylib` with the `HmdDriverFactory` entry point. The driver manifest and platform libraries use the name `openvr-freeze-controllers-disconnect`.

On Linux, build the shared library with `cargo build --locked --release -p openvr-freeze-controllers-disconnect`.
See the repository README for the install layout.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../../LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](../../LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

The downloaded Valve header is available under the [BSD 3-Clause license](../../LICENSE-OpenVR).
