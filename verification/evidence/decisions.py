"""Check public decision names and guard the boundary with printed ability slots."""
import re


# Some printed names also describe game operations. Review the specific
# public spelling so a future card-prefixed variant still gets checked.
MECHANICS = {
    "ClaimTreasure", "Displace", "DisplaceTarget", "FloodAndTeleport",
    "ShrinkAvatar", "Spirit", "Swap", "SwapSites", "SwapTarget",
    "Teleport", "TeleportFootprint",
}

# These historical abbreviations omit part of the catalogue title.
ABBREVIATIONS = {
    "VaultDraw", "OrbCopy", "RackStretch", "CagePlacement", "Maelstrom",
    "ChooseDetonation", "Cradle",
}


def names_in(text):
    for match in re.finditer(r"^pub (enum|struct) (\w+)", text, re.M):
        yield match[2]
        if match[1] == "enum":
            body = text[match.end():].split("\n}", 1)[0]
            yield from re.findall(r"^    ([A-Z]\w*)", body, re.M)


def check_names(cards, sources):
    def normalize(text):
        return re.sub("[^a-z0-9]", "", text.lower())

    titles = {normalize(title) for title in cards}
    for path, text in sources:
        for identifier in names_in(text):
            words = re.findall(r"[A-Z][a-z0-9]*", identifier)
            terms = {normalize("".join(words[i:j])) for i in range(len(words))
                     for j in range(i + 1, len(words) + 1)}
            if identifier not in MECHANICS and (
                any(part in identifier for part in ABBREVIATIONS) or terms & titles
            ):
                raise SystemExit(f"Card-specific public decision {path}: {identifier}")


def check_bindings(path, text):
    if re.search(r"\bconst\s+[A-Z0-9_]+_ABILITY\s*:\s*u8\b", text):
        raise SystemExit(f"Numeric ability identifier in {path}")
    for fields in re.findall(r"Activation::Printed\s*\{([^{}]*)\}", text):
        if re.search(r"\bslot:\s*(?:0x|\d{2,}|\w+_ABILITY\b)", fields):
            raise SystemExit(f"Encoded activation slot in {path}")
        if re.search(r"target_sq:\s*Some\((?:owner\b|dir_index\()"
                     r"|target_unit:\s*Some\((?:hand_idx|idx|index)\b", fields):
            raise SystemExit(f"Non-target in a printed target field in {path}")


def check_decisions(root, cards, inventory):
    src = root / "src"
    types = (src / "actions/types.rs").read_text()
    body = types.split("pub enum Action {", 1)[1].split("\n}", 1)[0]
    variants = re.findall(r"^    ([A-Z]\w*)", body, re.M)
    if variants != [row["variant"] for row in inventory]:
        raise SystemExit("Update the public action inventory in spec/actions.tsv")

    public = ["actions/types.rs", "actions/order.rs", "damage/prevention.rs",
              "damage/redirect.rs", "session/offers.rs"]
    check_names(cards, ((name, (src / name).read_text()) for name in public))
    for path in sorted(src.rglob("*.rs")):
        if "generated" not in path.parts:
            check_bindings(path.relative_to(root), path.read_text())
