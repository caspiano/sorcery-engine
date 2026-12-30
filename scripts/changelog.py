"""Write the release notes for a tag and prepend them to CHANGELOG.md."""
import re
import subprocess
import sys
from pathlib import Path


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def generate(tag):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?", tag):
        raise SystemExit("Expected vMAJOR.MINOR.PATCH with an optional prerelease suffix")
    repo = "https://github.com/caspiano/sorcery-engine"
    previous = git("describe", "--tags", "--abbrev=0", "--match", "v[0-9]*",
                   "--exclude", tag, "--always", tag)
    if not previous.startswith("v"):
        previous = ""
    revision = f"{previous}..{tag}" if previous else tag
    groups = {"Features": [], "Fixes": [], "Performance": [], "Other changes": []}
    for line in git("log", "--no-merges", "--format=%h %s", revision).splitlines():
        sha, subject = line.split(" ", 1)
        if subject.startswith("docs: update changelog for v"):
            continue
        kind = re.split(r"[(!:]", subject, maxsplit=1)[0]
        heading = {"feat": "Features", "fix": "Fixes", "perf": "Performance"}.get(kind, "Other changes")
        groups[heading].append(f"- {subject} ([{sha}]({repo}/commit/{sha}))")
    notes = "\n\n".join(f"### {name}\n\n" + "\n".join(items)
                        for name, items in groups.items() if items)
    if not notes:
        notes = "No new commits since the previous tag."
    date = git("log", "-1", "--format=%cs", tag)
    title = f"## [{tag}]({repo}/releases/tag/{tag})"
    path = Path("CHANGELOG.md")
    header = "# Changelog\n"
    current = path.read_text() if path.exists() else header
    if not current.startswith(header):
        raise SystemExit("Unexpected changelog header")
    if title not in current:
        entry = f"{title} — {date}\n\n{notes}"
        history = current[len(header):].lstrip()
        path.write_text(f"{header}\n{entry}\n\n{history}".rstrip() + "\n")
    print(notes)


if __name__ == "__main__":
    generate(sys.argv[1])
