//! Review the files of an extracted release archive in the current directory.
use crate::files::{sha256, walk};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use std::{fs, path::Path, sync::LazyLock};

const FILES: &[&str] = &[
    ".cargo/config.toml",
    ".github/workflows/ci.yml",
    ".github/workflows/release.yml",
    ".gitignore",
    "CHANGELOG.md",
    "Cargo.lock",
    "Cargo.toml",
    "LICENSE",
    "NOTICE",
    "README.md",
    "RELEASE.md",
    "bindings/wasm/check.sh",
    "cards/catalogue.json",
    "cards/printed.rs",
    "codegen/tests/composition.sh",
    "examples/cloudflare-do/config.mjs",
    "examples/cloudflare-do/smoke.mjs",
    "examples/game/.gitignore",
    "examples/game/fonts/cinzel-OFL.txt",
    "examples/game/fonts/enriqueta-OFL.txt",
    "examples/game/fonts/fantaisie-artistique-OFL.txt",
    "examples/game/lab.html",
    "examples/game/spectator.html",
    "examples/game/theme.css",
    "llms.txt",
    "verification/.gitignore",
    "verification/lean-toolchain",
];

/// The extensions allowed anywhere below each top-level directory.
const TYPES: &[(&str, &[&str])] = &[
    ("benches", &["rs"]),
    ("bindings", &["rs", "toml", "lock", "html", "ts"]),
    ("codegen", &["rs", "md"]),
    ("docs", &["md"]),
    ("examples", &["rs", "md", "ts", "json", "toml", "lock"]),
    ("spec", &["md", "tsv", "json"]),
    ("src", &["rs"]),
    ("tests", &["rs", "txt"]),
    ("verification", &["lean", "md", "sh", "json", "txt", "toml"]),
    ("xtask", &["rs", "toml", "lock"]),
];

const FONTS: &[(&str, &str)] = &[
    (
        "examples/game/fonts/cinzel.woff2",
        "431825c121910546b354931857abcb97935ce85b4e919d5c0bd0bae274d5d045",
    ),
    (
        "examples/game/fonts/enriqueta-400.woff2",
        "3a92ff8bbb00f3829fc1be19a9a430657c4dcd5c73b374447696cbce2959f637",
    ),
    (
        "examples/game/fonts/enriqueta-700.woff2",
        "920a2e4269d5e7fdce76348fe7c819b57034bfac5b04e596a872b585823b1702",
    ),
    (
        "examples/game/fonts/fantaisie-artistique.ttf",
        "59339564e6efe55b0403fc14744d0f6a5a31478c87e28dcf67ce27a1494b7f95",
    ),
];

const EXCLUDED: [&str; 5] = [".git", "target", ".lake", "vendor", "node_modules"];

fn check(root: &Path, path: &Path) -> Result<()> {
    static PERSONAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"/(?:Users|home)/[^/\s]+/|[\w.+-]+@[\w.-]+\.[A-Za-z]{2,}\b|-----BEGIN [A-Z ]*PRIVATE KEY-----",
        )
        .unwrap()
    });
    let name = path
        .to_str()
        .context("Review an archive path that is not text")?;
    let data = fs::read(root.join(path)).with_context(|| format!("Could not read {name}"))?;
    if let Some((_, digest)) = FONTS.iter().find(|(font, _)| *font == name) {
        ensure!(sha256(data) == *digest, "Review changed font {name}");
        return Ok(());
    }
    let directory = name.split('/').next().unwrap_or_default();
    let extension = path.extension().and_then(|extension| extension.to_str());
    let expected = TYPES
        .iter()
        .find(|(known, _)| *known == directory)
        .is_some_and(|(_, types)| extension.is_some_and(|extension| types.contains(&extension)));
    ensure!(
        expected || FILES.contains(&name),
        "Review archive file {name}"
    );
    let mut text = String::from_utf8(data).with_context(|| format!("Review encoding of {name}"))?;
    if name == "examples/game/fonts/enriqueta-OFL.txt" {
        // The licence credits its author. Split the address so that this file passes too.
        text = text.replace(concat!("info", "@fontfuror.com"), "");
    }
    ensure!(
        !text.contains('\0') && !PERSONAL.is_match(&text),
        "Review archive contents in {name}"
    );
    Ok(())
}

/// Returns the number of files, or every path that needs a review.
fn check_all(root: &Path) -> Result<usize> {
    let mut files = 0;
    let mut errors = Vec::new();
    for path in walk(root)? {
        let name = path.strip_prefix(root)?;
        let excluded = name
            .iter()
            .any(|part| EXCLUDED.iter().any(|excluded| part == *excluded));
        if excluded || path.is_symlink() {
            errors.push(format!("Unexpected archive path {}", name.display()));
        } else if !path.is_dir() {
            files += 1;
            errors.extend(check(root, name).err().map(|error| error.to_string()));
        }
    }
    if !errors.is_empty() {
        bail!("{}", errors.join("\n"));
    }
    Ok(files)
}

pub fn run() -> Result<()> {
    let revision = std::env::var("SORCERY_REVISION").context("Set SORCERY_REVISION")?;
    let files = check_all(Path::new("."))?;
    println!("Checked {files} files at {revision}");
    Ok(())
}

#[test]
fn unexpected_paths_and_personal_details_need_a_review() {
    let archive = tempfile::tempdir().unwrap();
    let root = archive.path();
    let add = |name: &str, text: &str| {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    add("src/lib.rs", "fn main() {}");
    add(".cargo/config.toml", "[alias]");
    assert_eq!(check_all(root).unwrap(), 2);
    add("src/tool.py", "");
    add("extra.md", "");
    add("src/target/lib.rs", "");
    add("docs/home.md", concat!("/home", "/someone/engine"));
    add("docs/mail.md", concat!("someone", "@example.com"));
    add("docs/null.md", "a\0b");
    add("examples/game/fonts/cinzel.woff2", "changed");
    std::os::unix::fs::symlink("../README.md", root.join("docs/link.md")).unwrap();
    let error = check_all(root).unwrap_err().to_string();
    let errors: Vec<_> = error.lines().collect();
    assert_eq!(
        errors,
        [
            "Review archive contents in docs/home.md",
            "Unexpected archive path docs/link.md",
            "Review archive contents in docs/mail.md",
            "Review archive contents in docs/null.md",
            "Review changed font examples/game/fonts/cinzel.woff2",
            "Review archive file extra.md",
            "Unexpected archive path src/target",
            "Unexpected archive path src/target/lib.rs",
            "Review archive file src/tool.py",
        ]
    );
}
