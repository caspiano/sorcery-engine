"""Validate the official-source register against executable engine clauses."""
import json
import re
from datetime import date
from pathlib import Path
from urllib.parse import urlsplit


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"Duplicate ruling key {key}")
        result[key] = value
    return result


def load_rulings(clauses):
    rules = json.loads((Path(__file__).resolve().parents[1] / "spec/rulings.json").read_text(), object_pairs_hook=unique)
    check_rulings(rules, clauses)
    return rules


def check_rulings(rules, clauses):
    routes = {(c["card"], c["hook"], c["ordinal"]): c["scenarios"].split(",")
              for c in clauses if c["route"] in ("Native", "Program")}
    if not rules:
        raise ValueError("Expected official rulings")
    for key, rule in rules.items():
        fields = {"source", "section", "reviewed", "decision", "examples"}
        if set(rule) != fields or not rule["examples"] or not re.fullmatch(r"[a-z][a-z0-9_]*", key):
            raise ValueError(f"Check ruling fields and examples for {key}")
        for field in fields - {"examples"}:
            if not isinstance(rule[field], str) or not rule[field].strip():
                raise ValueError(f"Missing {field} for {key}")
        url = urlsplit(rule["source"])
        if url.scheme != "https" or url.netloc != "sorcerytcg.com" or not url.path.strip("/"):
            raise ValueError(f"Link the official source for {key}")
        date.fromisoformat(rule["reviewed"])
        seen = set()
        for card, hook, ordinal, scenario in rule["examples"]:
            if type(ordinal) is not int or scenario not in routes.get((card, hook, str(ordinal)), []):
                raise ValueError(f"{key}: no executable {card} {hook} {ordinal} example {scenario}")
            example = (card, hook, ordinal, scenario)
            if example in seen:
                raise ValueError(f"{key}: duplicate example {scenario}")
            seen.add(example)
