//! Post processing for output file.

use bindgen::callbacks::ParseCallbacks;
use regex::Regex;

/// Bindgen callbacks used to post-process doc comments in bindings.
#[derive(Debug, Default)]
pub(super) struct OpenVrDocCallbacks {
    /// Inner bindgen callbacks.
    cargo: bindgen::CargoCallbacks,
}

impl ParseCallbacks for OpenVrDocCallbacks {
    fn header_file(&self, filename: &str) {
        self.cargo.header_file(filename);
    }

    fn include_file(&self, filename: &str) {
        self.cargo.include_file(filename);
    }

    fn read_env_var(&self, key: &str) {
        self.cargo.read_env_var(key);
    }

    fn process_comment(&self, comment: &str) -> Option<String> {
        /// Matches bare URLs in the header comments.
        static URLS: std::sync::LazyLock<Regex> =
            std::sync::LazyLock::new(|| Regex::new(r"https?://[^\s<>]+").expect("URL pattern"));
        let mut lines = Vec::new();
        for raw in comment.lines() {
            let trimmed = raw.trim();
            // Strip leading `*` from `/* ... */` and `/** ... */` blocks.
            let line = trimmed.strip_prefix('*').map_or(trimmed, str::trim_start);
            // Strip stray `*/` and `/*` when two adjacent block comments get
            // merged (e.g. `DriverPose_t::vecPosition`).
            let line = line.trim_end_matches("*/").trim_start_matches("/*").trim();
            // Drop pure separator / banner lines like:
            // "------------ Power State Functions -----------------------".
            if line.is_empty() || line.contains("---") || line.contains("===") {
                if lines.last().is_some_and(|l: &String| !l.is_empty()) {
                    lines.push(String::new());
                }
                continue;
            }
            // Drop noisy section headers & commented-out enum variants that
            // Clang attaches to unrelated subsequent items.
            if line.contains("// DELETED")
                || line.contains("// Deprecated")
                || line.contains("// not needed:")
                || line.contains("// No data")
                || line.starts_with("Never make error 259")
                || line.starts_with("reserved ")
                || line.starts_with("Prop_")
                || line.starts_with("VREvent_")
                || line.starts_with("VRInitError_")
                || line.starts_with("ShowUI_")
                || line.starts_with("general properties that apply to all device classes")
                || line.starts_with("Properties that are unique to ")
                || line.starts_with("Properties that are used ")
                || line.starts_with("Properties that are set internally")
                || line.starts_with("Driver requested mura correction properties")
                || line.starts_with("Pipewire Audio Stuff")
                || line.starts_with("Additional Roomview and Chaperone Properties")
                || line.starts_with("Addl SteamVR Reserved Space")
                || line.starts_with("Vendors are free to expose")
            {
                continue;
            }
            // Convert DriverPose_t coordinate notes (`+[0] (x) is right`) into
            // a clean Markdown list.
            let line = if line.starts_with("+[") || line.starts_with("-[") {
                format!("- `{line}`")
            } else {
                line.to_string()
            };
            let line = line.replace("driver_<name>", "`driver_<name>`");
            // Escape bare `[...]` (e.g. `float[4]`,
            // `double[vr::k_unMaxDistortionFunctionParameters]`) so rustdoc
            // doesn't treat them as broken intra-doc links, unless inside
            // backticks.
            let line = if line.contains('`') || line.contains("](") {
                line
            } else {
                line.replace('[', "\\[").replace(']', "\\]")
            };
            // Wrap bare `{driver}/icons/...` template paths in backticks so
            // rustdoc doesn't complain.
            let line = line.replace(
                "{driver}/icons/icon_filename",
                "`{driver}/icons/icon_filename`",
            );
            // Avoid accidental 4-space indented code blocks when
            // `IServerTrackedDeviceProvider::Init` has a tab before `config
            // files.`
            let line = line.replace('\t', " ");

            lines.push(URLS.replace_all(&line, "<$0>").into_owned());
        }
        // Trim leading and trailing blank lines.
        while lines.first().is_some_and(String::is_empty) {
            lines.remove(0);
        }
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        // Return the processed comment if it's not empty.
        if lines.is_empty() {
            None
        } else {
            Some(lines.join("\n"))
        }
    }
}

/// Post-processes full bindings to refine the output.
pub(super) fn post_process_bindings(source: &str) -> String {
    // Wrap likely C++ identifiers in backticks inside doc comments.
    // Adjust this regex to avoid touching words already in backticks or URLs.
    let doc_ident_re =
        Regex::new(r"\b([A-Z][a-zA-Z0-9]*_[a-zA-Z0-9_]+|k_[a-zA-Z0-9_]+|m_[a-zA-Z0-9_]+)\b")
            .expect("regex");

    // Match top-level public items to insert missing doc comments.
    let pub_item_re =
        Regex::new(r"^(\s*)pub\s+(struct|enum|union|type|const|fn|static)\b").expect("regex");

    let mut out = String::with_capacity(source.len());
    let mut prev_was_doc_or_attr = false;

    for line in source.lines() {
        let trimmed = line.trim_start();

        if trimmed.starts_with("///") || trimmed.starts_with("//!") {
            let fixed =
                doc_ident_re.replace_all(line, |caps: &regex::Captures| format!("`{}`", &caps[1]));
            out.push_str(&fixed);
            out.push('\n');
            prev_was_doc_or_attr = true;
            continue;
        }

        if trimmed.starts_with("#[doc =") {
            out.push_str(&line.replace("float[4]", "`float[4]`").replace(
                "double[vr::k_unMaxDistortionFunctionParameters]",
                "`double[vr::k_unMaxDistortionFunctionParameters]`",
            ));
            out.push('\n');
            prev_was_doc_or_attr = true;
            continue;
        }

        if trimmed.starts_with("#[") {
            // Keep attributes attached to the item below them.
            out.push_str(line);
            out.push('\n');
            continue;
        }

        if let Some(caps) = pub_item_re.captures(line)
            && !prev_was_doc_or_attr
        {
            use std::fmt::Write as _;
            let indent = &caps[1];
            let _ = writeln!(
                out,
                "{indent}/// Original header provides no documentation for this item."
            );
        }

        out.push_str(line);
        out.push('\n');
        prev_was_doc_or_attr = false;
    }

    out
}
