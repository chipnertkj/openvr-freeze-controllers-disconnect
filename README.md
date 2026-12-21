# Freeze OpenVR controllers on disconnect

[![Release workflow](https://github.com/chipnertkj/openvr-freeze-controllers-disconnect/actions/workflows/release.yml/badge.svg)](https://github.com/chipnertkj/openvr-freeze-controllers-disconnect/actions/workflows/release.yml)
[![GitHub releases](https://img.shields.io/badge/download-GitHub%20Releases-blue)](https://github.com/chipnertkj/openvr-freeze-controllers-disconnect/releases/latest)
[![openvr-driver-sys on crates.io](https://img.shields.io/crates/v/openvr-driver-sys?label=openvr-driver-sys)](https://crates.io/crates/openvr-driver-sys)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

A SteamVR driver that freezes a disconnected controller at its last valid tracked position and orientation. The controller starts moving again when it reconnects and sends new poses.

This workaround solves an issue with Meta Quest 3 and Pro controllers disappearing when streaming PCVR between SteamVR and the headset using Steam Link.

## Installation

### Install on Windows

1. Close SteamVR.
2. Download [`controller-freeze-windows.zip`](https://github.com/chipnertkj/openvr-freeze-controllers-disconnect/releases/latest/download/controller-freeze-windows.zip).
3. Once it's downloaded, right-click the file, choose **Extract All**, then **Extract** (or any other extract method).
4. In the **extracted** folder, double-click `install.bat`.
5. Start SteamVR (it should just work).

Windows might tell you this file could be dangerous. It's a sensible warning – you should only run it if you trust this project (i.e. [me](https://github.com/chipnertkj)). If you have any doubts, you can read any part of the source code (including the contents of the installer) in this repository. The installer just copies the driver files into SteamVR's drivers folder.

The installer might complain if it's unable to locate the SteamVR folder. If that happens, you can manually tell it where to look.

You can find the path to the SteamVR folder using the following steps:

1. In Steam, right-click **SteamVR** in your library.
2. Choose **Manage > Browse local files**.
3. Copy the path from the address bar of the file explorer.
4. Then just paste it into the installer and press Enter.

You can also pass the path as an argument, for example:

```text
install.bat "D:\SteamLibrary\steamapps\common\SteamVR"
```

### Install on Linux

Note that, while the driver is written using cross-platform dependencies, it has not been tested on Linux (if you have, please open an issue to let me know).

1. Close SteamVR.
2. Extract the `controller-freeze-linux.tar.gz` from the [GitHub release](https://github.com/chipnertkj/openvr-freeze-controllers-disconnect/releases/latest).
3. Copy the extracted `openvr-freeze-controllers-disconnect` directory into `SteamVR/drivers/` in the Steam library where SteamVR is installed. For a default Steam library, try `~/.local/share/Steam/steamapps/common/SteamVR/drivers/`.

The installed directory should look like this:

```text
SteamVR/drivers/openvr-freeze-controllers-disconnect/
- driver.vrdrivermanifest
- bin/linux64/driver_openvr-freeze-controllers-disconnect.so
```

Start SteamVR after copying the files.

## Choose which controllers to freeze

The driver looks for `allowed.txt` and `ignored.txt` in its install directory.

By default, the driver ships with inactive example files. You can rename or copy an example to the corresponding `.txt` file to activate it, and edit the rules using reference values in `devices.json` in the same directory.

You may consult this table to understand how the files interact:

| Files present | Controllers eligible to freeze |
| --- | --- |
| Neither file | All controllers |
| `allowed.txt` only | Controllers that match an allow rule |
| `ignored.txt` only | Controllers that match no ignore rule |
| Both files | Controllers that match an allow rule and no ignore rule |

An empty `allowed.txt` disables freezing for all controllers. Removing the file restores the default of allowing every controller before applying ignores. The driver checks for changes every few seconds.

Use `model=Example Model` to match a whole model name, or `model~=glove` to match part of one. Matching ignores case.
Check `devices.json` for names reported by your setup.

Supported rule keys and their meaning:

| Key | SteamVR property |
| --- | --- |
| `manufacturer` | `Prop_ManufacturerName_String` |
| `model` | `Prop_ModelNumber_String` |
| `type` | `Prop_RegisteredDeviceType_String` |
| `input_profile` | `Prop_InputProfilePath_String` |

## Uninstalling

To uninstall on either platform, close SteamVR and remove the installed driver directory.
It should be at `{SteamVR}/drivers/openvr-freeze-controllers-disconnect/`.

On Windows releases, you can also run `uninstall.bat` to uninstall the driver automatically.

## Build from source

[Install Rust](https://www.rust-lang.org/tools/install) and connect to the internet for the first build. The bindings are generated using [`bindgen`](https://github.com/rust-lang/rust-bindgen) with libclang from Valve's [OpenVR v2.18.4 header](https://github.com/ValveSoftware/openvr/blob/v2.18.4/headers/openvr_driver.h), which is automatically downloaded at build time.

On Windows, run `build.ps1` to stage the release files in `dist/`, or `deploy.ps1` to build and install.

On Linux, run:

```text
cargo build --locked --release -p openvr-freeze-controllers-disconnect
```

Copy `crates/openvr-freeze-controllers-disconnect/driver.vrdrivermanifest` and `target/release/libopenvr_freeze_controllers_disconnect.so` into the layout described in installation instructions. Remember to rename the library to `driver_openvr-freeze-controllers-disconnect.so` when you copy it.

## Releases

To publish a new release, push a tag that matches the driver version, such as `v0.1.0`. The [release workflow](.github/workflows/release.yml) builds and tests both platforms, then attaches the Windows ZIP with `install.bat` and the Linux tarball containing the shared library to the same GitHub release.

Only `openvr-driver-sys` is published to crates.io. The SteamVR driver is distributed through GitHub Releases.

Run `pwsh -File package.ps1` to build and verify the sys crate archive in `target/package/`. The script stages the shared license files in a temporary workspace. To publish the crate after logging in with `cargo login`, run:

```text
pwsh -File package.ps1 -Publish openvr-driver-sys
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

The downloaded Valve header is available under the [BSD 3-Clause license](LICENSE-OpenVR).
