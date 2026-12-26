# Before public distribution

Review changes to the [catalogue](cards/catalogue.json) and the generated
Rust tables before sharing a build. The engine contains the input data and
[compiler](codegen/README.md) needed to reproduce those tables. The application
maintains a separate card-text review ledger.

No remote or publication workflow is required. The engine disables registry
publication. The development application consumes this sibling checkout.

Run `./verification/release.sh` from the Git checkout to check **HEAD**.
Uncommitted changes are excluded. The script unpacks a Git archive in a
temporary directory, checks file types and common personal data markers,
then runs the [compiler checks](codegen/README.md), synthetic composition tests,
README examples, replay tests and Lean comparisons with a fresh Cargo target
directory. The evidence checker runs the replay-enabled
suite and requires a passing result for each registered engine scenario.
It also checks the compiled catalogue, clause sources and official decision links.
The release script verifies the telemetry header against the
commit, checks the offered actions and resulting phases across all three
opening transitions, and compares two independent runs byte for byte. Temporary data is removed
on exit. Set `CARGO_NET_OFFLINE=true` to use cached Rust dependencies.

Review the archive contents manually as well. The scan cannot identify all
personal information, establish provenance or confirm distribution rights.

For a smaller temporary build, run
`CARGO_PROFILE_DEV_OPT_LEVEL=s CARGO_PROFILE_DEV_STRIP=symbols ./verification/release.sh`.
This retains development assertions and trades compilation time for disk space.
