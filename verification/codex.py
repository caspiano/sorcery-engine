"""Index publisher Codex sections and reconcile block references with Rust scenarios."""
import argparse
import csv
import hashlib
import json
import re
from collections import Counter
from pathlib import Path

BASE = "https://sorcerytcg.com/codex/"


def documents(html):
    """Reassemble streamed Next.js chunks before decoding individual documents."""
    chunks = re.findall(r'self\.__next_f\.push\(\[1,("(?:[^"\\]|\\.)*")\]\)', html)
    stream = "".join(map(json.loads, chunks))
    # Long spans are emitted separately with a hexadecimal UTF-8 byte length.
    raw = stream.encode()
    spans = {"$" + m[1].decode(): raw[m.end():m.end() + int(m[2], 16)].decode()
             for m in re.finditer(rb"(?m)^([a-f0-9]+):T([a-f0-9]+),", raw)}

    def resolve(obj):
        if obj.get("_type") == "span" and re.fullmatch(r"\$[a-f0-9]+", obj.get("text", "")):
            obj["text"] = spans[obj["text"]]
        return obj

    decoder = json.JSONDecoder(object_hook=resolve)
    docs = {}
    for match in re.finditer(r'\{"_createdAt"', stream):
        try:
            doc, _ = decoder.raw_decode(stream, match.start())
        except ValueError:
            continue  # Other streamed objects may contain non-JSON references.
        if doc.get("_type") == "codex":
            if docs.setdefault(doc["_id"], doc) != doc:
                raise ValueError(f"Conflicting Codex documents for {doc['_id']}")
    if not docs:
        raise ValueError("No Codex documents found")

    return docs


def sections(html):
    for uid, doc in sorted(documents(html).items(), key=lambda item: item[1]["title"]):
        for section in [doc, *(doc.get("subcodexes") or [])]:
            title = doc["title"]
            url = BASE + uid
            if section is not doc:
                title += " / " + section["title"].strip()
                url += "?sub=" + section["_key"]
            yield title, url, section["content"]


def section_digest(blocks):
    return hashlib.sha256(json.dumps(blocks, sort_keys=True).encode()).hexdigest()


def inventory(html):
    for title, url, blocks in sections(html):
        diagrams = [block["_key"] for block in blocks if block.get("_type") == "damageGrid"]
        yield title, url, section_digest(blocks), ",".join(diagrams), ",".join(block["_key"] for block in blocks)


def review_rows(html, clauses, links, snapshot):
    """Locate engine paths for explicit card examples without treating them as evidence."""
    paths = {}
    for row in clauses:
        if row["route"] in {"Native", "Program"}:
            paths.setdefault(row["card"], set()).add(row["source"] + "#" + row["handler"])
    evidence = {}
    for row in links:
        evidence.setdefault((row["section"], row["block"]), []).append(row["evidence"])
    hashes = {row["url"]: row["sha256"] for row in snapshot}
    for title, url, blocks in sections(html):
        if url not in hashes:
            status = "new"
        else:
            status = "current" if hashes[url] == section_digest(blocks) else "changed"
        for number, block in enumerate(blocks, 1):
            text = "".join(span.get("text", "") for span in block.get("children", []))
            cards = sorted(set(re.findall(r"\[\[([^\]]+)\]\]", text)))
            handlers = sorted({path for card in cards for path in paths.get(card, ())})
            refs = evidence.get((title, block["_key"]), []) if status == "current" else []
            yield (title, url, status, number, block["_key"], block.get("style", block["_type"]),
                   ", ".join(cards), ", ".join(handlers), ", ".join(refs))


def check_codex(sections, links, rules, cases, gaps=False):
    blocks = {}
    urls = {}
    for row in sections:
        title, url = row["section"], row["url"]
        keys = row["blocks"].split(",")
        if (not title or title in blocks or url in urls or not url.startswith(BASE)
                or not all(keys) or len(set(keys)) != len(keys)
                or not re.fullmatch("[0-9a-f]{64}", row["sha256"])):
            raise ValueError(f"Invalid or duplicate Codex section {title}")
        diagrams = row["diagrams"].split(",") if row.get("diagrams") else []
        if len(set(diagrams)) != len(diagrams) or not set(diagrams) <= set(keys):
            raise ValueError(f"Invalid or duplicate Codex diagram in {title}")
        blocks[title] = keys
        urls[url] = title
    if not blocks:
        raise ValueError("Empty Codex inventory")
    for name, rule in rules.items():
        if rule["source"].startswith(BASE) and rule["source"] not in urls:
            raise ValueError(f"Unknown Codex section for {name}")

    linked = set()
    seen = set()
    for row in links:
        title, key, ref = row["section"], row["block"], row["evidence"]
        if key not in blocks.get(title, ()) or (title, key, ref) in seen:
            raise ValueError(f"Unknown or duplicate Codex link {row}")
        if ref in rules:
            if urls.get(rules[ref]["source"]) != title:
                raise ValueError(f"Wrong Codex section for {ref}")
        elif ref not in cases:
            raise ValueError(f"Unregistered Codex scenario {ref}")
        seen.add((title, key, ref))
        linked.add((title, key))

    if gaps:
        for title, keys in blocks.items():
            missing = [key for key in keys if (title, key) not in linked]
            if missing:
                print(title, ",".join(missing), sep="\t")
    total = sum(map(len, blocks.values()))
    print(f"Codex evidence links reach {len(linked)}/{total} blocks in "
          f"{len({title for title, _ in linked})}/{len(blocks)} sections.")
    return total - len(linked)


def check_review(sections, links, reviews, gaps=False, *, rules=None):
    """Classify each publisher block once, independently of how many tests refer to it."""
    expected = {(row["section"], key) for row in sections for key in row["blocks"].split(",")}
    urls = {row["section"]: row["url"] for row in sections}
    linked = {}
    for link in links:
        linked.setdefault((link["section"], link["block"]), set()).add(link["evidence"])
    states = {}
    for row in reviews:
        title = row["section"]
        status, separator, decision = row["status"].partition(":")
        if status not in {"tested", "override", "red", "partial", "gap", "context", "external"} or not row["scope"].strip():
            raise ValueError(f"Missing scope or unknown Codex review status {row}")
        if status == "override":
            rule = (rules or {}).get(decision)
            if not rule or rule["source"] == urls.get(title):
                raise ValueError(f"Missing independent ruling for {row}")
            examples = {example[-1] for example in rule["examples"]}
        elif separator:
            raise ValueError(f"Unexpected decision for {row}")
        for key in row["blocks"].split(","):
            block = title, key
            if block not in expected or block in states:
                raise ValueError(f"Unknown or duplicate reviewed block {block}")
            if (block in linked) != (status in {"tested", "override", "red", "partial"}):
                raise ValueError(f"Evidence disagrees with review status {status} for {block}")
            if status == "override" and examples.isdisjoint(linked[block]):
                raise ValueError(f"Missing linked scenario for {decision} at {block}")
            states[block] = status
        if gaps and status in {"red", "partial", "gap", "override"}:
            print(title, row["blocks"], row["status"], row["scope"], sep="\t")
    missing = expected - states.keys()
    if missing:
        raise ValueError(f"Unreviewed Codex blocks {sorted(missing)}")
    counts = Counter(states.values())
    open_count = counts["red"] + counts["partial"] + counts["gap"]
    total = counts["tested"] + counts["override"] + open_count
    print(f'Engine review of {total} rule blocks. '
          f'{counts["tested"]} tested against the Codex, {counts["override"]} follow other publisher rulings. '
          f'{counts["red"]} failing, {counts["partial"]} partial, {counts["gap"]} without evidence. '
          f'{counts["context"]} contextual and {counts["external"]} external blocks.')
    return open_count


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("html", type=Path, help="saved publisher Codex page")
    parser.add_argument("output", type=Path, help="candidate TSV for review")
    parser.add_argument("--review", action="store_true", help="export block positions and candidate handlers")
    args = parser.parse_args()
    html = args.html.read_text()
    if args.review:
        spec = Path(__file__).resolve().parents[1] / "spec"
        def table(name):
            with (spec / name).open() as stream:
                return list(csv.DictReader(stream, delimiter="\t"))

        rows = list(review_rows(html, table("clauses.tsv"), table("codex-links.tsv"), table("codex.tsv")))
        fields = ["section", "url", "status", "position", "block", "kind", "cards", "candidate_handlers", "evidence"]
    else:
        rows = list(inventory(html))
        fields = ["section", "url", "sha256", "diagrams", "blocks"]
    with args.output.open("w", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_MINIMAL)
        writer.writerow(fields)
        writer.writerows(rows)
