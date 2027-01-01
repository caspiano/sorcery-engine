"""Track the publisher's card FAQs, when each was read and what the engine does about it."""
import argparse
import csv
import json
from datetime import date
from pathlib import Path

from . import table
from .codex import documents, section_digest

FIELDS = ["id", "cards", "updated", "accessed", "sha256", "status", "evidence"]
STATUSES = {"open", "tested", "red", "unclear", "context"}


def published(html):
    """The page of any card carries every FAQ. The digest ignores ordering and revisions."""
    return {uid: {"id": uid, "cards": ",".join(sorted(doc["cards"])), "updated": doc["_updatedAt"][:10],
                  "sha256": section_digest([doc["question"], doc["answer"]])}
            for uid, doc in documents(html, "faq").items()}


def refresh(rows, live, accessed):
    """Date every FAQ as read today. New or reworded ones reopen, and lose nothing but their status."""
    date.fromisoformat(accessed)
    old = {row["id"]: row for row in rows}
    changes = {"new": sorted(live.keys() - old.keys()), "removed": sorted(old.keys() - live.keys()),
               "changed": sorted(uid for uid in live.keys() & old.keys()
                                 if any(live[uid][key] != old[uid][key] for key in ("cards", "sha256")))}
    out = []
    for uid, faq in sorted(live.items(), key=lambda item: (item[1]["cards"], item[0])):
        before = old.get(uid, {"status": "open", "evidence": ""})
        status = "open" if uid in changes["changed"] else before["status"]
        out.append({**faq, "accessed": accessed, "status": status, "evidence": before["evidence"]})
    return out, changes


def check_faqs(rows, rules, cases, gaps=False):
    seen = set()
    for row in rows:
        refs = [ref for ref in row["evidence"].split(",") if ref]
        if row["id"] in seen or not row["cards"] or row["status"] not in STATUSES or len(row["sha256"]) != 64:
            raise ValueError(f"Invalid or duplicate FAQ {row['id']}")
        if date.fromisoformat(row["accessed"]) < date.fromisoformat(row["updated"]):
            raise ValueError(f"FAQ {row['id']} changed after it was read")
        if row["status"] == "tested" and not refs:
            raise ValueError(f"FAQ {row['id']} needs evidence")
        for ref in refs:
            if ref not in rules and ref not in cases:
                raise ValueError(f"Unknown evidence {ref} for FAQ {row['id']}")
        seen.add(row["id"])
    counts = {status: sum(row["status"] == status for row in rows) for status in sorted(STATUSES)}
    if gaps:
        for row in rows:
            if row["status"] in {"open", "red", "unclear"}:
                print(row["status"], row["cards"], row["id"], sep="\t")
    oldest = min((row["accessed"] for row in rows), default="never")
    print(f"Card FAQs: {len(rows)} read, the oldest on {oldest}. "
          + ", ".join(f"{count} {status}" for status, count in counts.items() if count) + ".")
    return counts


def main():
    parser = argparse.ArgumentParser(description="Compare spec/faqs.tsv with a saved publisher card page")
    parser.add_argument("html", type=Path)
    parser.add_argument("--accessed", default=date.today().isoformat(), help="date the page was fetched")
    parser.add_argument("--write", type=Path, help="write the refreshed register here")
    args = parser.parse_args()
    path = Path("spec/faqs.tsv")
    rows, changes = refresh(table(path.name) if path.exists() else [], published(args.html.read_text()), args.accessed)
    for kind, uids in changes.items():
        print(f"{len(uids)} {kind}", *uids, sep="\n  ")
    if args.write:
        with args.write.open("w", newline="") as stream:
            writer = csv.DictWriter(stream, FIELDS, delimiter="\t", lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)


if __name__ == "__main__":
    main()
