//! Automated design-system boundary and token-parity checks (`docs/design.md`).
//!
//! Enforces that:
//! 1. Feature code outside `crates/app/src/ui/` never bypasses `ui` controls to
//!    read `theme()`, call `tokens::`, construct `nsh_base::` widgets, or hardcode
//!    pixel dimensions, hex/rgb/oklch colors, radii, or font weights.
//! 2. Every numeric and color token key read in `crates/app/src/ui/tokens.rs`
//!    exists in root `theme.json` (in both `light` and `dark` maps for colors).

use std::fs;
use std::path::{Path, PathBuf};

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).expect("reads source directory");
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// Strips line comments (`// ...`) outside double-quoted string literals so URLs
/// such as `"https://..."` inside strings are preserved.
fn strip_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_string = true;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn contains_ident_prefix(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(offset) = haystack[start..].find(needle) {
        let idx = start + offset;
        let boundary_ok = idx == 0 || {
            let prev = haystack.as_bytes()[idx - 1];
            !(prev.is_ascii_alphanumeric() || prev == b'_')
        };
        if boundary_ok {
            return true;
        }
        start = idx + needle.len();
    }
    false
}

fn contains_hex_color_literal(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 4 < bytes.len() {
        if bytes[i] == b'"' && bytes[i + 1] == b'#' {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
                j += 1;
            }
            let len = j - (i + 2);
            if j < bytes.len() && bytes[j] == b'"' && matches!(len, 3 | 4 | 6 | 8) {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn no_design_system_leaks_outside_ui() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest_dir.join("src");
    let ui_dir = src_dir.join("ui");
    let main_rs = src_dir.join("main.rs");

    let mut files = Vec::new();
    collect_rs_files(&src_dir, &mut files);
    files.sort();

    let forbidden_methods = [
        "theme()",
        "tokens::",
        ".rounded(",
        ".text_color(",
        ".bg(",
        ".border_color(",
        ".outline_color(",
        "FontWeight::",
    ];
    let forbidden_idents = ["px(", "rgb(", "rgba(", "oklch("];

    let mut violations = Vec::new();

    for path in files {
        if path.starts_with(&ui_dir) {
            continue;
        }
        let is_main = path == main_rs;
        let rel = path.strip_prefix(manifest_dir).unwrap_or(&path);
        let content = fs::read_to_string(&path).expect("reads rust source file");

        for (idx, raw_line) in content.lines().enumerate() {
            let code = strip_line_comment(raw_line);
            if code.trim().is_empty() {
                continue;
            }
            let line_no = idx + 1;

            if !is_main && code.contains("nsh_base::") {
                violations.push(format!(
                    "{}:{line_no}: forbidden `nsh_base::` outside `src/ui/` -> {}",
                    rel.display(),
                    code.trim()
                ));
            }
            for pat in forbidden_methods {
                if code.contains(pat) {
                    violations.push(format!(
                        "{}:{line_no}: forbidden `{pat}` outside `src/ui/` -> {}",
                        rel.display(),
                        code.trim()
                    ));
                }
            }
            for pat in forbidden_idents {
                if contains_ident_prefix(code, pat) {
                    violations.push(format!(
                        "{}:{line_no}: forbidden `{pat}` outside `src/ui/` -> {}",
                        rel.display(),
                        code.trim()
                    ));
                }
            }
            if contains_hex_color_literal(code) {
                violations.push(format!(
                    "{}:{line_no}: forbidden hex color literal outside `src/ui/` -> {}",
                    rel.display(),
                    code.trim()
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Design-system boundary violations found (see docs/design.md §主题 token / §控件清单):\n{}",
        violations.join("\n")
    );
}

fn extract_quoted_arg_after(src: &str, pattern: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut rest = src;
    while let Some(pos) = rest.find(pattern) {
        rest = &rest[pos + pattern.len()..];
        if let Some(end) = rest.find('"') {
            keys.push(rest[..end].to_owned());
            rest = &rest[end + 1..];
        } else {
            break;
        }
    }
    keys
}

#[test]
fn every_token_key_exists_in_theme_json() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let theme_path = manifest_dir.join("../../theme.json");
    let tokens_path = manifest_dir.join("src/ui/tokens.rs");

    let theme_raw = fs::read_to_string(&theme_path).expect("reads theme.json");
    let theme_json: serde_json::Value =
        serde_json::from_str(&theme_raw).expect("parses theme.json");
    let css_vars = theme_json
        .get("cssVars")
        .and_then(|v| v.as_object())
        .expect("theme.json has cssVars object");
    let theme_vars = css_vars
        .get("theme")
        .and_then(|v| v.as_object())
        .expect("theme.json has cssVars.theme");
    let light_vars = css_vars
        .get("light")
        .and_then(|v| v.as_object())
        .expect("theme.json has cssVars.light");
    let dark_vars = css_vars
        .get("dark")
        .and_then(|v| v.as_object())
        .expect("theme.json has cssVars.dark");

    let tokens_src = fs::read_to_string(&tokens_path).expect("reads src/ui/tokens.rs");
    let number_keys = extract_quoted_arg_after(&tokens_src, "number(\"");
    let color_keys = extract_quoted_arg_after(&tokens_src, ".color(\"");

    assert!(
        !number_keys.is_empty(),
        "expected numeric token lookups in ui/tokens.rs"
    );
    assert!(
        !color_keys.is_empty(),
        "expected color token lookups in ui/tokens.rs"
    );

    let mut missing = Vec::new();
    for key in number_keys {
        if !theme_vars.contains_key(&key) {
            missing.push(format!("cssVars.theme missing numeric token `{key}`"));
        }
    }
    for key in color_keys {
        if !light_vars.contains_key(&key) {
            missing.push(format!("cssVars.light missing color token `{key}`"));
        }
        if !dark_vars.contains_key(&key) {
            missing.push(format!("cssVars.dark missing color token `{key}`"));
        }
    }

    assert!(
        missing.is_empty(),
        "theme.json is missing token keys referenced by crates/app/src/ui/tokens.rs (see docs/design.md):\n{}",
        missing.join("\n")
    );
}
