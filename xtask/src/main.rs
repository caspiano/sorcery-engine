//! Repository checks and release tasks. Run `cargo xtask` from the repository root.
mod archive;
mod changelog;
mod codex;
mod compile_fail;
mod composition;
mod decisions;
mod evidence;
mod faqs;
mod files;
mod official;
mod process;
mod tables;
mod telemetry;

use anyhow::{Result, bail};

const USAGE: &str = "Usage: cargo xtask COMMAND

  evidence [OPTIONS]            check the clause index, rulings, Codex and FAQ evidence
    --run                       run and reconcile all Rust tests
    --run-codex                 run scenarios linked to Codex blocks
    --run-issue-1               run the issue 1 and fork regression scenarios
    --codex-gaps                list unlinked publisher blocks
    --require-codex             fail on any unlinked block
    --faq-gaps                  list card FAQs that still need a review or a fix
    --engine-gaps               list unresolved rule blocks and explicit publisher overrides
    --require-engine            fail on a partial, failing or untested rule block
  codex HTML OUTPUT [--review]  index a saved Codex page, or export its blocks for review
  faqs HTML [--accessed DATE] [--write PATH]
                                compare spec/faqs.tsv with a saved publisher card page
  compile-fail                  check that the code generator rejects invalid declarations
  changelog TAG                 print release notes and add them to CHANGELOG.md
  compose-cards INPUT           write the synthetic cards for codegen/tests/composition.sh
  check-archive                 review the files of an extracted release archive
  check-telemetry LOG           check the transitions of the opening telemetry";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["evidence", options @ ..] => evidence::run(options),
        ["codex", options @ ..] => codex::run(options),
        ["faqs", options @ ..] => faqs::run(options),
        ["compile-fail"] => compile_fail::run(),
        ["changelog", tag] => changelog::run(tag),
        ["compose-cards", input] => composition::run(input.as_ref()),
        ["check-archive"] => archive::run(),
        ["check-telemetry", log] => telemetry::run(log.as_ref()),
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => bail!("Unknown command or arguments\n\n{USAGE}"),
    }
}
