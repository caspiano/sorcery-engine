//! Check the transitions recorded by the opening telemetry example.
use crate::files::read;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::path::Path;

const EXPECTED: [(usize, &str, &str); 3] = [
    (0, "KeepHand", "Mulligan"),
    (1, "KeepHand", "Start"),
    (0, "AvatarPlaySite", "Main"),
];

fn check(log: &str, revision: &str) -> Result<()> {
    let lines: Vec<Value> = log
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    let (header, steps) = lines.split_first().context("Empty telemetry")?;
    ensure!(
        header["schema"] == "sorcery-opening-v1" && header["revision"] == revision,
        "Wrong telemetry schema or source revision"
    );
    ensure!(
        steps.len() == EXPECTED.len()
            && steps.iter().enumerate().all(|(index, step)| {
                step["step"].as_str() == Some(index.to_string().as_str())
                    && step["result"]["variant"] == "Advanced"
            }),
        "Unexpected opening transitions"
    );
    for (index, (step, (player, action, phase))) in steps.iter().zip(EXPECTED).enumerate() {
        ensure!(
            step["player"] == player
                && step["input"]["variant"] == action
                && step["snapshot"]["phase"]["variant"] == phase,
            "Wrong player, action or resulting phase at step {index}"
        );
        ensure!(
            step["offers_before"][player]
                .as_array()
                .is_some_and(|offers| offers.contains(&step["input"])),
            "Unadvertised opening action at step {index}"
        );
        ensure!(
            index == 0 || steps[index - 1]["offers"] == step["offers_before"],
            "Opening offer discontinuity at step {index}"
        );
        let viewers: Vec<_> = step["observations"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|view| &view["viewer"])
            .collect();
        ensure!(
            viewers == [0, 1],
            "Missing seat observation at step {index}"
        );
    }
    Ok(())
}

pub fn run(log: &Path) -> Result<()> {
    let revision = std::env::var("SORCERY_REVISION").context("Set SORCERY_REVISION")?;
    check(&read(log)?, &revision)?;
    println!("Verified deterministic opening telemetry");
    Ok(())
}
