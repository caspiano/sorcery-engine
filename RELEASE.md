# GitHub releases

After the checks below, run **Actions → Release → Run workflow** on
`main` and enter a version such as `v0.2.0` or `v0.2.0-rc.1`. The workflow
creates the tag at the tip of `main`. Pushing a version tag yourself also
triggers publication. Tags with a suffix become GitHub prereleases.

The workflow groups commits since the previous version tag, appends GitHub's
generated release notes, and commits the grouped changes to
[CHANGELOG.md](CHANGELOG.md) on `main`. Allow the workflow to finish before
starting another release. Retry with the same tag to fill in a missing
release or changelog entry. Existing release notes are preserved.

## Before a release

Review changes to the [catalogue](cards/catalogue.json) and the generated
Rust tables before sharing a build. The engine contains the input data and
[compiler](codegen/README.md) needed to reproduce those tables.

Publication to the crates.io registry is disabled.

Run `./verification/release.sh` from the Git checkout to check **HEAD**.
Uncommitted changes are excluded. The script unpacks a Git archive in a
temporary directory, checks file types and common personal data markers,
then runs the [compiler checks](codegen/README.md), including rejection of invalid declarations,
synthetic composition tests,
README examples, replay tests and Lean comparisons with a fresh Cargo target
directory. The evidence checker runs the replay-enabled
suite and requires a passing result for each registered engine scenario.
It rejects missing, partial or failing engine rules in the
[Codex review](spec/codex.md) and verifies exceptions against their
independent publisher sources and tests. It also checks the compiled catalogue, clause sources and official decision links.
The release script verifies the telemetry header against the
commit, checks the offered actions and resulting phases across all three
opening transitions, and compares two independent runs byte for byte. Temporary data is removed
on exit. Set `CARGO_NET_OFFLINE=true` to use cached Rust dependencies.

Review the archive contents manually as well. The scan cannot identify all
personal information, establish provenance or confirm distribution rights.

For a smaller temporary build, run
`CARGO_PROFILE_DEV_OPT_LEVEL=s CARGO_PROFILE_DEV_STRIP=symbols ./verification/release.sh`.
This retains development assertions and trades compilation time for disk space.
