//! Child processes whose output the checks read.
use anyhow::{Context, Result};
use std::{
    io::{Read, pipe},
    process::Command,
};

/// Standard output and error in the order they were written, and whether the command succeeded.
/// Cargo names each suite on one stream and the suite prints its results on the other.
pub fn combined(mut command: Command) -> Result<(String, bool)> {
    let (mut reader, writer) = pipe()?;
    command.stdout(writer.try_clone()?).stderr(writer);
    let mut child = command
        .spawn()
        .with_context(|| format!("Could not start {command:?}"))?;
    drop(command); // The pipe stays open until this copy of the writer closes.
    let mut output = Vec::new();
    reader.read_to_end(&mut output)?;
    let status = child.wait()?;
    Ok((
        String::from_utf8_lossy(&output).into_owned(),
        status.success(),
    ))
}

/// Standard output alone. Errors go to the terminal.
pub fn stdout(command: &mut Command) -> Result<(String, bool)> {
    let output = command
        .stderr(std::process::Stdio::inherit())
        .output()
        .with_context(|| format!("Could not start {command:?}"))?;
    Ok((String::from_utf8(output.stdout)?, output.status.success()))
}
