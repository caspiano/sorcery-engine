import json
import unittest

from codex import BASE, check_codex, check_review, inventory, review_rows
from evidence import codex_cases, codex_targets, table


class CodexEvidence(unittest.TestCase):
    section = dict(section="Carry", url=BASE + "id", blocks="a,b", sha256="a" * 64)
    link = dict(section="Carry", block="a", evidence="cargo::drop")

    def test_split_stream_and_repeated_documents(self):
        doc = dict(_createdAt="date", _type="codex", _id="id", title="Carry",
                   content=[dict(_key="a", children=[dict(_type="span", text="$10")])],
                   subcodexes=[dict(_key="child", title="Units", content=[dict(_key="b")])])
        stream = "10:T2,é\n" + json.dumps(doc) + json.dumps(doc)
        html = "".join(f"self.__next_f.push([1,{json.dumps(piece)}])"
                       for piece in (stream[:30], stream[30:]))
        root, child = inventory(html)
        self.assertEqual((root[0], root[3]), ("Carry", "a"))
        self.assertEqual((child[0], child[1], child[3]), ("Carry / Units", BASE + "id?sub=child", "b"))
        with self.assertRaises(ValueError):
            list(inventory("empty"))

    def test_distinct_links_count_a_block_once_and_leave_other_blocks_open(self):
        rules = {"carry": {"source": self.section["url"]}}
        links = [self.link, dict(self.link, evidence="carry")]
        self.assertEqual(check_codex([self.section], links, rules, {"cargo::drop"}), 1)

    def test_reject_unknown_duplicate_and_misdirected_evidence(self):
        for row in [self.link, dict(self.link, block="missing"), dict(self.link, evidence="missing"),
                    dict(self.link, section="missing"), dict(self.link, evidence="other")]:
            with self.subTest(row=row), self.assertRaises(ValueError):
                check_codex([self.section, dict(self.section, section="Other", url=BASE + "other")],
                            [self.link, row], {"other": {"source": BASE + "other"}}, {"cargo::drop"})

    def test_open_rules_and_non_rules_are_distinct(self):
        rule = dict(section="Carry", blocks="a", status="tested", scope="A passenger dismounts.")
        other = dict(section="Carry", blocks="b", status="context", scope="Heading.")
        for status, unresolved in [("tested", 0), ("partial", 1), ("red", 1)]:
            self.assertEqual(check_review([self.section], [self.link], [dict(rule, status=status), other]),
                             unresolved)
        self.assertEqual(check_review([self.section], [self.link], [rule, dict(other, status="gap")]), 1)
        self.assertEqual(check_review([self.section], [], [dict(other, blocks="a,b", status="external")]), 0)

    def test_an_override_requires_a_distinct_authority_and_its_executable_example(self):
        row = dict(section="Carry", blocks="a", status="override:transfer",
                   scope="The card FAQ governs transfer.")
        other = dict(section="Carry", blocks="b", status="context", scope="Heading.")
        faq = dict(source="https://sorcerytcg.com/cards/steed",
                   examples=[["Steed", "Static", 0, "cargo::drop"]])
        for rules in [{}, {"transfer": dict(faq, source=self.section["url"])},
                      {"transfer": dict(faq, examples=[["Steed", "Static", 0, "cargo::pick_up"]])}]:
            with self.subTest(rules=rules), self.assertRaises(ValueError):
                check_review([self.section], [self.link], [row, other], rules=rules)
        rules = {"transfer": faq}
        self.assertEqual(check_review([self.section], [self.link], [row, other], rules=rules), 0)
        with self.assertRaises(ValueError):
            check_review([self.section], [self.link], [dict(row, status="tested:transfer"), other],
                         rules=rules)

    def test_reviews_reject_stale_blocks_and_inconsistent_claims(self):
        a = dict(section="Carry", blocks="a", status="tested", scope="Cargo.")
        b = dict(section="Carry", blocks="b", status="context", scope="Heading.")
        for reviews in ([a], [a, b, b], [a, dict(b, blocks="a,b")], [a, dict(b, blocks="c")],
                        [a, dict(b, status="tested")], [a, dict(b, status="partial")],
                        [a, dict(b, status="other")], [a, dict(b, scope=" ")],
                        [dict(a, status="gap"), b], [dict(a, status="external"), b]):
            with self.subTest(reviews=reviews), self.assertRaises(ValueError):
                check_review([self.section], [self.link], reviews)

    def test_snapshot_preserves_the_review_denominator(self):
        rows = table("codex.tsv")
        self.assertEqual(sum("?sub=" not in row["url"] for row in rows), 217)
        self.assertEqual(len(rows), 286)
        self.assertEqual(sum(len(row["blocks"].split(",")) for row in rows), 1274)
        links = table("codex-links.tsv")
        self.assertGreaterEqual(len({(r["section"], r["block"]) for r in links}), 1122)
        from official import load_rulings
        check_review(rows, links, table("codex-review.tsv"), rules=load_rulings(table("clauses.tsv")))

    def test_card_examples_are_leads_only(self):
        doc = dict(_createdAt="date", _type="codex", _id="id", title="Carry",
                   content=[dict(_key="a", _type="block", children=[dict(text="[[Steed]]")])])
        html = f"self.__next_f.push([1,{json.dumps(json.dumps(doc))}])"
        clause = dict(route="Native", card="Steed", source="src/carry.rs", handler="drop")
        [row] = review_rows(html, [clause], [], [])
        self.assertEqual(row[-3:], ("Steed", "src/carry.rs#drop", ""))
        self.assertEqual(row[2], "new")
        [changed] = review_rows(html, [clause], [self.link], [self.section])
        self.assertEqual((changed[2], changed[-1]), ("changed", ""))
        [(_, _, digest, _)] = inventory(html)
        [current] = review_rows(html, [clause], [self.link], [dict(self.section, sha256=digest)])
        self.assertEqual((current[2], current[-1]), ("current", "cargo::drop"))

    def test_selected_cases_include_all_ruling_examples_and_direct_links(self):
        rules = {"carry": {"examples": [["A", "Cast", 0, "core/a::first"],
                                        ["B", "Cast", 1, "cargo::second"]]}}
        cases = codex_cases([self.link, dict(self.link, evidence="carry")], rules)
        self.assertEqual(cases, {"cargo::drop", "core/a::first", "cargo::second"})
        self.assertEqual(codex_targets(cases),
                         ["--test", "cargo", "--lib", "--", "drop", "first", "second"])
