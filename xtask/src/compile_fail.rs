//! Compile invalid declarations against the real, offline code generator.
use crate::{
    files::{ROOT, read, write},
    process::combined,
};
use anyhow::{Result, ensure};
use std::{path::Path, process::Command};

/// A declaration file, its original text, the mistake and the expected diagnostic.
/// Keep a single intentional mistake per build. The matched diagnostic guards
/// against unrelated build failures accidentally satisfying a negative case.
const CASES: &[[&str; 4]] = &[
    [
        "site",
        "Here.lure_adjacent(Minion).once_on_your_turn()",
        "Here.pull_adjacent(Minion).once_on_your_turn()",
        "no method named `pull_adjacent`",
    ],
    [
        "magic",
        "target(WaterSite).pull_adjacent(AbovegroundUnit)",
        "target(Target::Unit).pull_adjacent(AbovegroundUnit)",
        "expected `PullSite`, found `Target`",
    ],
    [
        "magic",
        "target(WaterSite).pull_adjacent(AbovegroundUnit)",
        "target(WaterSite).pull_adjacent(WaterSite)",
        "expected `PullSubject`, found `PullSite`",
    ],
    [
        "magic",
        "instruction.untargeted() => FullyHealBothAvatars",
        "instruction.target(Target::None) => FullyHealBothAvatars",
        "target requires a subject",
    ],
    [
        "magic",
        "instruction.choose(Target::MortalMinion)",
        "instruction.target(Target::MortalMinion)",
        "the card never says target",
    ],
    [
        "magic",
        "spell().look(YourSpellbook, 7)",
        "spell().look(YourHand, 7)",
        "expected `YourSpellbook`, found `YourHand`",
    ],
    [
        "magic",
        "ally.may_step();",
        "unbound_ally.may_step();",
        "cannot find value `unbound_ally`",
    ],
    [
        "magic",
        "instruction.untargeted() => FullyHealBothAvatars",
        "instruction.untargeted().target(Target::Unit) => FullyHealBothAvatars",
        "no method named `target`",
    ],
    [
        "minion",
        "aim: paragraph => Tap.projectile(4);",
        "aim: paragraph => Tap.projectile(4); aim: paragraph => Tap.projectile(5);",
        "the name `aim` is defined multiple times",
    ],
    [
        "minion",
        "aim: paragraph => Tap.projectile(4);",
        "aim: second_sentence => Tap.projectile(4);",
        "missing sentence boundary",
    ],
];

fn check(engine: &Path) -> Result<(String, bool)> {
    let mut command = Command::new("cargo");
    command
        .args(["check", "--locked", "--offline", "--example", "codegen"])
        .current_dir(engine)
        .env("CARGO_TARGET_DIR", engine.join("target"))
        .env("CARGO_INCREMENTAL", "0")
        .env("CARGO_PROFILE_DEV_DEBUG", "0");
    combined(command)
}

pub fn run() -> Result<()> {
    let work = tempfile::tempdir()?;
    let engine = work.path();
    let copied = Command::new("cp")
        .arg("-R")
        .args([
            "src",
            "benches",
            "codegen",
            "examples",
            "cards",
            "spec",
            "Cargo.toml",
            "Cargo.lock",
        ])
        .arg(engine)
        .current_dir(&*ROOT)
        .status()?;
    ensure!(copied.success(), "Could not copy the engine");
    let (output, succeeded) = check(engine)?;
    ensure!(succeeded, "{output}");
    for [kind, original, invalid, diagnostic] in CASES {
        let path = engine.join(format!("codegen/dsl/cards/{kind}.rs"));
        let source = read(&path)?;
        ensure!(
            source.matches(original).count() == 1,
            "stale compile-fail fixture: {original}"
        );
        write(&path, source.replace(original, invalid))?;
        let (output, succeeded) = check(engine)?;
        write(&path, source)?;
        ensure!(
            !succeeded && output.contains(diagnostic),
            "expected {diagnostic} for {invalid}\n{output}"
        );
        println!("rejected {invalid}");
    }
    Ok(())
}
