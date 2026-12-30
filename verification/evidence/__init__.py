"""Shared paths and table reader for the engine evidence checks."""
import csv
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def table(name):
    with (ROOT / "spec" / name).open() as stream:
        return list(csv.DictReader(stream, delimiter="\t"))
