import json
import unittest

from . import table
from .faqs import check_faqs, published, refresh


def page(*faqs):
    text = "".join(json.dumps(dict(_createdAt="date", _type="faq", **faq)) for faq in faqs)
    return f"self.__next_f.push([1,{json.dumps(text)}])"


def faq(uid, answer="Yes", updated="2026-02-05T00:00:00Z"):
    return dict(_id=uid, _updatedAt=updated, cards=["zap", "bury"], question="May I?", answer=answer)


class FaqRegister(unittest.TestCase):
    def test_a_reworded_faq_reopens_and_every_faq_gets_the_new_access_date(self):
        rows, changes = refresh([], published(page(faq("a"), faq("b"), faq("c"))), "2026-03-01")
        self.assertEqual(changes["new"], ["a", "b", "c"])
        self.assertEqual({row["cards"] for row in rows}, {"bury,zap"})
        for row in rows:
            row.update(status="tested", evidence="magic::zap")
        live = published(page(faq("a", updated="2026-04-01T00:00:00Z"), faq("b", "No"), faq("d")))
        rows, changes = refresh(rows, live, "2026-05-01")
        self.assertEqual(changes, {"new": ["d"], "removed": ["c"], "changed": ["b"]})
        self.assertEqual({row["id"]: (row["status"], row["evidence"]) for row in rows},
                         {"a": ("tested", "magic::zap"), "b": ("open", "magic::zap"), "d": ("open", "")})
        self.assertEqual({row["accessed"] for row in rows}, {"2026-05-01"})

    def test_a_row_needs_known_evidence_and_an_access_date_no_older_than_its_text(self):
        row, = refresh([], published(page(faq("a"))), "2026-03-01")[0]
        good = {**row, "status": "tested", "evidence": "magic::zap"}
        self.assertEqual(check_faqs([good], {}, {"magic::zap"})["tested"], 1)
        for bad in ({"evidence": ""}, {"evidence": "magic::missing"}, {"status": "done"}, {"accessed": "2026-01-01"}):
            with self.assertRaises(ValueError):
                check_faqs([{**good, **bad}], {}, {"magic::zap"})
        with self.assertRaises(ValueError):
            check_faqs([good, good], {}, {"magic::zap"})

    def test_the_register_is_readable(self):
        self.assertTrue(table("faqs.tsv"))
