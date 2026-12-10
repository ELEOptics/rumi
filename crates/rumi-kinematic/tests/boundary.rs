//! The roadmap row's exit criterion: the crate links no solver crate and names no optics type.
//!
//! oracle: spec roadmap row `kinematic`, Exit ("the crate names no optics type and links no solver crate")

use std::fs;
use std::path::{Path, PathBuf};

/// Words no public name of this crate may contain (ADR-0014: rumi knows no optics).
const OPTICS_WORDS: [&str; 6] = ["lens", "mirror", "optic", "zernike", "wavefront", "ray"];

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The keys of the manifest's `[dependencies]` table.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut inside = false;
    let mut keys = Vec::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[dependencies]";
        } else if inside && !line.is_empty() && !line.starts_with('#') {
            let key = line.split('=').next().unwrap_or("").trim();
            keys.push(key.split('.').next().unwrap_or("").to_string());
        }
    }
    keys
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The leading identifier of `text`, if it starts with one.
fn identifier(text: &str) -> Option<&str> {
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    (end > 0).then(|| &text[..end])
}

/// Every public name a source file declares: `pub` items, `pub` fields, and the variants of a `pub enum`.
fn public_names(source: &str) -> Vec<String> {
    const KINDS: [&str; 9] = [
        "fn", "struct", "enum", "const", "static", "type", "trait", "mod", "use",
    ];
    let mut names = Vec::new();
    // brace depth inside the `pub enum` being read, if any
    let mut variants: Option<i32> = None;
    for line in source.lines() {
        let code = line.split("//").next().unwrap_or("").trim();
        if let Some(depth) = variants.as_mut() {
            if *depth == 1
                && let Some(name) = identifier(code)
            {
                names.push(name.to_string());
            }
            *depth += code.matches('{').count() as i32 - code.matches('}').count() as i32;
            if *depth <= 0 {
                variants = None;
            }
            continue;
        }
        let Some(rest) = code.strip_prefix("pub ") else {
            continue;
        };
        let mut words = rest.split_whitespace();
        let first = words.next().unwrap_or("");
        if KINDS.contains(&first) {
            let name = words.next().unwrap_or("");
            names.push(identifier(name).unwrap_or(name).to_string());
            if first == "enum" && code.ends_with('{') {
                variants = Some(1);
            }
        } else if let Some(field) = identifier(first) {
            // `pub field: Type`
            names.push(field.to_string());
        }
    }
    names
}

#[test]
fn the_crate_links_rumi_core_only() {
    let manifest = fs::read_to_string(crate_dir().join("Cargo.toml")).unwrap();
    assert_eq!(dependencies(&manifest), ["rumi-core"]);
}

#[test]
fn no_public_name_is_an_optics_word() {
    let mut files = Vec::new();
    sources(&crate_dir().join("src"), &mut files);
    assert!(!files.is_empty());
    let mut seen = 0;
    for file in files {
        for name in public_names(&fs::read_to_string(&file).unwrap()) {
            seen += 1;
            let lower = name.to_lowercase();
            for word in OPTICS_WORDS {
                assert!(
                    !lower.contains(word),
                    "{}: public name `{name}` contains `{word}`",
                    file.display()
                );
            }
        }
    }
    // the scan reads something: the crate has public items
    assert!(seen > 0, "no public name found under src/");
}

#[test]
fn the_scan_sees_items_fields_and_variants() {
    let names = public_names(
        "pub struct Part {\n    pub mass: Mass,\n}\npub enum Kind {\n    Contact,\n    Clearance { gap: Length },\n}\npub fn solve() {}\n// pub fn hidden() {}\n",
    );
    assert_eq!(
        names,
        ["Part", "mass", "Kind", "Contact", "Clearance", "solve"]
    );
}
