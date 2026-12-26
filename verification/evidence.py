"""Check the standalone clause index. --run also requires passing Rust scenarios."""
import argparse
import csv
import hashlib
import re
import subprocess
from pathlib import Path

from decisions import check_decisions
from official import load_rulings

ROOT = Path(__file__).resolve().parents[1]


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def table(name):
    with (ROOT / "spec" / name).open() as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def check_sources(rows, root=ROOT):
    """Validate every handler against the same bytes used for its source digest."""
    groups = {}
    for row in rows:
        if row["route"] in {"Native", "Program"}:
            path = (root / row["source"]).resolve()
            require(path.is_relative_to(ROOT / "src"), f"Invalid engine path {path}")
            groups.setdefault(path, []).append(row)

    errors = []
    for path, clauses in sorted(groups.items()):
        name = path.relative_to(ROOT)
        if not path.is_file():
            errors.append(f"Missing source {name} ({len(clauses)} clauses)")
            continue
        data = path.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        text = data.decode()
        stale = [row for row in clauses if row["source_sha256"] != digest]
        if stale:
            errors.append(f"Review changed source {name} ({len(stale)} clauses)")
        for row in clauses:
            handler = row["handler"]
            if not handler or handler == "-" or handler not in text:
                key = (row["card"], row["hook"], row["ordinal"])
                errors.append(f"Missing handler {key} in {name}: {handler!r}")
    require(not errors, "\n".join(errors))


def cargo(*args, stderr=subprocess.STDOUT):
    return subprocess.run(["cargo", *args], cwd=ROOT, stdout=subprocess.PIPE,
                          stderr=stderr, text=True)


def library_case(path):
    module, _, test = path.rpartition("::")
    module = module.replace("::", "/").removesuffix("/tests")
    return f"core/{module}::{test}"


def passing(log):
    suite = None
    for line in log.splitlines():
        header = line.lstrip()
        if header.startswith("Running "):
            path = header.split()[1]
            if path.startswith("tests/"):
                suite = Path(path).stem
            elif header.startswith("Running unittests src/lib.rs "):
                suite = "core/"
            else:
                suite = None
        elif header.startswith("Doc-tests "):
            suite = None
        match = re.fullmatch(r"test ([\w:]+) \.\.\. ok", line)
        if match and suite:
            yield library_case(match[1]) if suite == "core/" else f"{suite}::{match[1]}"


PROGRAM_COLUMNS = {
    "Cast": "cast", "Genesis": "genesis", "Deathrite": "deathrite",
    "StartTrigger": "start", "EndOfTurn": "end",
}


def check_program(row, card):
    key = (row["card"], row["hook"], row["ordinal"])
    hook = row["hook"]
    if row["source"] == "src/ecs/program.rs":
        # The replay-enabled Rust test checks the private cast instruction table.
        require(hook == "Cast", f"Invalid typed cast hook {key}")
    elif hook == "Static":
        require(any(int(card[k]) for k in ("static_mana", "aura_mana", "static_power")),
                f"Empty static program {key}")
    else:
        column = PROGRAM_COLUMNS.get(hook)
        require(column is not None, f"Unknown program hook {key}")
        require(card[column] not in ("", "[]"), f"Empty compiled program {key}")
        require(column not in card["hooks"].split(","), f"Native hook shadows program {key}")


def check(cards, rows, cases):
    check_sources(rows)
    base = set((ROOT / "tests/base-cards.txt").read_text().splitlines())
    routed = set()
    identities = set()
    external = set()
    for row in rows:
        key = (row["card"], row["hook"], row["ordinal"])
        require(key not in identities, f"Duplicate clause {key}")
        identities.add(key)
        routed.add(row["card"])
        if row["route"] == "Inert":
            require(row["card"] in {"Grey Wolves", "Relentless Crowd", "Duplicator", "Pathfinder"},
                    f"Unreviewed builder exception {key}")
            continue
        require(row["route"] in {"Native", "Program"}, f"Unknown route {key}")
        if row["route"] == "Program":
            require(row["card"] in cards, f"Unknown program card {key}")
            check_program(row, cards[row["card"]])
        for case in row["scenarios"].split(","):
            require(case in cases, f"Missing engine scenario {case} for {key}")
        if row["external_scenarios"]:
            external.update(row["external_scenarios"].split(","))
    require(not base & routed, f"Base cards also routed: {base & routed}")
    require(set(cards) == routed | base, f"Catalogue mismatch: {set(cards) ^ (routed | base)}")
    print(f"{len(cards)} cards, {len(rows)} clauses, {len(base)} base cards, "
          f"{len(cases)} registered scenarios. {len(external)} external cases excluded.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true", help="run and reconcile all Rust tests")
    args = parser.parse_args()
    inventory = cargo("run", "--quiet", "--locked", "--example", "ecs_inventory", stderr=None)
    require(inventory.returncode == 0, "Could not build catalogue")
    rows = list(csv.DictReader(inventory.stdout.splitlines(), delimiter="\t"))
    cards = {row["name"]: row for row in rows}
    require(len(cards) == len(rows), "Duplicate catalogue name")
    check_decisions(ROOT, cards, table("actions.tsv"))
    registered = table("cases.tsv")
    cases = {f"{r['suite']}::{r['test']}" for r in registered}
    require(len(cases) == len(registered), "Duplicate scenario")
    clauses = table("clauses.tsv")
    check(cards, clauses, cases)
    print(f"{len(load_rulings(clauses))} official decisions linked to registered scenarios.")
    if args.run:
        result = cargo("test", "--locked", "--features", "ecs-replay", "--no-fail-fast")
        require(result.returncode == 0, result.stdout)
        passed = set(passing(result.stdout))
        require("core/ecs/program::cast_handlers_match_the_standalone_index" in passed,
                "Missing compiled cast handler comparison")
        missing = cases - passed
        require(not missing, f"Scenarios without passing results: {sorted(missing)}")
        print("All registered scenarios passed.")


if __name__ == "__main__":
    main()
