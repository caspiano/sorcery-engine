"""Failure cases for standalone program registration checks."""
import hashlib
import unittest
from pathlib import Path
from unittest.mock import patch

from .decisions import check_bindings, check_names
from . import ROOT, table
from .check import check_program, check_sources, issue_cases, passing


class IssueEvidence(unittest.TestCase):
    def test_issue_one_keeps_each_item_and_the_whole_fork(self):
        rows = table("audit/issue-1.tsv")
        items = {r["item"] for r in rows}
        self.assertEqual(items, {f"{label}-{n:02}" for label, count in
                                [("fix", 42), ("follow-up", 41), ("later", 90), ("gap", 10)]
                                for n in range(1, count + 1)} | {f"ruling-{n}" for n in range(1, 7)})
        commits = {r["commit"] for r in rows if not r["item"].startswith("gap-")}
        self.assertEqual(len(commits), 179)
        registered = {r["suite"] + "::" + r["test"] for r in table("cases.tsv")}
        self.assertGreaterEqual(len(issue_cases(rows, registered)), 355)

    def test_issue_items_cannot_be_empty_duplicated_or_unregistered(self):
        row = dict(item="fix-01", commit="1234abc", scope="Entry", scenarios="travel::step")
        for rows in [[row, row], [dict(row, scenarios="")], [dict(row, scenarios="travel::missing")]]:
            with self.subTest(rows=rows), self.assertRaises(SystemExit):
                issue_cases(rows, {"travel::step"})


class DecisionEvidence(unittest.TestCase):
    def test_card_names_are_detected_even_on_new_typed_payloads(self):
        cards = ["Frost Weaver", "Flood", "Teleport", "Pond"]
        good = "pub enum Choice {\n    FloodAndTeleport,\n    RespondToRip,\n}"
        check_names(cards, [("good", good)])
        for name in ["ChooseFrostWeaverTarget", "SpareFloodMinion", "OrderVaultDraw"]:
            with self.assertRaisesRegex(SystemExit, name):
                check_names(cards, [("broken", f"pub enum Mode {{\n    {name},\n}}")])

    def test_spatial_fields_cannot_be_used_for_legacy_cost_encodings(self):
        check_bindings("ok", "Activation::Printed { slot: 0, target_sq: Some(sq), target_unit: Some(id) }")
        for text in [
            "pub(crate) const TOSS_ABILITY: u8 = 161;",
            "Activation::Printed { slot: 0xA1, .. }",
            "Activation::Printed { slot: 161, .. }",
            "Activation::Printed { slot: 0, target_sq: Some(owner), .. }",
            "Activation::Printed { slot: 0, target_unit: Some(hand_idx as u16), .. }",
        ]:
            with self.assertRaises(SystemExit):
                check_bindings("broken", text)


class SourceEvidence(unittest.TestCase):
    def setUp(self):
        self.row = dict(card="First", hook="Genesis", ordinal="0", route="Native",
                        source="src/lib.rs", handler="first",
                        source_sha256=hashlib.sha256(b"first").hexdigest())

    def test_checks_all_handlers_against_one_read_and_refreshes_between_runs(self):
        second = dict(self.row, card="Second", handler="second", route="Program")
        with patch.object(Path, "read_bytes", side_effect=[b"first", b"changed"]) as read:
            check_sources([self.row, dict(self.row, ordinal="1")])
            read.assert_called_once()
            with self.assertRaises(SystemExit) as failure:
                check_sources([self.row, second])
        message = str(failure.exception)
        self.assertEqual(message.count("Review changed source src/lib.rs"), 1)
        self.assertIn("Missing handler ('First', 'Genesis', '0')", message)
        self.assertIn("Missing handler ('Second', 'Genesis', '0')", message)

    def test_app_paths_must_stay_inside_engine_sources(self):
        row = dict(self.row, source=f"{ROOT.name}/src/../Cargo.toml")
        with self.assertRaisesRegex(SystemExit, "Invalid engine path"):
            check_sources([row], ROOT.parent)


class ScenarioEvidence(unittest.TestCase):
    def test_library_paths_preserve_submodules_and_exclude_other_targets(self):
        log = """test early::control ... ok
Running unittests src/lib.rs (target/debug/deps/engine)
test ecs::layers::tests::control ... ok
test ecs::layers::nested::tests::control ... ok
test casting::permanent::copy_tests::copy ... ok
Running unittests src/main.rs (target/debug/deps/cli)
test ecs::layers::tests::control ... ok
Running tests/layers.rs (target/debug/deps/layers)
Doc-tests engine
test control ... ok"""
        self.assertEqual(list(passing(log)), [
            "core/ecs/layers::control", "core/ecs/layers/nested::control",
            "core/casting/permanent/copy_tests::copy",
        ])


    def test_nested_names_cannot_replace_missing_top_level_scenarios(self):
        log = """Running tests/layers.rs (target/debug/deps/layers-example)
test nested::control ... ok
test control ... ignored
test grant ... ok"""
        self.assertEqual(list(passing(log)), ["layers::nested::control", "layers::grant"])

    def test_directory_suites_keep_their_own_names(self):
        log = """Running tests/properties/main.rs (target/debug/deps/properties-abc)
test marks ... ok
Running tests/lean/main.rs (target/debug/deps/lean-abc)
test marks ... ok"""
        self.assertEqual(list(passing(log)), ["properties::marks", "lean::marks"])


class ProgramEvidence(unittest.TestCase):
    def setUp(self):
        self.row = dict(card="Example", hook="Genesis", ordinal="0",
                        source="src/generated/effects.rs")
        self.card = dict(genesis="[DrawSpellbook]", hooks="-")

    def test_other_hook_cannot_supply_missing_program(self):
        self.card.update(genesis="[]", deathrite="[DrawSpellbook]")
        with self.assertRaisesRegex(SystemExit, "Empty compiled program"):
            check_program(self.row, self.card)

    def test_only_same_native_hook_shadows_program(self):
        self.card.update(hooks="ability0,deathrite")
        check_program(self.row, self.card)
        self.card.update(hooks="ability0,genesis")
        with self.assertRaisesRegex(SystemExit, "Native hook shadows"):
            check_program(self.row, self.card)

    def test_static_needs_a_modifier(self):
        self.row.update(hook="Static")
        self.card.update(static_mana="0", aura_mana="0", static_power="0")
        with self.assertRaisesRegex(SystemExit, "Empty static program"):
            check_program(self.row, self.card)
        self.card.update(aura_mana="1")
        check_program(self.row, self.card)

    def test_cast_table_cannot_supply_genesis(self):
        self.row.update(source="src/ecs/program.rs")
        with self.assertRaisesRegex(SystemExit, "Invalid typed cast hook"):
            check_program(self.row, self.card)


if __name__ == "__main__":
    unittest.main()
