"""Check the standalone clause index. --run also requires passing Rust scenarios."""
import argparse
import csv
import hashlib
import re
import subprocess
from pathlib import Path

from . import ROOT, table
from .codex import check_codex, check_review
from .faqs import check_faqs
from .decisions import check_decisions
from .official import load_rulings


def require(condition, message):
    if not condition:
        raise SystemExit(message)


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


def scenario_results(log):
    suite = None
    for line in log.splitlines():
        header = line.lstrip()
        if header.startswith("Running "):
            path = header.split()[1]
            if path.startswith("tests/"):
                source = Path(path)
                suite = source.stem
                if source.name == "main.rs" and source.parent != Path("tests"):
                    suite = source.parent.name
            elif header.startswith("Running unittests src/lib.rs "):
                suite = "core/"
            else:
                suite = None
        elif header.startswith("Doc-tests "):
            suite = None
        match = re.fullmatch(r"test ([\w:]+) \.\.\. (ok|ignored(?:, .*)?)", line)
        if match and suite:
            case = library_case(match[1]) if suite == "core/" else f"{suite}::{match[1]}"
            yield case, match[2] == "ok"


def passing(log):
    return (case for case, passed in scenario_results(log) if passed)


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


def codex_cases(links, rules):
    cases = set()
    for link in links:
        ref = link["evidence"]
        if ref in rules:
            cases.update(example[3] for example in rules[ref]["examples"])
        else:
            cases.add(ref)
    return cases


def check_codex_suites(cases, linked):
    """Every scenario in a Codex suite needs a path back to a reviewed block."""
    missing = sorted(case for case in cases if case.startswith("codex_") and case not in linked)
    require(not missing, f"Codex scenarios without evidence links: {missing}")


def issue_cases(rows, registered):
    """Keep the review of the fork reproducible even when tests move or change names."""
    selected = set()
    seen = set()
    for row in rows:
        item = row["item"]
        tests = row["scenarios"].split()
        require(item and item not in seen and row["scope"].strip() and tests
                and re.fullmatch("[a-f0-9]{7,40}", row["commit"]), f"Invalid issue 1 item {row}")
        require(set(tests) <= registered, f"Unregistered issue 1 scenario for {item}: {set(tests) - registered}")
        seen.add(item)
        selected.update(tests)
    return selected


def codex_targets(cases):
    # Cargo accepts multiple target selectors. Libtest filters by substring,
    # so reconcile the fully qualified names in the output for every case.
    targets = []
    for suite in sorted({case.split("::", 1)[0] for case in cases}):
        if suite.startswith("core/"):
            if "--lib" not in targets:
                targets.append("--lib")
        else:
            targets.extend(["--test", suite])
    names = sorted({case.split("::")[-1] for case in cases})
    return [*targets, "--", *names]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    run = parser.add_mutually_exclusive_group()
    run.add_argument("--run", action="store_true", help="run and reconcile all Rust tests")
    run.add_argument("--run-codex", action="store_true", help="run scenarios linked to Codex blocks")
    run.add_argument("--run-issue-1", action="store_true", help="run the issue 1 and fork regression scenarios")
    parser.add_argument("--codex-gaps", action="store_true", help="list unlinked publisher blocks")
    parser.add_argument("--require-codex", action="store_true", help="fail on any unlinked block")
    parser.add_argument("--faq-gaps", action="store_true", help="list card FAQs that still need a review or a fix")
    parser.add_argument("--engine-gaps", action="store_true", help="list unresolved rule blocks and explicit publisher overrides")
    parser.add_argument("--require-engine", action="store_true", help="fail on a partial, failing or untested rule block")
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
    issue = issue_cases(table("audit/issue-1.tsv"), cases)
    clauses = table("clauses.tsv")
    check(cards, clauses, cases)
    rules = load_rulings(clauses)
    print(f"{len(rules)} official decisions linked to registered scenarios.")
    links = table("codex-links.tsv")
    sections = table("codex.tsv")
    missing_blocks = check_codex(sections, links, rules, cases, gaps=args.codex_gaps)
    open_blocks = check_review(sections, links, table("codex-review.tsv"), gaps=args.engine_gaps, rules=rules)
    check_faqs(table("faqs.tsv"), rules, cases, gaps=args.faq_gaps)
    linked = codex_cases(links, rules)
    if args.require_engine or args.require_codex:
        check_codex_suites(cases, linked)
    if args.require_codex:
        require(not missing_blocks, f"{missing_blocks} Codex blocks have no evidence link")
    if args.require_engine:
        require(not open_blocks, f"{open_blocks} engine rule blocks still need coverage")
    if args.run or args.run_codex or args.run_issue_1:
        if args.run_issue_1:
            selected, label = issue, "issue 1"
        elif args.run_codex:
            selected, label = linked, "Codex"
        else:
            selected, label = cases, "registered"
        require(selected, "No scenarios selected")
        targets = [] if args.run else codex_targets(selected)
        result = cargo("test", "--locked", "--features", "serde", "--no-fail-fast", *targets)
        require(result.returncode == 0, result.stdout)
        results = dict(scenario_results(result.stdout))
        if args.require_engine or args.require_codex:
            check_codex_suites(results, linked)
        passed = {case for case, ok in results.items() if ok}
        if args.run:
            require("core/ecs/program::cast_handlers_match_the_standalone_index" in passed,
                    "Missing compiled cast handler comparison")
        missing = selected - passed
        require(not missing, f"Scenarios without passing results: {sorted(missing)}")
        print(f"All {len(selected)} {label} scenarios passed.")


if __name__ == "__main__":
    main()
