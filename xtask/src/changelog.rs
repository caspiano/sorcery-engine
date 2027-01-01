//! Write the release notes for a tag and prepend them to CHANGELOG.md.
use crate::{
    files::{ROOT, read, write},
    process::stdout,
};
use anyhow::{Context, Result, ensure};
use regex::Regex;
use std::process::Command;

const REPO: &str = "https://github.com/caspiano/sorcery-engine";
const HEADER: &str = "# Changelog\n";

fn git(args: &[&str]) -> Result<String> {
    let (output, succeeded) = stdout(Command::new("git").args(args).current_dir(&*ROOT))?;
    ensure!(succeeded, "git {} failed", args[0]);
    Ok(output.trim().to_owned())
}

/// Group `hash subject` lines under a heading for each kind of commit.
fn notes(log: &str) -> Result<String> {
    let mut groups =
        ["Features", "Fixes", "Performance", "Other changes"].map(|name| (name, vec![]));
    for line in log.lines() {
        let (sha, subject) = line.split_once(' ').context("Unexpected git log line")?;
        if subject.starts_with("docs: update changelog for v") {
            continue;
        }
        let group = match subject.split(['(', '!', ':']).next() {
            Some("feat") => 0,
            Some("fix") => 1,
            Some("perf") => 2,
            _ => 3,
        };
        groups[group]
            .1
            .push(format!("- {subject} ([{sha}]({REPO}/commit/{sha}))"));
    }
    let groups: Vec<_> = groups
        .iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(name, items)| format!("### {name}\n\n{}", items.join("\n")))
        .collect();
    Ok(if groups.is_empty() {
        "No new commits since the previous tag.".to_owned()
    } else {
        groups.join("\n\n")
    })
}

/// The changelog with this release on top, or `None` if it already has an entry.
fn prepend(current: &str, title: &str, date: &str, notes: &str) -> Result<Option<String>> {
    let history = current
        .strip_prefix(HEADER)
        .context("Unexpected changelog header")?
        .trim_start();
    if current.contains(title) {
        return Ok(None);
    }
    let text = format!("{HEADER}\n{title} — {date}\n\n{notes}\n\n{history}");
    Ok(Some(text.trim_end().to_owned() + "\n"))
}

pub fn run(tag: &str) -> Result<()> {
    let version = Regex::new(r"^v[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?$")?;
    ensure!(
        version.is_match(tag),
        "Expected vMAJOR.MINOR.PATCH with an optional prerelease suffix"
    );
    let previous = git(&[
        "describe",
        "--tags",
        "--abbrev=0",
        "--match",
        "v[0-9]*",
        "--exclude",
        tag,
        "--always",
        tag,
    ])?;
    let revision = if previous.starts_with('v') {
        format!("{previous}..{tag}")
    } else {
        tag.to_owned()
    };
    let notes = notes(&git(&["log", "--no-merges", "--format=%h %s", &revision])?)?;
    let date = git(&["log", "-1", "--format=%cs", tag])?;
    let title = format!("## [{tag}]({REPO}/releases/tag/{tag})");
    let path = ROOT.join("CHANGELOG.md");
    let current = if path.exists() {
        read(&path)?
    } else {
        HEADER.to_owned()
    };
    if let Some(text) = prepend(&current, &title, &date, &notes)? {
        write(&path, text)?;
    }
    println!("{notes}");
    Ok(())
}

#[test]
fn notes_group_commits_and_a_release_is_recorded_once() {
    let log =
        "a1 chore: tidy\nb2 feat(cards)!: add\nc3 docs: update changelog for v1.0.0\nd4 fix: mend";
    let notes = notes(log).unwrap();
    let headings: Vec<_> = notes.lines().filter(|line| line.starts_with('#')).collect();
    assert_eq!(headings, ["### Features", "### Fixes", "### Other changes"]);
    assert!(!notes.contains("c3"));
    let first = prepend(HEADER, "## [v1]", "2026-01-01", &notes)
        .unwrap()
        .unwrap();
    let second = prepend(&first, "## [v2]", "2026-02-01", "None.")
        .unwrap()
        .unwrap();
    assert!(
        second
            .starts_with("# Changelog\n\n## [v2] — 2026-02-01\n\nNone.\n\n## [v1] — 2026-01-01\n")
    );
    assert!(
        prepend(&second, "## [v1]", "2026-03-01", "")
            .unwrap()
            .is_none()
    );
    prepend("Notes", "## [v1]", "", "").unwrap_err();
}
