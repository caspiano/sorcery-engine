use sorcery_engine::cards::Keywords;
use crate::dsl::{book,cards,printed::instruction};
#[path = "aim.rs"]
mod aim;
#[path = "delayed.rs"]
mod delayed;
use super::declarations::resolutions::{DEFINITIONS, ops::Program};
use crate::dsl::{LOOK_RULES, SEQUENCES};
use super::declarations::{CastRule, MINION_CAST, MARKED_CAST};
use super::declarations::{Adjacent, Condition, Keyword, ZERO_UNLESS_ADJACENT, CONDITIONAL_KEYWORDS};
use super::{Card, Value};
use regex::Regex;
use std::{
    collections::{BTreeSet, HashMap},
    fmt::Write,
};

pub const ELEMENTS: [&str; 4] = ["air", "earth", "fire", "water"];
pub fn thresholds(value: &Value) -> String {
    format_affinity(ELEMENTS.map(|k| value[k].as_u64().unwrap_or(0)))
}
pub fn format_affinity(values:[u64;4])->String {
    let fields = std::array::from_fn::<_,4,_>(|i|format!("{}: {}", ELEMENTS[i], values[i]));
    format!("Thresholds {{ {} }}", fields.join(", "))
}
use super::declarations::{NO_TRIBE, element_mask, token};
pub fn set(v: &Value) -> bool {
    !v.is_null() && v != false && v != 0 && v != ""
}
const KEYWORDS: &[(&str, u32)] = &[
    ("airborne", Keywords::AIRBORNE),
    ("burrowing", Keywords::BURROWING),
    ("submerge", Keywords::SUBMERGE),
    ("voidwalk", Keywords::VOIDWALK),
    ("charge", Keywords::CHARGE),
    ("immobile", Keywords::IMMOBILE),
    ("lethal", Keywords::LETHAL),
    ("stealth", Keywords::STEALTH),
    ("ward", Keywords::WARD),
    ("strikeFirst", Keywords::STRIKE_FIRST),
    ("lance", Keywords::LANCE),
    ("spellcaster", Keywords::SPELLCASTER),
    ("waterbound", Keywords::WATERBOUND),
    ("landbound", Keywords::LANDBOUND),
];

fn keywords(card: &Card) -> u32 {
    let mut bits = 0;
    for &(key, mask) in KEYWORDS {
        if set(&card.keywords[key]) {
            bits |= mask
        }
    }
    for (bit, key) in [
        (Keywords::MAGIC_PROTECTED, crate::dsl::traits::Property::MagicProtected),
        (Keywords::CANT_DROP, crate::dsl::traits::Property::CantDrop),
        (Keywords::UNIT_CANT_DROP, crate::dsl::traits::Property::UnitCantDrop),
        (Keywords::BLOCKS_CARRYING_HERE, crate::dsl::traits::Property::BlocksCarryingHere),
        (Keywords::AURA_PREVENTS_DROP, crate::dsl::traits::Property::AurasPreventDrop),
        (Keywords::STEALS_CARRIED, crate::dsl::traits::Property::StealsCarried),
        (Keywords::IMMUNE_TO_FORCED_MOVEMENT, crate::dsl::traits::Property::Immovable),
        (Keywords::BEARER_TRUESIGHT, crate::dsl::traits::Property::BearerTruesight),
        (Keywords::CANNOT_ATTACK_SITES, crate::dsl::traits::Property::CantAttackSites),
        (Keywords::CANNOT_DEFEND, crate::dsl::traits::Property::CantDefendEver),
        (Keywords::CANNOT_MOVE_TO_DEFEND, crate::dsl::traits::Property::CantDefend),
        (Keywords::CANNOT_BE_DEFENDED, crate::dsl::traits::Property::CantBeDefended),
        (Keywords::CANNOT_INTERCEPT, crate::dsl::traits::Property::CantIntercept),
    ] {
        if card.has(key) {
            bits |= bit
        }
    }
    if ["Demon", "Undead", "Monster"]
        .iter()
        .any(|t| card.subtype(t))
    {
        bits |= Keywords::EVIL
    }
    if card.subtype("Automaton") {
        bits |= Keywords::AUTOMATON
    }
    if card.kind=="Minion" && card.text=="May carry any number of allied minions." {
        bits |= Keywords::CARRIES_ALLIED_MINIONS
    }
    if card.kind == "Minion" && has!(&card.text, r"(?:^|[,\n]\s*)May carry an ally\.(?:\n|$)") {
        bits |= Keywords::CARRIES_ONE_ALLY
    }
    bits
}
const MINION_TRIBES: [&str; 10] = [
    "Faerie", "Undead", "Mortal", "Beast", "Monster", "Angel", "Demon", "Giant", "Spirit", "Dragon",
];

fn minion_types(out: &mut String, cards: &[Card]) {
    let types: BTreeSet<_> = cards
        .iter()
        .filter(|c| c.kind == "Minion" || c.subtype("Automaton"))
        .flat_map(|c| &c.subtypes)
        .collect();
    assert!(types.len() <= 32);
    let bit = |s: &str| {
        types
            .iter()
            .position(|t| t.as_str() == s)
            .map(|i| 1u32 << i)
    };
    for name in MINION_TRIBES {
        writeln!(
            out,
            "\npub(crate) const {}_MINION_TYPE: u32 = {};",
            name.to_uppercase(),
            bit(name).expect("required minion type")
        )
        .unwrap()
    }
    writeln!(
        out,
        "\npub(crate) const ALL_MINION_TYPES: u32 = {};",
        (1u64 << types.len()) - 1
    )
    .unwrap();
    out.push_str("pub(crate) static MINION_TYPES: [u32; CARD_COUNT] = {\n    let mut types = [0; CARD_COUNT];\n");
    for (id, c) in cards.iter().enumerate() {
        if NO_TRIBE.contains(&c.name.as_str()) {
            continue;
        }
        let mask = c
            .subtypes
            .iter()
            .filter_map(|s| bit(s))
            .fold(0, |a, b| a | b);
        if mask != 0 {
            writeln!(out, "    types[{id}] = {mask}; // {}", c.name).unwrap()
        }
    }
    out.push_str("    types\n};\n");
}
fn definitions(cards: &[Card]) -> String {
    let mut out = String::from(
        "// @generated by sorcery-codegen — do not edit manually.\nuse crate::cards::{CardDef, CardId, CardType, Elements, Keywords, Rarity, Thresholds};\nuse crate::grid::Region;\n",
    );
    writeln!(
        out,
        "\npub const CARD_COUNT: usize = {};\n\npub static CARDS: &[CardDef] = &[",
        cards.len()
    )
    .unwrap();
    for (id, c) in cards.iter().enumerate() {
        let kind = &c.kind;
        assert!(matches!(
            kind.as_str(),
            "Avatar" | "Minion" | "Artifact" | "Magic" | "Aura" | "Site"
        ));
        let rarity = c.rarity.as_deref().unwrap_or("Ordinary");
        assert!(matches!(
            rarity,
            "Ordinary" | "Exceptional" | "Elite" | "Unique"
        ));
        let water = kind == "Site"
            && (c.thresholds["water"].as_u64().unwrap_or(0) > 0
                || c.elements.iter().any(|e| e == "Water"));
        writeln!(out,"    CardDef {{ id: {id}, name: {:?}, card_type: CardType::{kind}, rarity: Rarity::{rarity}, cost: {:?}, attack: {:?}, defence: {:?}, life: {:?}, elements: Elements({}), thresholds: {}, keywords: Keywords({}), movement: {}, ranged: {}, is_water_site: {water}, is_token: {}, is_monument: {}, sets: &{:?} }},",c.name,c.cost,c.attack,c.defence,c.life,element_mask(c),thresholds(&c.thresholds),keywords(c),c.keywords["movement"].as_u64().unwrap_or(0),c.keywords["ranged"].as_u64().unwrap_or(0),token(c),c.subtype("Monument"),c.sets).unwrap();
    }
    out.push_str("];\n");
    out
}
fn ids(cards: &[Card], matches: impl Fn(&Card) -> bool) -> String {
    cards
        .iter()
        .enumerate()
        .filter(|(_, c)| matches(c))
        .map(|(i, _)| i.to_string())
        .collect::<Vec<_>>()
        .join(" | ")
}
// A combined Genesis & Deathrite already fires on death. References to
// another card's Genesis do not grant an ability to the referring card.
pub(super) fn has_standalone_genesis(card: &Card) -> bool {
    card.kind == "Minion" && card.text.split(['\n', '.']).any(|line| {
        let line = line.trim_start();
        line.starts_with("Genesis →") || line.starts_with("Genesis ->")
    })
}

const SITE_GENESIS_SIMPLE_RULES: &[(&str, &str)] = &[
    cards::AridDesert!(genesis),
    cards::AccursedDesert!(genesis),
    cards::HummingHummocks!(genesis),
];

const REACTIVATE_DESERT_GENESIS_TEXT: &str = cards::ShiftingSands!(reactivate_desert_genesis_text);

const PAID_TOKENS: &[(&str, &str)] = &[
    cards::CommonVillage!(paid_token),
    cards::CroakingSwamp!(paid_token),
    cards::Forge!(paid_token),
    cards::HumbleVillage!(paid_token),
    cards::OpenGrave!(paid_token),
    cards::OpenMausoleum!(paid_token),
    cards::RusticVillage!(paid_token),
    cards::SimpleVillage!(paid_token),
];
const TEMPORARY_AFFINITIES: &[(&str, [u8; 4])] = &[
    cards::AlgaeBloom!(temporary_affinity),
    cards::AutumnBloom!(temporary_affinity),
    cards::DesertBloom!(temporary_affinity),
    cards::TwilightBloom!(temporary_affinity),
];
const NEXT_CASTS: &[(&str, SiteFilter)] = &[
    cards::DenOfEvil!(next_cast),
    cards::Pond!(next_cast),
];
fn paid_token_rule(c: &Card) -> Option<String> {
    if c.kind != "Site" {
        return None;
    }
    if let Some((_,token)) = PAID_TOKENS.iter().find(|(line,_)| c.text == *line) {
        return Some((*token).to_owned());
    }
    if c.text == "Genesis → You may pay (1) to conjure a Lance token here." {
        return Some("Lance".into());
    }
    let body = c
        .text
        .strip_prefix("Genesis → You may pay (1) to summon a ")
        .or_else(|| c.text.strip_prefix("Genesis → You may pay ① to summon a "))?;
    let token = body.strip_suffix(" token here.")?;
    matches!(token, "Foot Soldier" | "Frog" | "Skeleton").then(|| token.replace(' ', ""))
}

fn temp_genesis_affinity_rule(c: &Card) -> Option<[u64;4]> {
    if c.kind != "Site" {
        return None;
    }
    if let Some((_,pips)) = TEMPORARY_AFFINITIES.iter().find(|(line,_)| c.text == *line) {
        return Some(pips.map(u64::from));
    }
    let pips = c
        .text
        .strip_prefix("Genesis → Provides ")?
        .strip_suffix(" this turn.")?;
    if pips.is_empty() || !pips.chars().all(|ch| matches!(ch, '(' | ')' | 'A' | 'E' | 'F' | 'W')) {
        return None;
    }
    let mut rem = pips;
    while !rem.is_empty() {
        rem = rem
            .strip_prefix("(A)")
            .or_else(|| rem.strip_prefix("(E)"))
            .or_else(|| rem.strip_prefix("(F)"))
            .or_else(|| rem.strip_prefix("(W)"))?;
    }
    Some(['A','E','F','W'].map(|ch|pips.matches(ch).count() as u64))
}

fn sites(out: &mut String, cards: &[Card], slots: &[Slots]) {
    for &(rule, text) in SITE_GENESIS_SIMPLE_RULES {
        let group = ids(cards, |c| c.kind == "Site" && c.text == text);
        if !group.is_empty() {
            writeln!(out, "        {group} => Some(Rule::{rule}),").unwrap()
        }
    }
    for filter in [SiteFilter::Beast, SiteFilter::Evil] {
        let group = slots.iter().enumerate().filter(|(_, slot)| slot.sources.iter()
            .any(|(_, b)| *b == Bound::NextCast(filter))).map(|(id, _)| id.to_string()).collect::<Vec<_>>();
        assert!(!group.is_empty(), "missing site grant {filter:?}");
        writeln!(out, "        {} => Some(Rule::NextCast(crate::casting::destination_grant::SiteFilter::{filter:?})),", group.join(" | ")).unwrap();
    }
}
fn casting(c: &Card) -> Option<String> {
    if !c.unit() {
        return None;
    }
    let k = &c.keywords;
    let mut elements = k["spellcasterElements"]
        .as_array()
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    if elements.is_empty() && k["spellcasterElement"].is_string() {
        elements.push(&k["spellcasterElement"])
    }
    let mut checks = vec![];
    if !elements.is_empty() {
        checks.push(
            elements
                .iter()
                .map(|e| {
                    let el = e.as_str().unwrap();
                    assert!(ELEMENTS.contains(&el));
                    format!("spell.thresholds.{el} > 0")
                })
                .collect::<Vec<_>>()
                .join(" || "),
        )
    }
    if let Some(e) = k["spellcasterExclude"].as_str() {
        assert!(ELEMENTS.contains(&e));
        checks.push(format!("spell.thresholds.{e} == 0"))
    }
    if let Some(r) = k["spellcasterExcludeRarity"].as_str() {
        assert!(matches!(r, "Ordinary" | "Exceptional" | "Elite" | "Unique"));
        checks.push(format!("spell.rarity != Rarity::{r}"))
    }
    if checks.len() < 2 {
        checks.pop()
    } else {
        Some(format!("({})", checks.join(") && (")))
    }
}
impl Card {
    fn unit(&self) -> bool {
        matches!(self.kind.as_str(), "Minion" | "Avatar")
    }
    fn clause(&self, s: &str) -> bool {
        self.text.lines().any(|l| l == s)
    }
}
// Lookup tables are derived from catalog metadata and individual printed clauses.
fn rows(out: &mut String, cards: &[Card], mut rule: impl FnMut(&Card) -> Option<String>) {
    for (id, c) in cards.iter().enumerate() {
        if let Some(value) = rule(c) {
            writeln!(out, "        {id} => {value}, // {}", c.name).unwrap()
        }
    }
}
// Match complete printed clauses. The generated expressions are type-checked
// in core, where selector semantics and layer ordering live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tribe { Mortal, Undead, Demon }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope { All, Nearby, OuterRows }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect { Control, Power(i16) }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Grant {
    scope: Scope,
    other: bool,
    allies: bool,
    tribe: Option<Tribe>,
    max_power: Option<i16>,
    effect: Effect,
}

fn grant(card: &Card, line: &str) -> Option<Grant> {
    use {Scope::*, Tribe::*, Effect::*};
    const GRANTS: &[(&str, Grant)] = &[
        cards::DeathKnight!(grant_text),
        cards::FallenAngel!(grant_line_2),
        cards::HouseArnBannerman!(grant_text),
        cards::KingOfTheRealm!(grant_line_1),
        cards::KingOfTheRealm!(grant_line_2),
        cards::MayorOfMilborne!(grant_text),
        cards::PiedPiperOfHameln!(grant_text),
        cards::ReturnedKing!(grant_line_1),
        cards::ReturnedKing!(grant_line_2),
        cards::WickedWitch!(grant_line_2),
    ];
    if let Some((_,grant))=GRANTS.iter().find(|(text,_)| line == *text) {
        return Some(*grant);
    }
    let all = Grant { scope: All, other: false, allies: false, tribe: None, max_power: None, effect: Control };
    let amount = |body: &str, suffix: &str| body.strip_suffix(suffix).and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("review ongoing effect on {}: {line}", card.name));
    match line {
        "You control all Mortals." => return Some(Grant { tribe: Some(Mortal), ..all }),
        "You control all Undead." => return Some(Grant { tribe: Some(Undead), ..all }),
        super::declarations::VERTICAL_WRAP_CLAUSE => return Some(Grant {
            scope: OuterRows, other: true, allies: true, effect: Power(1), ..all
        }),
        _ => {}
    }
    if let Some(body) = line.strip_prefix("You control all minions with ") {
        return Some(Grant { max_power: Some(amount(body, " or less power.")), ..all });
    }
    for (prefix, scope, other, allies, tribe) in [
        ("Other nearby allies have ", Nearby, true, true, None),
        ("Other nearby minions have ", Nearby, true, false, None),
        ("Other nearby Undead allies have ", Nearby, true, true, Some(Undead)),
        ("Nearby allied Demons have ", Nearby, false, true, Some(Demon)),
        ("Other nearby Mortals have ", Nearby, true, false, Some(Mortal)),
        ("Other Mortals have ", All, true, false, Some(Mortal)),
        ("Other Undead have ", All, true, false, Some(Undead)),
    ] {
        if let Some(body) = line.strip_prefix(prefix) {
            return Some(Grant { scope, other, allies, tribe, max_power: None, effect: Power(amount(body, " power.")) });
        }
    }
    None
}

fn emit_grant(g: Grant) -> String {
    let mut out = String::from(match g.scope {
        Scope::All => "minions()", Scope::Nearby => "nearby()", Scope::OuterRows => "outer_row_sites()",
    });
    if g.other { out.push_str(".other()"); }
    if g.allies { out.push_str(".allies()"); }
    else if g.scope == Scope::Nearby && g.tribe.is_none() { out.push_str(".minions()"); }
    if let Some(t) = g.tribe {
        write!(out, ".of_type({}_MINION_TYPE)", format!("{t:?}").to_uppercase()).unwrap();
    }
    if let Some(n) = g.max_power { write!(out, ".power_at_most({n})").unwrap(); }
    match g.effect {
        Effect::Control => out.push_str(".control()"),
        Effect::Power(n) => write!(out, ".gain_power({n})").unwrap(),
    }
    out
}

pub(super) fn ongoing_grants(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str("\npub fn minion_grants(card: CardId) -> &'static [crate::ongoing::Grant] {\n    use crate::ongoing::{nearby, minions, outer_row_sites};\n    match card.0 {\n");
    for (id, (c, slot)) in cards.iter().zip(slots).enumerate() {
        if c.kind != "Minion" { continue; }
        let mut grants: Vec<_> = slot.sources.iter().filter_map(|(_, b)| match b {
            Bound::Grant(g) => Some(*g), _ => None,
        }).collect();
        if grants.is_empty() && !c.text.lines().any(|l| crate::effects::single_draw(l).is_some()) { continue; }
        for (i, line) in c.text.lines().enumerate() {
            if line.is_empty() || slot.sources.iter().any(|(n,_)| *n == i)
                || crate::effects::single_draw(line).is_some()
                || printed_attributes(c, line).is_some() { continue; }
            panic!("review companion clause on {}: {line}", c.name);
        }
        if grants.is_empty() { continue; }
        grants.sort_by_key(|g| matches!(g.effect, Effect::Power(_)));
        let list = grants.into_iter().map(emit_grant).collect::<Vec<_>>().join(", ");
        writeln!(out, "        {id} => const {{ &[{list}] }}, // {}", c.name).unwrap();
    }
    out.push_str("        _ => &[],\n    }\n}");
}

#[test]
#[should_panic(expected = "review ongoing effect on Test minion")]
fn conditional_power_needs_review_before_it_can_become_a_flat_bonus() {
    let card: Card = serde_json::from_value(serde_json::json!({
        "name": "Test minion", "type": "Minion", "keywords": {}, "script": {},
        "text": "Other nearby allies have +1 power during your turn."
    })).unwrap();
    instructions(&card);
}

fn collection_requirement(text:&str)->[u64;4] {
    match text.split_once("Genesis → You may cast a ").expect("collection instruction").0 {
        "" => [0;4],
        "(A)(A) — " => [2,0,0,0],
        "(E)(E) — " => [0,2,0,0],
        "(F)(F) — " => [0,0,2,0],
        "(W)(W) — " => [0,0,0,2],
        _ => panic!("review collection threshold"),
    }
}

// Preserve the historical review wire format only at the display boundary.
fn pip_label(pips:[u64;4], sparse:bool)->Value {
    ELEMENTS.into_iter().zip(pips).filter(|(_,n)|!sparse || *n!=0)
        .map(|(e,n)|(e.to_owned(),Value::from(n))).collect()
}
fn collection_rules(cards: &[Card], out: &mut String) {
    out.push_str("    pub(crate) fn collection_genesis(self) -> Option<(&'static [Self], crate::cards::Thresholds)> {\n");
    out.push_str("        use crate::cards::Thresholds;\n        Some(match self.0 {\n");
    let mut seen = BTreeSet::new();
    for &(printed, choices) in super::declarations::COLLECTION_GENESIS {
        for (source,card) in cards.iter().enumerate().filter(|(_,card)|card.kind=="Site" && card.text==printed) {
        let site=&card.name;
        assert!(seen.insert(source), "duplicate Collection Genesis for {site}");
        let (_, effect) = cards[source].text.split_once("Genesis → You may cast a ")
            .unwrap_or_else(|| panic!("review Collection Genesis for {site}"));
        let subject = effect.strip_suffix(" from your collection to this site.")
            .unwrap_or_else(|| panic!("review Collection destination for {site}"));
        let requirement=collection_requirement(printed);
        // Validate the complete group without deriving offer order from catalogue order.
        let eligible = cards.iter().filter(|card| {
            card.kind == "Minion" && !token(card) && (card.name == subject
                || (choices.len() > 1 && card.name.strip_suffix(subject).is_some_and(|prefix| prefix.ends_with(' '))))
        }).map(|card| card.name.as_str()).collect::<BTreeSet<_>>();
        assert!(!choices.is_empty() && eligible.len() == choices.len()
            && eligible == choices.iter().copied().collect(),
            "review {subject} choices for {site}");
        let ids = choices.iter().map(|name| format!("named::{}", name.replace(' ', ""))).collect::<Vec<_>>();
        writeln!(out, "            {source} => (const {{ &[{}] }}, {}), // {site}", ids.join(", "), format_affinity(requirement)).unwrap();
        }
    }
    out.push_str("            _ if matches!(self.collection_entry(),Some(CollectionEntry::CastAlphaBeastHere {..})) => (Self::ALPHA_BEASTS, Thresholds::default()),\n");
    out.push_str("            _ => return None,\n        })\n    }\n");
}

use super::declarations::{Instruction, RandomRule, INSTRUCTIONS};

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Slots {
    sources: Vec<(usize, Bound)>,
    preventions: Option<u8>,
    random: Option<RandomRule>,
    reveals: [Option<Reveal>; 2],
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
enum SiteFilter { Beast, Evil }

#[derive(Debug, PartialEq, Eq)]
enum Bound {
    Aim(core_plans::ops::Aim),
    TakeThenBottom(u8),
    Delayed(delayed::ops::SleepUntilHurt),
    Sequence(usize),
    Resolution(usize),
    Cast(&'static [CastRule]),
    NextCast(SiteFilter),
    MarkedCast(u8, u8),
    TapSite,
    Require(Adjacent),
    When(Condition, Keyword),
    Grant(Grant),
    Direct(Instruction),
    Reveal(usize),
    Copy(super::declarations::EntryCopySpec),
}

impl RandomRule {
    fn method(self) -> &'static str {
        match self {
            Self::AllByBearerController => "controls_all_random",
            Self::OpposingByUnitController => "controls_opponent_random",
        }
    }
}

impl Slots {
    fn bind(&mut self, kind: &str, instruction: Instruction) -> Result<(), &'static str> {
        use RandomRule::*;
        match (kind, instruction) {
            ("Minion", Instruction::Lives(n)) => {
                let count = u8::try_from(n).ok().and_then(|n| n.checked_sub(1)).ok_or("invalid lives")?;
                if self.preventions.is_some() { return Err("duplicate lives"); }
                self.preventions = Some(count);
            }
            ("Minion", Instruction::Determine(rule @ OpposingByUnitController))
            | ("Artifact", Instruction::Determine(rule @ AllByBearerController)) => {
                if self.random.is_some() { return Err("duplicate random control"); }
                self.random = Some(rule);
            }
            _ => return Err("wrong source kind"),
        }
        Ok(())
    }
}

// Resolve a reviewed source once. Both the emitter and the analysis consume
// this binding. Keep unrelated native rules out of the authoring vocabulary.
fn authored(card: &Card, line: &str) -> Option<Bound> {
    let mut bound = if card.kind == "Magic" {
        let mut zone = delayed::bind(line).map(Bound::Delayed);
        for (text, plan) in LOOK_RULES {
            if line == *text {
                let rule = Bound::TakeThenBottom(delayed::lower_look(plan));
                assert!(zone.replace(rule).is_none(), "ambiguous zone rule on {}", card.name);
            }
        }
        if zone.is_none() {
            for (text, _) in LOOK_RULES {
                let prefix = text.split_inclusive('.').next().expect("empty look selector");
                assert!(!line.starts_with(prefix), "review spell look on {}", card.name);
            }
        }
        zone
    } else {
        None
    };
    if bound.is_some() {
        assert_eq!(card.text, line, "review zone companion on {}", card.name);
    }
    if card.text == line && matches!(card.kind.as_str(), "Magic" | "Site") {
        for (id, rule) in SEQUENCES.iter().enumerate() {
            if card.kind == rule.kind() && line == rule.text {
                assert!(bound.replace(Bound::Sequence(id)).is_none(), "ambiguous declaration on {}", card.name);
            }
        }
    }
    bound
}

fn instructions(card: &Card) -> Slots {
    let mut slots = Slots::default();
    for (i, line) in card.text.lines().enumerate() {
        let mut source = match (card.kind.as_str(), line) {
            ("Site", _) => NEXT_CASTS.iter().find(|(text,_)| line == *text).map(|(_,f)| Bound::NextCast(*f)),
            ("Avatar", MARKED_CAST) => Some(Bound::MarkedCast(3, 1)),
            ("Avatar", "Tap → Play or draw a site.") if !card.text.contains("Treasure Maps") => Some(Bound::TapSite),
            _ => None,
        };
        if let Some(rule) = authored(card, line) {
            assert!(source.replace(rule).is_none(), "conflicting instruction on {}", card.name);
        }
        if card.kind == "Minion" {
            if let Some(grant) = grant(card, line) {
                assert!(source.replace(Bound::Grant(grant)).is_none(), "conflicting grant on {}", card.name);
            }
            if let Some(plan) = aim::bind(line) {
                assert!(source.replace(Bound::Aim(plan)).is_none(), "conflicting aim on {}", card.name);
                assert!(!slots.sources.iter().any(|(_, b)| matches!(b, Bound::Aim(_))),
                    "multiple aimed abilities on {} require distinct choices", card.name);
            }
            for (id, &(text, _)) in DEFINITIONS.iter().enumerate() {
                if line == text {
                    assert!(source.replace(Bound::Resolution(id)).is_none());
                }
            }
            for &(text, rules) in MINION_CAST {
                if line == text { assert!(source.replace(Bound::Cast(rules)).is_none()); }
            }
            for &(text, rule) in ZERO_UNLESS_ADJACENT {
                if line == text {
                    assert!(!slots.sources.iter().any(|(_, b)| matches!(b, Bound::Require(_))),
                        "ambiguous adjacent power requirement on {}", card.name);
                    assert!(source.replace(Bound::Require(rule)).is_none());
                }
            }
            for &(text, condition, keyword) in CONDITIONAL_KEYWORDS {
                if line == text {
                    let binding = Bound::When(condition, keyword);
                    assert!(!slots.sources.iter().any(|(_, b)| *b == binding), "duplicate clause on {}", card.name);
                    assert!(source.replace(binding).is_none());
                }
            }
            for (index, (slot, (phase, prefix))) in slots.reveals.iter_mut().zip(REVEAL_PHASES).enumerate() {
                if let Some(body) = line.strip_prefix(prefix) {
                    assert!(slot.is_none(), "multiple {phase} reveals on {}: {line}", card.name);
                    assert!(source.replace(Bound::Reveal(index)).is_none(), "conflicting reveal on {}", card.name);
                    *slot = Some(reveal_top(body).unwrap_or_else(|| panic!("review {}: {line}", card.name)));
                }
            }
        }
        for &(kind, text, requirement) in super::declarations::ENTRY_COPY_RULES {
            if card.kind == kind && text == line {
                assert!(source.is_none() && !slots.sources.iter().any(|(_, b)| matches!(b, Bound::Copy(_))),
                    "duplicate copy source {} line {} {line}", card.name, i + 1);
                source = Some(Bound::Copy(requirement));
            }
        }
        for &(text, instruction) in INSTRUCTIONS {
            if line.starts_with(text) {
                assert_eq!(line, text, "unreviewed suffix on {} line {}", card.name, i + 1);
                assert!(source.is_none(), "multiple meanings for {} line {} {line}: {source:?}, {instruction:?}", card.name, i+1);
                source = Some(Bound::Direct(instruction));
                slots.bind(&card.kind, instruction).unwrap_or_else(|error| {
                    panic!("{} line {} {line:?} {instruction:?} conflicts with {slots:?}: {error}", card.name, i+1)
                });
            }
        }
        if let Some(binding) = source {
            assert!(!slots.sources.iter().any(|(_, other)| *other == binding && matches!(binding,
                Bound::NextCast(_) | Bound::MarkedCast(..) | Bound::TapSite)), "duplicate permission on {} line {}", card.name, i+1);
            slots.sources.push((i, binding));
        }
    }
    slots
}

pub fn bind_cards(cards: &[Card]) -> Vec<Slots> {
    cards.iter().map(instructions).collect()
}

// A split or repeated occurrence needs an explicit list of keys in printed order.
// Matching is local to one card. Ledger order is never an execution priority.
fn occurrence_rows(
    name: &str, line: &str, number: usize, rows: &[Clause<'_>], keys: &[&str],
    seen: &mut BTreeSet<String>,
) -> Vec<usize> {
    let key = |i: usize| format!("{}/{}", rows[i].hook, rows[i].ordinal);
    let indices: Vec<_> = if keys.is_empty() {
        let hits: Vec<_> = (0..rows.len()).filter(|&i| rows[i].clause == line).collect();
        assert_eq!(hits.len(), 1, "{name} line {number} needs an explicit mapping: {line} {:?}", hits.iter().copied().map(key).collect::<Vec<_>>());
        hits
    } else {
        keys.iter().map(|&k| {
            (0..rows.len()).find(|&i| key(i) == k)
                .unwrap_or_else(|| panic!("missing {name} {k} on line {number}"))
        }).collect()
    };
    let printed = indices.iter().map(|&i| {
        let cell = rows[i].clause;
        cell.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
            .map_or_else(|| cell.to_owned(), |s| s.replace("\"\"", "\""))
    }).collect::<Vec<_>>().join(" ");
    assert_eq!(printed, line, "incomplete mapping on {name} line {number}");
    for &i in &indices {
        assert!(seen.insert(key(i)), "reused {name} {} on line {number}", key(i));
    }
    indices
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Checkpoint {
    Genesis, Activated, Start, End, Death, AllyDeath, AfterMagic, AllyAttacked,
}
const CHECKPOINTS: &[(Checkpoint, &str)] = &[
    (Checkpoint::Genesis, "genesis"), (Checkpoint::Activated, "activated"),
    (Checkpoint::Start, "start"), (Checkpoint::End, "end"),
    (Checkpoint::Death, "death"), (Checkpoint::AllyDeath, "ally_death"),
    (Checkpoint::AfterMagic, "after_magic"), (Checkpoint::AllyAttacked, "ally_attacked"),
];

impl Slots {
    fn programs(&self) -> [Option<usize>; CHECKPOINTS.len()] {
        use super::declarations::resolutions::ops::Timing;
        use Checkpoint::*;
        let mut slots = [None; CHECKPOINTS.len()];
        for (_, bound) in &self.sources {
            let Bound::Resolution(id) = bound else { continue };
            let events: &[Checkpoint] = match DEFINITIONS[*id].1 {
                Program::OnTurn(Timing::Start, _) => &[Start],
                Program::OnTurn(Timing::End, _) => &[End],
                Program::OnTurn(Timing::StartAndEnd, _) => &[Start, End],
                Program::TapToFind(_) => &[Activated],
                Program::DeployAdjacent { also_on_death: true, .. } => &[Genesis, Death],
                Program::ReturnAtStart { .. } | Program::FromCollectionOnDeath { .. } => &[Death],
                Program::RiseOnAllyDeath { .. } => &[AllyDeath],
                Program::MayPushHereAfterMagic { .. } => &[AfterMagic],
                Program::MayReturnAttackedAllyHere { .. } => &[AllyAttacked],
                _ => &[Genesis],
            };
            for &event in events {
                assert!(slots[event as usize].replace(*id).is_none(), "overlapping resolution checkpoint");
            }
        }
        slots
    }
    pub(super) fn genesis_resolution(&self) -> Option<&'static str> {
        match DEFINITIONS[self.programs()[Checkpoint::Genesis as usize]?].1 {
            Program::TapToFind(_) | Program::OnTurn(..) => None,
            Program::Meet(_) | Program::ForwardStrike { .. } => Some("catalog::minion_flights::travel_genesis"),
            Program::DeployAdjacent { .. } => Some("catalog::minion_drags::deploy_adjacent"),
            Program::Find(_) => Some("catalog::genesis_zones::search_genesis"),
            _ => Some("catalog::minion_turn_choices::resolve_genesis"),
        }
    }

    pub(super) fn chooses_on_resolution(&self) -> bool {
        self.sources.iter().any(|(_, b)| matches!(b, Bound::Delayed(_)))
    }

    pub(super) fn zone_handler(&self) -> Option<String> {
        self.sources.iter().find_map(|(_, b)| match b {
            Bound::TakeThenBottom(n) => Some(format!("take_then_bottom::<TRACE, R, {n}>")),
            Bound::Delayed(_) => Some("run_delayed::<TRACE, R>".into()),
            _ => None,
        })
    }
}

#[test]
fn smaller_look_changes_the_bound_handler() {
    use crate::dsl::vocabulary::*;
    let declaration = spell().look(YourSpellbook, 3).take_one_into(YourHand).bottom_rest_in_any_order();
    let slot = Slots { sources: vec![(0, Bound::TakeThenBottom(delayed::lower_look(&declaration)))], ..Slots::default() };
    assert_eq!(slot.zone_handler().unwrap(), "take_then_bottom::<TRACE, R, 3>");
}


/// Bind one validated clause, keeping numeric characteristics separate from
/// the whole printing. Several clauses can share a card's keyword word.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Printed { Flag(u32), Range(u8), Movement(u8) }

fn printed_attributes(card: &Card, text: &str) -> Option<Vec<Printed>> {
    use Printed::*;
    let bits = keywords(card);
    let mut attrs = vec![];
    for part in text.split(", ") {
        let attr = match part.trim() {
            "Can't defend." | "Can't defend" => Flag(Keywords::CANNOT_DEFEND),
            "Can't defend or intercept." if bits & Keywords::CANNOT_INTERCEPT != 0 => {
                attrs.push(Flag(Keywords::CANNOT_INTERCEPT));
                Flag(Keywords::CANNOT_DEFEND)
            }
            "Can't move to defend." => Flag(Keywords::CANNOT_MOVE_TO_DEFEND),
            "Units attacked by Harrassing Ruffians can't be defended." => Flag(Keywords::CANNOT_BE_DEFENDED),
            "Airborne" => Flag(Keywords::AIRBORNE),
            "Burrowing" => Flag(Keywords::BURROWING),
            "Submerge" => Flag(Keywords::SUBMERGE),
            "Voidwalk" => Flag(Keywords::VOIDWALK),
            "Charge" => Flag(Keywords::CHARGE),
            "Immobile" => Flag(Keywords::IMMOBILE),
            "Lethal" => Flag(Keywords::LETHAL),
            "Stealth" => Flag(Keywords::STEALTH),
            "Ward" => Flag(Keywords::WARD),
            "Lance" => Flag(Keywords::LANCE),
            "Spellcaster" => Flag(Keywords::SPELLCASTER),
            "Waterbound" => Flag(Keywords::WATERBOUND),
            "Landbound" => Flag(Keywords::LANDBOUND),
            "Air Spellcaster" if card.keywords["spellcasterElement"] == "air" => Flag(Keywords::SPELLCASTER),
            "Fire Spellcaster" if card.elements.iter().any(|e| e.eq_ignore_ascii_case("fire")) => {
                Flag(Keywords::SPELLCASTER)
            }
            "Can't be targeted or damaged by magic." => Flag(Keywords::MAGIC_PROTECTED),
            "Can't drop artifacts." if card.kind == "Minion" => Flag(Keywords::UNIT_CANT_DROP),
            "Movement +1" => Movement(1),
            "Movement +2" => Movement(2),
            "Movement +3" => Movement(3),
            "Ranged" => Range(card.keywords["ranged"].as_u64()?.try_into().ok()?),
            "Ranged 2" => Range(2),
            "Ranged 3" => Range(3),
            _ => return None,
        };
        let valid = match attr {
            Flag(mask) => bits & mask != 0,
            Movement(n) => card.keywords["movement"].as_u64() == Some(n.into()),
            Range(n) => n > 0 && card.keywords["ranged"].as_u64() == Some(n.into()),
        };
        if !valid {
            return None;
        }
        attrs.push(attr);
    }
    Some(attrs)
}
fn printed_keyword_projection(card:&Card,text:&str)->Option<(String,&'static str)>{
    printed_attributes(card,text)?;
    Some((format!("printed: {}",text.split(", ").map(str::trim).collect::<Vec<_>>().join(", ")),"generated_cards"))
}

fn program_projection(
    ev: &crate::effects::ProgramEvidence,
    hook: &str,
    ordinal: &str,
) -> Option<(String, &'static str)> {
    if hook == "Cast" {
        if let Some(cp) = &ev.cast_program {
            return Some((format!("{cp} target={}", ev.domain), "CAST_PROGRAMS"));
        }
    }
    let idx = match hook {
        "Cast" => 0,
        "Genesis" => 1,
        "Deathrite" => 2,
        "StartOfTurn" | "StartTrigger" => 3,
        "EndOfTurn" => 4,
        "Static" => {
            let mut parts = Vec::new();
            if ev.static_extra_mana != 0 {
                parts.push(format!("static_extra_mana={}", ev.static_extra_mana));
            }
            if ev.aura_extra_mana != 0 {
                parts.push(format!("aura_extra_mana={}", ev.aura_extra_mana));
            }
            if ev.static_power != 0 {
                parts.push(format!("static_power={}", ev.static_power));
            }
            return (!parts.is_empty()).then(|| (parts.join(", "), "CARD_IR"));
        }
        _ => return None,
    };
    let ops = &ev.hooks[idx];
    if ops.is_empty() {
        return None;
    }
    let ord = ordinal.parse::<usize>().unwrap_or(0);
    let summary = if ops.len() == 1 {
        ops[0].clone()
    } else if ord < ops.len() {
        ops[ord].clone()
    } else {
        ops.join(", ")
    };
    Some((summary, "CARD_IR"))
}

fn timed_aura(card: &Card) -> Option<(&str, u8, &str)> {
    if card.kind != "Aura" { return None; }
    let (before, rest) = card.text.split_once("Lasts ")?;
    if !before.is_empty() && !before.ends_with(char::is_whitespace) { return None; }
    let (amount, after) = rest.split_once(" of your turns.")?;
    if after.contains("Lasts ") { return None; }
    Some((before, super::declarations::positive_amount(amount)?, after))
}

pub(crate) fn aura_duration(card: &Card) -> Option<u8> {
    timed_aura(card).map(|(_, turns, _)| turns)
}

pub(crate) fn aura_matches(card: &Card, pattern: &str) -> bool {
    match pattern.split_once("Lasts {turns} of your turns.") {
        None => card.kind == "Aura" && card.text == pattern,
        Some((prefix, suffix)) => timed_aura(card)
            .is_some_and(|(before, _, after)| before == prefix && after == suffix),
    }
}

const SEASONAL_RIVER_CLAUSE: &str = cards::AutumnRiver!(seasonal_river_clause);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SiteIncome { BackRow, AdjacentVoid, Shared, SharedWithWater, UniqueEnemyDead }

#[derive(Clone, Copy)]
enum SiteEndOfTurn {
    OccupiedLifeLoss(i16),
    SubmergeByTotalPower(i16),
}

fn site_end_of_turn(card: &Card, clause: &str) -> Option<SiteEndOfTurn> {
    if card.kind != "Site" { return None; }
    match clause {
        "\"Sites occupied by Evil have \"\"At the end of your turn, you lose 1 life.\"\"\""
            if card.text.contains("At the end of your turn, you lose 1 life.") => Some(SiteEndOfTurn::OccupiedLifeLoss(1)),
        "At the end of your turn, if minions atop this site total 5 or more power, submerge them."
            if card.text == clause => Some(SiteEndOfTurn::SubmergeByTotalPower(5)),
        _ => None,
    }
}

const SITE_INCOME_RULES: &[(SiteIncome, &str)] = &[
    cards::CaerleonUponUsk!(income),
    cards::TheColourOutOfSpace!(income),
    cards::Avalon!(income),
    cards::CityOfPlenty!(income),
    cards::MyrrhsTrophyRoom!(income),
];

fn unique_rule_tables() -> &'static [(&'static str, &'static [(&'static str, &'static str, &'static str)])] {
    use super::declarations as d;
    &[
        ("single_site_placement", d::SINGLE_SITE_PLACEMENTS),
        ("start_destroy_aura", d::START_DESTROY_AURAS),
        ("site_static_rule", d::SITE_STATIC_RULES),
        ("site_genesis_rule", d::SITE_GENESIS_RULES),
        ("water_aura_rule", d::WATER_AURA_RULES),
        ("site_board_rule", d::SITE_BOARD_RULES),
        ("unit_transport_ongoing", d::UNIT_TRANSPORT_ONGOING),
        ("casts_top_dragon_discount", d::CRADLE_ARTIFACTS),
        ("recasts_banished_dead_minion", d::DEATHSPEAKER_AVATARS),
        ("extends_surface_range", d::SURFACE_RANGE_SITES),
    ]
}

fn is_shared_mechanic(method: &str, value: &str) -> bool {
    if matches!(value, "AtlanteanFate" | "MidsummerFaerieMortal") {
        return false;
    }
    matches!(
        method,
        "site_income"
            | "is_seasonal_river"
            | "aura_summon_rule"
            | "aura_field_rule"
            | "movement_rules"
            | "deck_look_rule"
            | "death_life_rule"
            | "extends_surface_range"
            | "steps_after_ranged_strike"
            | "equipment_ranged_range"
            | "unit_transport"
            | "unit_transport_ongoing"
            | "attack_trigger"
            | "site_static_rule"
            | "site_activation"
            | "site_modifier"
            | "site_modifier_genesis"
            | "site_trigger"
            | "site_placement"
            | "artifact_activation"
            | "site_trigger_genesis"
            | "artifact_ability"
            | "minion_passive"
            | "minion_condition"
            | "minion_deathrite"
            | "site_board_rule"
            | "egg_rule"
            | "site_genesis_rule"
            | "unit_genesis"
            | "unit_activated"
            | "immediate_magic"
            | "magic_rule"
            | "unit_rule_ability"
            | "unit_rule_deathrite"
            | "hook_deathrite"
            | "hook_end_of_turn"
            | "combat_rule"
            | "permanent_static_rule"
            | "site_aura_static_rule"
            | "sentinel_trap_damage"
            | "minion_entry_rule"
            | "minion_trigger_rule"
            | "unit_projectile_rule"
            | "turn_choice_rule"
            | "genesis_zone_rule"
            | "search_rule"
            | "end_turn_policy"
            | "start_turn_policy"
            | "carried_by_beast"
            | "kill_trigger_policy"
            | "relic_discount"
            | "affinity_bonus"
            | "strike_damage_heals"
            | "required_cast_region"
            | "casts_minion_from_cemetery"
            | "printed_keywords"
            | "aura_duration"
            | "aura_behavior"
            | "omphalos_elements"
            | "casts_top_dragon_discount"
            | "recasts_banished_dead_minion"
            | "alternate_minion_cost"
            | "wall_rule"
            | "trap_damage"
            | "site_end_of_turn"
            | "start_destroy_aura"
            | "water_aura_rule"
            | "single_site_placement"
    )
}

fn explicit_split_clause(printed: &str, clause: &str) -> bool {
    const SPLITS: &[(&str, &[&str])] = &[
        (
            "(A) — Provides (2) instead but is destroyed when damaged.",
            &["(A) — Provides (2) instead", "but is destroyed when damaged."],
        ),
        (
            "(E) — Provides (2) instead but enemies can redirect damage dealt to this site to any unit.",
            &["(E) — Provides (2) instead", "but enemies can redirect damage dealt to this site to any unit."],
        ),
        (
            "(F) — Provides (2) instead but your opponent can cast minions to this site Stealthed.",
            &["(F) — Provides (2) instead", "but your opponent can cast minions to this site Stealthed."],
        ),
        (
            "Provides no mana, but if Arthur and Guinevere start your turn here, you win.",
            &["Provides no mana"],
        ),
        (
            "Flooded. Treat your opponent's cemetery as yours, and vice versa.",
            &["Flooded.", "Treat your opponent's cemetery as yours, and vice versa."],
        ),
        (
            "Genesis → You're on Death's Door until your next turn. Summon a dead minion here.",
            &["Genesis → You're on Death's Door until your next turn.", "Summon a dead minion here."],
        ),
        (
            "Banish this coin → Gain (1), or banish up to three cards from any cemetery.",
            &["Banish this coin → Gain (1)", "or banish up to three cards from any cemetery."],
        ),
    ];
    SPLITS.iter().any(|&(full, parts)| full == printed && parts.contains(&clause))
}

/// Bind one independent policy column. Other columns may match other paragraphs
/// on the same definition. Two matches in this column would discard an effect.
fn bind_policy<T: Copy>(
    card: &Card,
    rows: &[(&str, &'static str, T)],
) -> Option<(&'static str, T)> {
    let mut matches = rows.iter().filter(|&&(kind, text, _)| {
        card.kind == kind && (card.text == text || card.text.split("\n\n").any(|p| p == text))
    });
    let &(_, text, rule) = matches.next()?;
    assert!(matches.next().is_none(), "ambiguous {} on {}", std::any::type_name::<T>(), card.name);
    Some((text, rule))
}

/// Only the generated static lookup is linked into the engine.
fn emit_policy<'a, 'text, T: std::fmt::Debug>(
    out: &mut String,
    cards: &'a [Card],
    method: &str,
    ty: &str,
    bind: impl Fn(&'a Card) -> Option<(&'text str, T)>,
) {
    writeln!(out, "impl crate::cards::CardId {{ pub(crate) fn {method}(self)->Option<{ty}> {{ match self.0 {{").unwrap();
    for (id, card) in cards.iter().enumerate() {
        if let Some((_, op)) = bind(card) {
            writeln!(out, "    {id} => Some({ty}::{op:?}), // {}", card.name).unwrap();
        }
    }
    out.push_str("_ => None,\n} } }");
}

// Ledger joins printed paragraphs and escapes quoted TSV fields.
fn relic_discount_rule(card: &Card, line: &str) -> Option<String> {
    let (element, discount) = relic_discount_operands(card, line)?;
    let mask = match element {
        "elemental" => "Elements::AIR | Elements::EARTH | Elements::FIRE | Elements::WATER".into(),
        _ => format!("Elements::{}", element.to_ascii_uppercase()),
    };
    Some(format!("Ability::Relic(Relic::Discount {{ elements: {mask}, amount: {discount} }})"))
}

pub(super) fn relic_discount_operands<'a>(card: &Card, line: &'a str) -> Option<(&'a str, u16)> {
    if card.kind != "Artifact" || !card.text.lines().any(|l| l == line) {
        return None;
    }
    let (cost, body) = line.split_once(" → This turn, bearer's next ")?;
    let (element, amount) = body.split_once(" spell requires no threshold and costs ")?;
    let amount = amount.strip_suffix(" less to cast.").expect("review bearer discount duration");
    assert!(cost.strip_prefix("Sacrifice ").is_some_and(|name| card.name.starts_with(name)), "review sacrifice on {}", card.name);
    assert!(matches!(element, "Air" | "Earth" | "Fire" | "Water" | "elemental"),
        "review discount element on {}", card.name);
    let discount: u16 = match amount {
        "③" => 3,
        _ => amount.strip_prefix('(').and_then(|n| n.strip_suffix(')'))
            .and_then(|n| n.parse().ok()).expect("review bearer discount amount"),
    };
    Some((element, discount))
}

fn covers(instruction: &str, cell: &str) -> bool {
    let decoded;
    let text = if let Some(inner) = cell.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        decoded = inner.replace("\"\"", "\"");
        decoded.as_str()
    } else { cell };
    instruction.split_whitespace().eq(text.split_whitespace())
        || instruction.split("\n\n").any(|part| part == text)
}

fn declared_rule_projection(card: &Card, text: &str) -> Option<(String, &'static str, &'static str, &'static str)> {
    if let Some((target, caster, rule)) = targeted::bind(card)
        && (card.text == text || card.text.split("\n\n").any(|part| part == text)) {
        let description = if text == card.text {
            format!("{caster:?} → {target:?} → {rule:?}")
        } else {
            let key = if card.text.split_once("\n\n")?.0 == text { "Cast/0" } else { "Cast/1" };
            match targeted::part(card, key)? {
                targeted::Part::Permission => format!("Additional caster: {caster:?}"),
                targeted::Part::Effect => format!("{target:?} → {rule:?}"),
                targeted::Part::Cast => return None,
            }
        };
        return Some((description, "targeted", "authored program", "typed"));
    }
    if let Some((instruction,rule)) = minion_rule::bind(card) && covers(instruction,text) {
        return Some((format!("{rule:?}"), "minion_rule", "authored parameter", "typed"));
    }
    if let Some((instruction,rule)) = shot_rule::bind(card) && (covers(instruction,text) || instruction.split_once(". ").is_some_and(|(first,rest)| text == format!("{first}.") || text == rest)) {
        return Some((format!("{rule:?}"), "shot_rule", "authored parameter", "typed"));
    }
    if let Some((instruction,rule)) = shot_trigger::bind(card) && (covers(instruction,text) || instruction.lines().flat_map(|line|line.split_inclusive(". ")).any(|part|part.trim() == text)) {
        return Some((format!("{rule:?}"), "shot_trigger", "authored parameter", "typed"));
    }
    if let Some((instruction,rule)) = prompted_genesis::bind(card) && covers(instruction,text) {
        return Some((format!("{rule:?}"), "prompted_genesis", "authored parameter", "typed"));
    }
    if let Some((instruction,rule)) = entry_constraint::bind(card) && instruction.split(", ").last()==Some(text) {
        return Some((format!("{rule:?}"), "entry_constraint", "authored parameter", "typed"));
    }
    if let Some((instruction,rule)) = zone_plan::bind(card) && (covers(instruction,text) || instruction.split_inclusive(". ").any(|sentence| sentence.trim()==text)) {
        return Some((format!("{rule:?}"), "zone_plan", "authored parameter", "typed"));
    }
    for &(kind,printed,timing,effect) in super::declarations::SITE_AURA_END_TRIGGERS {
        if card.kind==kind && card.text==printed && covers(printed.rsplit("\n\n").next()?,text) {
            return Some((format!("{timing} → {effect}"),"site_aura_end_trigger","authored program","typed"));
        }
    }
    for &(kind,printed,placement) in super::declarations::SINGLE_SITE_PLACEMENTS {
        if card.kind==kind && card.text==printed && (
            covers(printed.split("\n\n").next()?,text) && (text.starts_with("Conjure atop") || placement == "NearbySite")
            || text == "Conjure to a single site." && printed.starts_with("Conjure to a single site. ")
        ) {
            return Some((placement.into(),"single_site_placement","authored parameter","typed"));
        }
    }
    if let Some((instruction,rule)) = terrain_rule::bind(card) && covers(instruction,text) {
        return Some((format!("{rule:?}"), "terrain_rule", "authored parameter", "typed"));
    }
    for (method,table) in [("aura_behavior",super::declarations::AURA_BEHAVIORS)] {
        for &(kind,printed,rule) in table {
            if card.kind==kind && card.text==printed && rule==super::declarations::AuraBehaviorSpec::CombatShield && printed.split_once(". ").is_some_and(|(first,_)|text==format!("{first}.")) {
                return Some((rule.to_string(),method,"authored parameter","typed"));
            }
            if rule==super::declarations::AuraBehaviorSpec::CombatShield && card.kind==kind && card.text==printed && printed.lines().next()==Some(text) {
                return Some((rule.to_string(),method,"authored parameter","typed"));
            }
        }
    }
    if let Some((instruction,rule)) = battle_rule::bind(card) && (covers(instruction,text) || instruction.split_once(". ").is_some_and(|(first,rest)|text==format!("{first}.")||(text==rest && first.starts_with("May be cast"))||first.strip_prefix("Airborne, ").is_some_and(|body|Some(body)==text.strip_suffix('.')))) {
        return Some((format!("{rule:?}"), "battle_rule", "authored parameter", "typed"));
    }
    if let Some((instruction,rule)) = permanent_rule::bind(card) && (covers(instruction,text) || instruction.split_once(". ").is_some_and(|(first,rest)|text==format!("{first}.")||text==rest)) {
        return Some((format!("{rule:?}"), "permanent_rule", "authored parameter", "typed"));
    }
    if let Some((instruction,rule)) = equipment_rule::bind(card) && covers(instruction,text) && !text.starts_with("At the end of each player") {
        return Some((format!("{rule:?}"), "equipment_rule", "authored parameter", "typed"));
    }
    if let Some((instruction,rule)) = encounter_rule::bind(card) && (covers(instruction,text) || instruction.lines().any(|line| {
        let line=line.strip_prefix("Lance. ").unwrap_or(line);
        line==text || line.split_once(". ").is_some_and(|(first,rest)|text==format!("{first}.")||text==rest)
    })) {
        return Some((format!("{rule:?}"), "encounter_rule", "authored parameter", "typed"));
    }
    if let Some(meaning) = allocations::projection(card, text) {
        return Some((meaning, "allocation", "authored program", "typed"));
    }
    if let Some(meaning) = borrowing::projection(card, text) {
        return Some((meaning, "borrowing", "authored program", "typed"));
    }
    if let Some((meaning, method)) = layers::projection(card, text) {
        return Some((meaning, method, "authored parameter", "typed"));
    }
    if let Some((meaning, method)) = prevention::projection(&card.kind, text) {
        return Some((meaning, method, "authored parameter", "typed"));
    }
    let classify = |meaning: String, method: &'static str, value: &str| {
        if is_shared_mechanic(method, value) {
            (meaning, method, "shared rule", "typed")
        } else {
            (meaning, method, "card dispatch", "dispatch")
        }
    };
    let trimmed = text.trim();
    if let Some((clause,rule,draw))=redirect_binding(card)
        && (trimmed==clause || draw && trimmed==REDIRECT_DRAW) {
        return Some((format!("{rule:?} draw_on_death={draw}"), "printed_redirection","authored parameter","typed"));
    }
    if trimmed==card.text && let Some(op)=transformation(card) {
        return Some((format!("{op:?}"), "site_transform", "authored parameter","typed"));
    }
    if trimmed==card.text && let Some(op)=crate::effects::genesis_draw(card) {
        return Some((format!("DrawCounted({op:?})"),"genesis_draw","authored program","typed"));
    }
    if let Some((target, op)) = super::declarations::depth_cast(card) && trimmed == card.text {
        return Some((format!("{target:?} => {op:?}"), "depth_cast", "authored program", "typed"));
    }
    if card.kind == "Minion" && trimmed == "Can't be moved by force." && card.clause(trimmed)
        && keywords(card) & (1 << 23) != 0 {
        return Some(("Keywords::IMMUNE_TO_FORCED_MOVEMENT".into(), "printed_keywords", "printed attribute", "typed"));
    }

    if card.kind == "Site" {
        for &(condition, clause) in SITE_INCOME_RULES {
            if trimmed == clause && card.clause(clause) {
                return Some(classify(format!("SiteIncome::{condition:?}"), "site_income", &format!("{condition:?}")));
            }
        }
        if trimmed == SEASONAL_RIVER_CLAUSE && card.clause(SEASONAL_RIVER_CLAUSE) {
            return Some(classify("is_seasonal_river=true".into(), "is_seasonal_river", "true"));
        }
    }
    for (method, rules) in [
        ("aura_summon_rule", super::declarations::AURA_SUMMON_RULES),
        ("aura_field_rule", super::declarations::AURA_FIELD_RULES),
    ] {
        for &(kind, clause, rule) in rules {
            if card.kind == kind && trimmed == clause && card.clause(clause) {
                return Some(classify(format!("AuraFieldRule::{rule}"), method, rule));
            }
        }
    }
    for &(kind, clause, rule) in super::declarations::MOVEMENT_RULES {
        if card.kind == kind && trimmed == clause && card.clause(clause) {
            return Some(classify(format!("MovementRule::{rule}"), "movement_rules", "typed"));
        }
    }
    if card.kind == "Site" && trimmed == card.text {
        for &(rule, text) in SITE_GENESIS_SIMPLE_RULES {
            if trimmed == text {
                return Some((format!("Rule::{rule}"), "site_genesis", "shared rule", "typed"));
            }
        }
        if trimmed == REACTIVATE_DESERT_GENESIS_TEXT {
            return Some(("reactivates_desert_genesis=true".into(), "reactivates_desert_genesis", "shared rule", "typed"));
        }
        if let Some(kind) = paid_token_rule(card) {
            return Some((format!("Rule::PaidToken(PaidToken::{kind})"), "site_genesis", "shared rule", "typed"));
        }
        if let Some(value) = temp_genesis_affinity_rule(card) {
            return Some((format!("Thresholds({})", pip_label(value,false)), "temporary_genesis_affinity", "shared rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::SITE_MODIFIER_RULES {
        if card.kind == kind && card.text == printed && (trimmed == printed || explicit_split_clause(printed, trimmed)) {
            return Some(classify(spec.emit(), "site_modifier", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::SITE_MODIFIER_GENESIS_RULES {
        if card.kind == kind && card.text == printed && (trimmed == printed || explicit_split_clause(printed, trimmed)) {
            return Some(classify(spec.emit(), "site_modifier_genesis", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::SITE_TRIGGER_RULES {
        if card.kind == kind && card.text == printed && (trimmed == printed || explicit_split_clause(printed, trimmed)) {
            return Some(classify(spec.emit(), "site_trigger", "typed"));
        }
    }
    if let Some(placement) = super::declarations::site_placement(card)
        && covers(&card.text, trimmed)
    {
        return Some(classify(format!("SitePlacement::{placement}"), "site_placement", "typed"));
    }
    for &(name, printed, activation) in super::declarations::ARTIFACT_ACTIVATIONS {
        if card.kind=="Artifact" && card.text==printed && activation.equipment() {
            let quotation=printed.split_once(['"','“']).map(|(_,body)|body.trim_end_matches(['"','”']));
            if covers(printed,text) || quotation==Some(text) || printed.split_once(" and has ").is_some_and(|(grant,ability)|grant==text||covers(&format!("and has {ability}"),text)) {
                return Some((activation.emit(),"artifact_activation","authored parameter","typed"));
            }
        }
        if card.kind == "Artifact" && card.name == name && card.text == printed && (trimmed == printed || explicit_split_clause(printed, trimmed)) {
            return Some(classify(activation.emit(), "artifact_activation", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::SITE_TRIGGER_GENESIS_RULES {
        if card.kind == kind && card.text == printed && trimmed == printed {
            return Some(classify(spec.emit(), "site_trigger_genesis", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::ARTIFACT_RULES {
        if card.kind == kind && card.text == printed && trimmed == printed {
            return Some(classify(spec.emit(), "artifact_ability", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::MINION_PASSIVE_RULES {
        if card.kind == kind && (card.text == printed || card.text.lines().any(|l| l == printed)) && covers(printed,trimmed) {
            return Some(classify(spec.emit(), "minion_passive", "typed"));
        }
    }
    if let Some((line, spec)) = super::declarations::minion_deathrite(card)
        && trimmed.starts_with("Deathrite →") && covers(line, trimmed)
    {
        return Some(classify(spec.emit(), "minion_deathrite", "typed"));
    }
    for &(kind, printed, spec) in super::declarations::MINION_CONDITION_RULES {
        if card.kind == kind && (card.text == printed || card.text.lines().any(|l| l == printed)) && covers(printed,trimmed) {
            return Some(classify(spec.emit(), "minion_condition", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::UNIT_GENESIS_RULES {
        let charge_prefixed = trimmed.strip_prefix("Charge ") == Some(printed)
            && card.text.lines().any(|l| l == "Charge");
        if card.kind == kind
            && (card.text == printed && trimmed == printed
                || card.text.lines().any(|l| l == printed) && (trimmed == printed || charge_prefixed))
        {
            return Some(classify(spec.emit(), "unit_genesis", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::UNIT_ACTIVATED_RULES {
        let ward_prefixed = trimmed.strip_prefix("Ward ") == Some(printed)
            && card.text.lines().any(|l| l == "Ward");
        if card.kind == kind
            && (card.text == printed && trimmed == printed
                || card.text.lines().any(|l| l == printed) && (trimmed == printed || ward_prefixed))
        {
            return Some(classify(spec.emit(), "unit_activated", "typed"));
        }
    }
    for &(printed, _, spec) in super::declarations::IMMEDIATE_MAGIC_RULES {
        if card.kind == "Magic" && card.text == printed && trimmed == printed {
            return Some(classify(spec.emit(), "immediate_magic", "typed"));
        }
    }
    if let Some((target,rule)) = magic::bind(card) && trimmed == card.text {
        return Some(classify(format!("{target:?} → {rule:?}"), "magic_rule", "typed"));
    }
    for &(kind, printed, spec) in super::declarations::UNIT_RULE_ABILITIES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "unit_rule_ability", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::UNIT_RULE_DEATHRITES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "unit_rule_deathrite", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::HOOK_DEATHRITE_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "hook_deathrite", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::HOOK_END_OF_TURN_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "hook_end_of_turn", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::COMBAT_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "combat_rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::PERMANENT_STATIC_RULES {
        if card.kind == kind && card.text.lines().any(|l| l.trim() == printed && l.trim() == trimmed) {
            return Some(classify(spec.emit(), "permanent_static_rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::SITE_AURA_STATIC_RULES {
        let cursed_split = card.text == printed
            && (trimmed == "Artifacts here can't be dropped"
                || trimmed == "and each deals 1 damage to its bearer at the end of each turn.");
        if card.kind == kind && (card.text.lines().any(|l| l == printed && l == trimmed) || cursed_split) {
            return Some(classify(spec.emit(), "site_aura_static_rule", "typed"));
        }
    }
    for &(kind, printed, dmg) in super::declarations::SENTINEL_TRAP_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some((format!("sentinel_trap_damage=Some({dmg})"), "sentinel_trap_damage", "authored parameter", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::MINION_ENTRY_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "minion_entry_rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::MINION_TRIGGER_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "minion_trigger_rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::UNIT_PROJECTILE_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "unit_projectile_rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::TURN_CHOICE_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "turn_choice_rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::GENESIS_ZONE_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "genesis_zone_rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::SEARCH_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(classify(spec.emit(), "search_rule", "typed"));
        }
    }
    if let Some(spec) = super::declarations::turn_binding(super::declarations::END_TURN_POLICY_RULES, card, trimmed) {
        return Some(classify(spec.emit(), "end_turn_policy", "typed"));
    }
    if let Some(spec) = super::declarations::turn_binding(super::declarations::START_TURN_POLICY_RULES, card, trimmed) {
        return Some(classify(spec.emit(), "start_turn_policy", "typed"));
    }
    for &(kind, printed) in super::declarations::CARRIED_BY_BEAST_RULES {
        if card.kind == kind && card.text.lines().any(|l| l == printed && l == trimmed) {
            return Some(("carried_by_beast=true".into(), "carried_by_beast", "shared rule", "typed"));
        }
    }
    for &(kind, printed, spec) in super::declarations::KILL_TRIGGER_POLICY_RULES {
        if card.kind == kind && card.text.contains(printed) && trimmed == printed {
            return Some(classify(spec.emit(), "kill_trigger_policy", "typed"));
        }
    }
    if card.kind == "Minion" && trimmed == "Bluecap Knockers’ site can't be moved, destroyed, or modified." && card.text.lines().any(|l| l == trimmed) {
        return Some(("protects_own_site=true".into(), "protects_own_site", "shared rule", "typed"));
    }
    if let Some(rule) = relic_discount_rule(card, trimmed) {
        return Some((rule, "relic_discount", "authored parameter", "typed"));
    }
    if let Some((_, rule)) = super::declarations::strikes(card).find(|(line,_)| *line == trimmed) {
        return Some((format!("{rule:?}"), rule.method(), "authored parameter", "typed"));
    }
    if card.kind == "Minion" && card.required_region() == Some("underground")
        && card.has(crate::dsl::traits::Property::CastFromCemetery)
        && trimmed == "Must be cast burrowed, but may be cast from the cemetery." && card.clause(trimmed)
    {
        return Some(("required_cast_region=Some(Region::Underground), casts_minion_from_cemetery=true".into(), "required_cast_region", "authored parameter", "typed"));
    }
    if let Some(r) = card.required_region() {
        let (expected_text, region) = match r {
            "underwater" => ("Must be cast submerged.", "Region::Underwater"),
            "underground" => ("Must be cast burrowed.", "Region::Underground"),
            "surface" => ("Must be cast on the surface.", "Region::Surface"),
            "void" => ("Must be cast in the void.", "Region::Void"),
            _ => ("", ""),
        };
        if !expected_text.is_empty() && trimmed == expected_text && card.clause(trimmed) {
            return Some((format!("required_cast_region=Some({region})"), "required_cast_region", "authored parameter", "typed"));
        }
    }
    if card.kind == "Minion"
        && card.has(crate::dsl::traits::Property::CastFromCemetery)
        && trimmed == "May be cast from your cemetery."
        && card.clause(trimmed)
    {
        return Some(("casts_minion_from_cemetery=true".into(), "casts_minion_from_cemetery", "authored parameter", "typed"));
    }
    if card.kind == "Minion"
        && trimmed == "Charge, Can't attack sites"
        && card.clause(trimmed)
        && set(&card.keywords["charge"])
        && card.has(crate::dsl::traits::Property::CantAttackSites)
    {
        return Some(("Keywords::CHARGE | Keywords::CANT_ATTACK_SITES".into(), "printed_keywords", "printed attribute", "typed"));
    }
    if let Some((line, bonus)) = super::declarations::bearer_movement(card) && trimmed == line {
        return Some((format!("ArtifactAbility::BearerMovementBonus {{ bonus: {bonus} }}"), "artifact_ability", "shared rule", "typed"));
    }
    if let Some(turns) = aura_duration(card) && trimmed == format!("Lasts {turns} of your turns.") {
        return Some((format!("aura_duration={turns}"), "aura_duration", "authored parameter", "typed"));
    }
    if card.kind == "Aura" {
        for &(_, printed, rule) in super::declarations::AURA_BEHAVIORS {
            let flat = rule.to_string().split_whitespace().collect::<Vec<_>>().join(" ");
            if aura_matches(card, printed) && (
                covers(&card.text, trimmed)
                || printed.contains(trimmed) && (
                    trimmed == "Minions occupying affected sites lose Airborne and are Immobile."
                    || trimmed == "When the star falls, you may summon a minion from your hand atop an affected site."
                    || trimmed == "It strikes each other unit where it lands."
                    || trimmed == "At the end of your turn, summon a Foot Soldier token to each affected enemy site with no units."
                    || trimmed == "At the end of your turn, deal 3 damage to a random unit atop affected sites, then you may move Thunderstorm one step."
                )
            ) {
                return Some((format!("Behavior::{flat}"), "aura_behavior", "authored parameter", "typed"));
            }
        }
        if trimmed == "At the end of your turn, summon a Foot Soldier token to each affected enemy site with no units." && card.text.replace('\n', " ").contains(trimmed) {
            return Some(("Behavior::EndTurn(SummonAtEachEmptyEnemySite(named::FootSoldier), Finish)".into(), "aura_behavior", "authored parameter", "typed"));
        }
        for &(_, printed, variant) in super::declarations::START_DESTROY_AURAS {
            if card.text == printed && covers(printed, trimmed) && trimmed.starts_with("At the start of your turn, destroy ") {
                return Some((format!("StartDestroyAura::{variant}"), "start_destroy_aura", "shared rule", "typed"));
            }
        }
        if trimmed == "At the start of your turn, deal damage to each unit at affected sites, then destroy everything in this square: 5 at its site, 3 at each orthogonally adjacent site, and 1 at each diagonally adjacent site." && card.text.contains(trimmed) {
            return Some(("aura_turn::rite_of_eruption(5, 3, 1)".into(), "aura_behavior", "authored parameter", "typed"));
        }
        for &(_, printed, rule) in super::declarations::WATER_AURA_RULES {
            if card.text == printed && covers(printed, trimmed) {
                return Some((format!("WaterAuraRule::{rule}"), "water_aura_rule", "shared rule", "typed"));
            }
        }
        if let Some(rule) = super::declarations::wall_rule(card)
            && (covers(&card.text, trimmed)
                || card.text.split("\n\n").any(|line| covers(line, trimmed)))
        {
            return Some((format!("WallRule::{rule}"), "wall_rule", "shared rule", "typed"));
        }
        if (trimmed == "Mortals here are disabled and each give +1 power to all Faeries here." || trimmed == "Dispel if there are no Faeries here.") && card.text == "Mortals here are disabled and each give +1 power to all Faeries here. Dispel if there are no Faeries here." {
            return Some(("AuraFieldRule::MidsummerFaerieMortal".into(), "aura_field_rule", "shared rule", "typed"));
        }
    }
    if card.kind == "Site" && trimmed == "Can't be moved, destroyed, or modified." && card.text == trimmed {
        return Some(("SiteBoardRule::Immutable".into(), "site_board_rule", "shared rule", "typed"));
    }
    if let Some((printed,rule)) = damage_trap(card) && printed == trimmed {
        return Some((format!("{rule:?}"), "trap_damage", "authored parameter", "typed"));
    }
    if let Some(policy) = site_end_of_turn(card, trimmed) {
        let meaning = match policy {
            SiteEndOfTurn::OccupiedLifeLoss(loss) => format!("site_end_of_turn::defiler_spire({loss})"),
            SiteEndOfTurn::SubmergeByTotalPower(power) => format!("site_end_of_turn::thin_ice({power})"),
        };
        return Some((meaning, "site_end_of_turn", "shared rule", "typed"));
    }
    for &(_, printed, mask) in super::declarations::OMPHALOS_ELEMENTS {
        if card.kind == "Artifact" && card.text == printed && covers(printed, trimmed) {
            return Some((format!("omphalos_elements={mask}"), "omphalos_elements", "shared rule", "typed"));
        }
    }
    for &(_, printed, _) in super::declarations::CRADLE_ARTIFACTS {
        if card.kind == "Artifact" && card.text == printed && covers(printed, trimmed) {
            return Some(("casts_top_dragon_discount=true".into(), "casts_top_dragon_discount", "shared rule", "typed"));
        }
    }
    for &(_, printed, _) in super::declarations::DEATHSPEAKER_AVATARS {
        if card.kind == "Avatar" && card.text == printed && covers(printed, trimmed) {
            return Some(("recasts_banished_dead_minion=true".into(), "recasts_banished_dead_minion", "shared rule", "typed"));
        }
    }
    if card.kind == "Artifact" && trimmed == "Spellcaster bearer may cast minion spells for (5), ignoring threshold." && card.text == trimmed {
        return Some(("alternate_minion_cost=5 (ignore threshold)".into(), "alternate_minion_cost", "shared rule", "typed"));
    }
    if let Some(v) = card.affinity() {
        let provides_match = match trimmed {
            "Provides (F)" => v[2] == 1,
            "Provides (A)" => v[0] == 1,
            "Provides (E)" => v[1] == 1,
            "Provides (W)" => v[3] == 1,
            "You have an additional (E)(F)(W)(A)." => v == [1;4],
            "This site provides an additional (1) and (E)(F)(W)(A)." => {
                v == [1;4]
                    && crate::effects::income(card).0 == 1
            }
            _ => false,
        };
        if provides_match && card.text.lines().any(|l| l == trimmed) {
            let label = if trimmed.contains("additional (1)") {
                format!("static_extra_mana=1, affinity_bonus={}", format_affinity(v))
            } else {
                format!("affinity_bonus={}", format_affinity(v))
            };
            return Some((label, "affinity_bonus", "authored parameter", "typed"));
        }
    }
    for &(kind, printed, policy) in super::declarations::UNIT_TRANSPORTS {
        if card.kind == kind && card.text == printed
            && (printed.lines().last() == Some(trimmed) || printed.replace("\n\n", " ") == trimmed) {
            let policy = format!("{policy:?}");
            return Some(classify(format!("UnitTransport::{policy}"), "unit_transport", &policy));
        }
    }
    for &(kind, printed, value) in super::declarations::SITE_ACTIVATION_RULES {
        if card.kind == kind && card.text == printed && trimmed == printed {
            let value = value.to_string();
            return Some(classify(format!("site_activation={value}"), "site_activation", &value));
        }
    }
    for &(kind, printed, rule) in super::declarations::DEATH_LIFE_RULES {
        if card.kind == kind && card.text == printed && trimmed == printed {
            let value = rule.to_string();
            return Some(classify(format!("death_life_rule={value}"), "death_life_rule", &value));
        }
    }
    for &(kind, printed, policy) in super::declarations::DECK_LOOK_RULES {
        if card.kind == kind && card.text == printed && trimmed == printed {
            return Some(classify(format!("deck_look_rule={policy}"), "deck_look_rule", "typed"));
        }
    }
    for &(method, table) in unique_rule_tables() {
        for &(kind, printed, value) in table {
            if card.kind == kind && card.text == printed && (trimmed == printed) {
                return Some(classify(format!("{method}={value}"), method, value));
            }
        }
    }
    for &(kind, printed, life_delta) in super::declarations::EGG_RULES {
        if card.kind == kind && card.text == printed && trimmed == printed {
            let value = format!("Egg {{ life_delta: {life_delta} }}");
            return Some(classify(format!("egg_rule={value}"), "egg_rule", &value));
        }
    }
    for &(kind, printed, range) in super::declarations::EQUIPMENT_RANGED_RANGE {
        if card.kind == kind && card.text == printed && (trimmed == printed
            || trimmed == "Bearer has Ranged" && printed.starts_with("Bearer has Ranged and ")) {
            return Some(classify(format!("equipment_ranged_range={range}"), "equipment_ranged_range", &range.to_string()));
        }
    }
    None
}

#[path="abstract_rules.rs"]
mod abstract_rules;
pub fn pilot_review(cards:&[Card], bindings:&[Slots], ledger:&str, index:&str, evidence:&[crate::effects::ProgramEvidence])->String {
    review_and_analysis(cards,bindings,ledger,index,evidence).0
}
pub fn review_and_analysis(
    cards: &[Card],
    bindings: &[Slots],
    ledger: &str,
    index: &str,
    evidence: &[crate::effects::ProgramEvidence],
) -> (String,String,String) {
    let index: Value = serde_json::from_str(index).unwrap();
    let owners = index["clauses"].as_array().unwrap();
    let (pilot, rows, audit) = project(cards,bindings,app_clauses(ledger),owners,evidence);
    let mut wire = String::new();
    for row in rows {
        writeln!(wire, "{}", serde_json::to_string(&row).unwrap()).unwrap();
    }
    (pilot, wire, audit)
}

#[derive(Default, Debug)]
pub(crate) struct Clause<'a> {
    pub card: &'a str,
    pub hook: &'a str,
    pub ordinal: &'a str,
    pub clause: &'a str,
    pub rulings: &'a str,
    pub source: &'a str,
    pub route: &'a str,
    pub handler: &'a str,
    pub policy: &'a str,
    pub checkpoint: &'a str,
    pub scenarios: &'a str,
}

pub(crate) fn app_clauses(ledger: &str) -> impl Iterator<Item=Clause<'_>> {
    ledger.lines().skip(1).map(|line| {
        let fields: Vec<_> = line.split('\t').collect();
        Clause {
            card: fields[1],
            hook: fields[2],
            ordinal: fields[3],
            clause: fields[4],
            rulings: fields[6],
            source: fields[8],
            route: fields[10],
            handler: fields[11],
            policy: fields[12],
            checkpoint: fields[13],
            scenarios: fields[14],
        }
    })
}

pub(crate) fn project<'a>(
    cards: &[Card],
    bindings: &[Slots],
    ledger: impl IntoIterator<Item=Clause<'a>>,
    owners: &[Value],
    evidence: &[crate::effects::ProgramEvidence],
) -> (String, Vec<crate::domain::Ability>, String) {
    let mut families = std::collections::BTreeMap::new();
    let mut analysis = Vec::new();
    assert_eq!(cards.len(), evidence.len());

    let mut out = String::from("card\tkind\tline\tinstruction\tkey\trulings\tmeaning\tgenerated\tcheckpoint\tpolicy\tnative\tclause_index_owner\ttests\troute\tdisposition\tstatus\n");
    assert_eq!(cards.len(), bindings.len());
    let mut by_card = std::collections::BTreeMap::<_, Vec<_>>::new();
    for row in ledger {
        by_card.entry(row.card).or_default().push(row);
    }
    let mut tracked: Vec<_> = cards.iter().zip(bindings).zip(evidence).collect();
    tracked.sort_by_key(|((card, _), _)| &card.name);
    for ((card, slots), ev) in tracked {
        let name = &card.name;
        let rows = by_card.remove(name.as_str()).unwrap_or_default();
        if rows.is_empty() {
            abstract_rules::base(&mut analysis,card);
            assert!(
                card.text.trim().is_empty(),
                "card {name} has no clause rows but non-empty ability text: {:?}",
                card.text
            );
            writeln!(out, "{name}\t{}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\tno clause\tno clause",card.kind).unwrap();
        }
        let mut seen = BTreeSet::new();
        let mut entries = Vec::new();
        for (i, line) in card.text.lines().enumerate().filter(|(_, s)| !s.is_empty()) {
            let source = slots.sources.iter().find(|(n,_)| *n == i).map(|(_,v)| v);
            let (meaning, generated, disposition) = match source {
                Some(Bound::Aim(plan)) => (format!("{plan:?}"), "aim".into(), "authored parameter"),
                Some(Bound::Direct(Instruction::Lives(n))) =>
                    (format!("{n} lives, {} preventions per occurrence", slots.preventions.unwrap()), "death_preventions".to_owned(), "authored parameter"),
                Some(Bound::Direct(Instruction::Determine(rule))) =>
                    (format!("{rule:?} while active"), rule.method().to_owned(), "shared rule"),
                Some(Bound::Reveal(phase)) =>
                    (emit_reveal(slots.reveals[*phase].as_ref().unwrap()), format!("{}_reveal", REVEAL_PHASES[*phase].0), "authored parameter"),
                Some(Bound::Resolution(id)) => (format!("{:?}", DEFINITIONS[*id].1), "resolution".into(), "authored program"),
                Some(Bound::Sequence(id)) => (format!("{:?}", SEQUENCES[*id].first), "sequence".into(), "authored program"),
                Some(Bound::Cast(rules)) => (format!("{rules:?}"), "cast permissions".into(), "shared rule"),
                Some(Bound::NextCast(filter)) => (format!("Next {filter:?} cast here this turn costs one less and ignores threshold"), "NextCast".into(), "shared rule"),
                Some(Bound::TapSite) => ("Tap to play or draw a site".into(), "avatar_site_action".into(), "shared rule"),
                Some(Bound::MarkedCast(squares, discount)) => (format!("Mark {squares} random squares on setup; once per turn cast a minion to one for {discount} less"), "marked_cast_policy".into(), "shared rule"),
                Some(Bound::Require(r)) =>
                    (format!("Zero power unless adjacent to allied {r:?}"), "zero_unless_adjacent".into(), "shared rule"),
                Some(Bound::When(c, k)) =>
                    (format!("{k:?} while {c:?}"), "conditional_keywords".into(), "shared rule"),
                Some(Bound::Grant(g)) if line == super::declarations::VERTICAL_WRAP_CLAUSE =>
                    (format!("Allies wrap vertically; {:?} {:?} other={} allies={}", g.effect, g.scope, g.other, g.allies),
                     "minion_grants+allies_wrap_vertical".into(), "shared rule"),
                Some(Bound::Grant(g)) =>
                    (format!("{:?} {:?} other={} allies={} {:?} max={:?}", g.effect, g.scope, g.other, g.allies, g.tribe, g.max_power),
                     "minion_grants".into(), "shared rule"),
                Some(Bound::Copy(requirement)) =>
                    (format!("CopySource::{requirement:?}"), "entry_copy_rule".into(), "shared rule"),
                Some(Bound::TakeThenBottom(n)) =>
                    (format!("Look at up to {n} spells"), "take_then_bottom".into(), "shared rule"),
                Some(Bound::Delayed(program)) =>
                    (format!("Sleep until hurt: {:?}", program.choose), "delayed_program".into(), "guarded search"),
                None => continue,
            };
            let line = match (source, line) {
                (Some(Bound::Cast(_)), "Voidwalk. Must be cast to a corner.") => "Must be cast to a corner.",
                _ => line,
            };
            let resolution_keys;
            let keys: &[&str] = match source {
                Some(Bound::Resolution(id)) => {
                    resolution_keys = DEFINITIONS[*id].1.fragments().iter().map(|&(key, _)| key).collect::<Vec<_>>();
                    &resolution_keys
                }
                Some(Bound::Sequence(id)) => SEQUENCES[*id].keys(),
                Some(Bound::MarkedCast(..)) => &["Setup/0", "Static/0"],
                Some(Bound::TakeThenBottom(_)) => &["Cast/0", "Cast/1"],
                Some(Bound::Delayed(program)) => program.keys(),
                _ => &[],
            };
            // The paired form fragments omit the terminal punctuation in the ledger.
            let fragments = if keys == ["Triggered/0", "Triggered/1"] {
                line.strip_suffix('.').unwrap_or(line)
            } else { line };
            let mut positions = occurrence_rows(name, fragments, i+1, &rows, keys, &mut seen);
            // The ledger records a shared trigger prefix separately from its full instruction.
            if let Some(Bound::Resolution(id)) = source
                && let Some((prefix, key)) = DEFINITIONS[*id].1.repeated_trigger()
            {
                assert_eq!(line.split_once(" → ").map(|p| p.0), Some(prefix), "missing shared trigger on {name}");
                positions.extend(occurrence_rows(name, prefix, i+1, &rows, &[key], &mut seen));
            }
            for position in positions {
                let status = "typed";
                let meaning = match source {
                    Some(Bound::Delayed(program)) if rows[position].ordinal == "1" =>
                        format!("Next start if still asleep: {:?}", program.next_start.unwrap()),
                    Some(Bound::Delayed(_)) if rows[position].ordinal == "2" => "Shuffle after searching".into(),
                    Some(Bound::Sequence(id)) if rows[position].ordinal == "1" => format!("{:?}", SEQUENCES[*id].then),
                    _ => meaning.clone(),
                };
                entries.push((i, position, line, meaning, generated.clone(), disposition, status));
            }
        }
        for (position, row) in rows.iter().enumerate() {
            if !seen.insert(format!("{}/{}", row.hook, row.ordinal)) { continue; }
            let mut hits = card.text.lines().enumerate().filter(|(_, l)| l.contains(row.clause));
            let line = hits.next().filter(|_| hits.next().is_none()).map_or(usize::MAX, |(i,_)| i);
            let (meaning, generated, disposition, status) = if row.route == "Inert" {
                ("-".into(), "-".into(), "inert", "inert")
            } else if row.hook == "EndOfTurn" && row.ordinal == "0"
                && card.text.trim().lines().last() == Some(row.clause)
                && matches!(ev.operations[4].as_slice(),
                    [crate::operand::Operand::Area(..)] |
                    [crate::operand::Operand::UntapUnit(crate::operand::Subject::NearbyAllies(_))])
                && !ev.incomplete[4]
            {
                // Native settlement and artifact scheduling both read this single CARD_IR operation.
                let (meaning, binding) = program_projection(ev, row.hook, row.ordinal).expect("bound end operation");
                (meaning, binding.into(), "authored program", "typed")
            } else if row.route == "Program" {
                if let Some((m, g)) = program_projection(ev, row.hook, row.ordinal) {
                    (m, g.into(), "authored program", "typed")
                } else {
                    ("-".into(), "-".into(), "unmapped", "unmapped")
                }
            } else if matches!(row.hook, "Keyword" | "Static") {
                if let Some((m, g)) = printed_keyword_projection(card, row.clause) {
                    (m, g.into(), "printed attribute", "typed")
                } else if let Some((m, g, disp, status)) = declared_rule_projection(card, row.clause) {
                    (m, g.into(), disp, status)
                } else {
                    ("-".into(), "-".into(), "unmapped", "unmapped")
                }
            } else if let Some((m, g, disp, status)) = declared_rule_projection(card, row.clause) {
                (m, g.into(), disp, status)
            } else {
                ("-".into(), "-".into(), "unmapped", "unmapped")
            };
            entries.push((line, position, row.clause, meaning, generated, disposition, status));
        }
        entries.sort_by_key(|e| e.0);
        for (i, position, line, meaning, generated, disposition, status) in entries {
                let row = &rows[position];
                let key = format!("{}/{}", row.hook, row.ordinal);
                let (meaning, generated, disposition, status) = match core_plans::projection(card, &key, line) {
                    Some((meaning, method)) => (meaning, method.into(), "authored parameter", "typed"),
                    None => (meaning, generated, disposition, status),
                };
                let meaning = match (row.hook, generated.as_str()) {
                    ("Cast", "take_then_bottom") if row.ordinal == "1" => "Take one into hand and order the rest on the bottom".into(),
                    ("Setup", "marked_cast_policy") => match slots.sources.iter().find(|(n, _)| *n == i).map(|(_, b)| b) {
                        Some(Bound::MarkedCast(squares, _)) => format!("Mark {squares} random squares during setup"),
                        _ => meaning,
                    },
                    ("Static", "marked_cast_policy") => match slots.sources.iter().find(|(n, _)| *n == i).map(|(_, b)| b) {
                        Some(Bound::MarkedCast(_, discount)) => format!("Once on your turn cast a minion to a marked square for {discount} less"),
                        _ => meaning,
                    },
                    _ => meaning,
                };
                let owner = owners.iter().find(|item| {
                    let k = &item["key"];
                    k["card"] == name.as_str() && k["hook"] == row.hook && k["ordinal"] == row.ordinal.parse::<usize>().unwrap()
                }).and_then(|item| item["generated_owner"].as_str()).unwrap_or("missing");
                let path = abstract_rules::record(&mut analysis,card,slots,ev,row,i,&key,&generated);
                let entry = families.entry((generated.clone(),path,row.route))
                    .or_insert_with(|| (0usize, std::collections::BTreeSet::new()));
                entry.0 += 1;
                entry.1.insert((row.source, row.handler));
                let native = if row.route != "Native" { "n/a".into() }
                    else if matches!(row.handler, "" | "-") { "missing".into() }
                    else { format!("{}#{}", row.source, row.handler) };
                writeln!(out, "{name}\t{}\t{}\t{line}\t{key}\t{}\t{meaning}\t{generated}\t{}\t{}\t{native}\t{owner}\t{}\t{}\t{disposition}\t{status}",
                    card.kind, i.checked_add(1).map_or("-".into(), |n| n.to_string()), if row.rulings.is_empty() {"none"} else {row.rulings}, row.checkpoint, row.policy, row.scenarios, row.route).unwrap();
        }
        assert_eq!(seen.len(), rows.len(), "unmapped or duplicate ledger key for {name}");
    }
    assert!(by_card.is_empty());
    let mut audit = String::from("binding\tprojector\troute\tclauses\tconsumers\n");
    for ((family,path,route),(count,handlers)) in families {
        writeln!(audit, "{family}\t{path}\t{route}\t{count}\t{}",handlers.len()).unwrap();
    }
    (out,analysis,audit)
}

#[test]
fn repeated_instructions_need_distinct_approved_keys() {
    let rows = ["0","1"].map(|ordinal| Clause { card:"Renamed", hook:"Cast", ordinal, clause:"Draw.", ..Default::default() });
    let resolve = |text, keys: &[&str], seen: &mut BTreeSet<String>| {
        occurrence_rows("Renamed", text, 1, &rows, keys, seen)
    };
    let mut seen = BTreeSet::new();
    assert!(std::panic::catch_unwind(|| resolve("Draw.", &[], &mut BTreeSet::new())).is_err());
    assert!(std::panic::catch_unwind(|| resolve("Unknown.", &[], &mut BTreeSet::new())).is_err());
    assert!(std::panic::catch_unwind(|| resolve("Draw. Draw.", &["Cast/0"], &mut BTreeSet::new())).is_err());
    assert_eq!(resolve("Draw.", &["Cast/1"], &mut seen), [1]);
    assert!(std::panic::catch_unwind(|| resolve("Draw.", &["Cast/1"], &mut seen.clone())).is_err());
    assert_eq!(resolve("Draw.", &["Cast/0"], &mut seen), [0]);
}

#[test]
fn independent_instructions_validate_before_narrowing() {
    let cat = INSTRUCTIONS[1].0;
    let lives = INSTRUCTIONS[0].0;
    let make = |text: &str, kind: &str| -> Card {
        serde_json::from_value(serde_json::json!({"name":"Renamed","type":kind,"text":text,"keywords":{},"script":{}})).unwrap()
    };
    let line = "your top spell. If it’s a Beast or Undead, summon it here.";
    let both = REVEAL_PHASES.map(|(_, prefix)| format!("{prefix}{line}")).join("\n");
    let card = make(&format!("{lives}\n{cat}\n{both}"), "Minion");
    let slots = instructions(&card);
    assert!(slots.reveals.iter().all(Option::is_some));
    assert_eq!(slots.reveals[0], slots.reveals[1]);
    assert!(std::panic::catch_unwind(|| instructions(&make(&format!("{both}\n{both}"), "Minion"))).is_err());
    for (text, count, random) in [
        (format!("{cat}\n{lives}"), Some(8), true),
        (format!("{lives}\n{cat}"), Some(8), true),
        (cat.into(), None, true), (lives.into(), Some(8), false), (String::new(), None, false)
    ] {
        let slots = instructions(&make(&text, "Minion"));
        assert_eq!((slots.preventions, slots.random.is_some()), (count, random));
    }
    for (text, kind) in [(format!("{lives}\n{lives}"),"Minion"), (format!("{cat}\n{cat}"),"Minion"),
        (format!("{cat} Also draw."),"Minion"), (cat.into(),"Artifact"), (INSTRUCTIONS[2].0.into(),"Minion")] {
        assert!(std::panic::catch_unwind(|| instructions(&make(&text, kind))).is_err());
    }
    for n in [0, 1, 3, 9, 255, 256] {
        let mut slots = Slots::default();
        let result = slots.bind("Minion", Instruction::Lives(n));
        assert_eq!(result.is_ok(), (1..=255).contains(&n));
        if result.is_ok() {
            assert_eq!(slots.preventions, Some((n-1) as u8));
            assert!(slots.bind("Minion", Instruction::Lives(9)).is_err());
        }
    }
}

// Consume the entire clause. A changed destination or extra instruction needs review.
const REVEAL_PHASES: [(&str, &str); 2] = [
    ("start", "At the start of your turn, reveal "),
    ("end", "At the end of your turn, reveal "),
];

#[derive(Debug, PartialEq, Eq)]
enum DeckOwner { Controller, Opponent }
#[derive(Debug, PartialEq, Eq)]
enum Entry { SummonHere, MaySummonHere }
#[derive(Debug, PartialEq, Eq)]
enum Rest { Keep, Bottom }

#[derive(Debug, PartialEq, Eq)]
enum PrintedMinions {
    All,
    Any(Vec<&'static str>),
    Both(&'static str, &'static str),
    Neither(Vec<&'static str>),
}

#[derive(Debug, PartialEq, Eq)]
struct Reveal {
    deck: DeckOwner,
    filter: PrintedMinions,
    entry: Entry,
    rest: Rest,
}

fn reveal_top(body: &str) -> Option<Reveal> {
    let text = body.replace('’', "'");
    let (deck, condition) = text.split_once(". If it's ")?;
    let (subject, effect) = condition.split_once(", ")?;
    let deck = match deck {
        "your topmost spell" | "your top spell" => DeckOwner::Controller,
        "opponent's top spell" | "opponent's topmost spell" => DeckOwner::Opponent,
        _ => return None,
    };
    let (summon, rest) = match effect.strip_suffix(" Otherwise, put it at the bottom of the deck.") {
        Some(summon) => (summon, Rest::Bottom),
        None => (effect, Rest::Keep),
    };
    let entry = match summon {
        "summon it here." => Entry::SummonHere,
        "you may summon it here." => Entry::MaySummonHere,
        _ => return None,
    };
    Some(Reveal { deck, filter: reveal_filter(subject)?, entry, rest })
}

fn reveal_filter(subject: &str) -> Option<PrintedMinions> {
    use PrintedMinions::*;
    let tribe = |name: &str| MINION_TRIBES.into_iter().find(|&t| t == name);
    if subject == "a minion" { return Some(All); }
    if let Some(pair) = subject.strip_prefix("both ") {
        let (a, b) = pair.split_once(" and ")?;
        return Some(Both(tribe(a)?, tribe(b)?));
    }
    if let Some(name) = subject.strip_prefix("a non-") {
        return Some(Neither(vec![tribe(name.strip_suffix(" minion")?)?]));
    }
    if let Some(names) = subject.strip_prefix("a minion that's neither ") {
        if !names.contains(" nor ") { return None; }
        return Some(Neither(names.split(" nor ").map(tribe).collect::<Option<_>>()?));
    }
    let names = subject.strip_prefix("an ").or_else(|| subject.strip_prefix("a "))?;
    Some(Any(names.split(" or ").map(tribe).collect::<Option<_>>()?))
}

fn emit_reveal(rule: &Reveal) -> String {
    use PrintedMinions::*;
    let mut out = format!("reveal_top({:?})", rule.deck);
    match &rule.filter {
        All => write!(out, ".minions({:?})", rule.entry).unwrap(),
        filter => {
            let expr = match filter {
                Both(a, b) => format!("Both(crate::tribes::{a}, crate::tribes::{b})"),
                Any(names) | Neither(names) => {
                    let variant = if matches!(filter, Any(_)) { "Any" } else { "Neither" };
                    let mut union = format!("crate::tribes::{}", names[0]);
                    for name in &names[1..] { write!(union, ".or(crate::tribes::{name})").unwrap(); }
                    format!("{variant}({union})")
                }
                All => unreachable!(),
            };
            write!(out, ".filtered(crate::tribes::Filter::{expr}, {:?})", rule.entry).unwrap();
        }
    }
    if rule.rest == Rest::Bottom { out.push_str(".rest(Bottom)"); }
    out
}

#[test]
fn ambiguous_and_partial_subtype_filters_need_review() {
    for subject in [
        "a nearby Beast", "a Beast other than this", "an allied Beast", "a Beast with power 1", "a ",
        "not a Beast", "both Undead and Beast or Angel", "a non-Undead",
        "a minion that's neither Beast", "a Beast or", "an Unknown", "a Beast and Undead",
    ] {
        assert!(reveal_filter(subject).is_none(), "{subject}");
    }
}

#[test]
fn reveal_parts_compose_and_unknown_instructions_require_review() {
    let body = "your top spell. If it’s a minion, summon it here.";
    assert_eq!(reveal_top(body).as_ref().map(emit_reveal).as_deref(),
        Some("reveal_top(Controller).minions(SummonHere)"));
    assert_eq!(reveal_top("opponent's top spell. If it's a minion, you may summon it here. Otherwise, put it at the bottom of the deck.").as_ref().map(emit_reveal).as_deref(),
        Some("reveal_top(Opponent).minions(MaySummonHere).rest(Bottom)"));
    assert!(reveal_top(&format!("{body} Draw a card.")).is_none());
    assert!(reveal_top(&body.replace("here", "nearby")).is_none());
    assert!(reveal_top(&body.replace("minion", "Beast and Undead")).is_none());
}

/// Symbolic operands at authoring time. The emitted rule carries the resolved CardId.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutputCard {
    Skeleton,
    FootSoldier,
    Shoggoth,
    Hellhounds,
    HorribleHybrids,
}

impl OutputCard {
    /// The Rust symbol omits spaces. Evidence always uses the catalogue spelling.
    fn name(self) -> &'static str {
        match self {
            Self::Skeleton => "Skeleton",
            Self::FootSoldier => "Foot Soldier",
            Self::Shoggoth => "Shoggoth",
            Self::Hellhounds => "Hellhounds",
            Self::HorribleHybrids => "Horrible Hybrids",
        }
    }
}

fn named_targets(cards: &[Card], out: &mut String) {
    for &(kind, name, text) in super::declarations::NAMED_SUMMONS {
        assert!(cards.iter().any(|card| card.kind == kind && card.name == name && card.text == text),
            "review {name} named summons");
    }
    let mut targets = BTreeSet::from_iter(super::declarations::NAMED_TARGETS.iter().copied());
    for (_, names) in super::declarations::COLLECTION_GENESIS {
        targets.extend(names.iter().map(|&name| ("Minion", name)));
    }
    out.push_str("#[allow(non_upper_case_globals)]\npub mod named {\n    use crate::cards::CardId;\n");
    let mut symbols = BTreeSet::new();
    for (kind, name) in targets {
        let id = cards.iter().position(|card| card.kind == kind && card.name == name)
            .unwrap_or_else(|| panic!("missing {kind} target {name}"));
        let symbol = name.replace(' ', "");
        assert!(symbols.insert(symbol.clone()), "duplicate target symbol {symbol}");
        writeln!(out, "    pub const {symbol}: CardId = CardId({id});").unwrap();
    }
    out.push_str("}\n");
}

fn artifact_activations(cards: &[Card], out: &mut String) {
    use super::declarations::ARTIFACT_ACTIVATIONS;
    for &(source, clause, _) in ARTIFACT_ACTIVATIONS {
        assert!(cards.iter().any(|c| c.kind == "Artifact" && c.name == source && c.clause(clause)),
            "review activated ability on {source}");
    }
    out.push_str("    pub(crate) fn artifact_activation(self) -> Option<crate::artifact_activation::Ability> {\n        use crate::artifact_activation::{Ability, Equipment, Relic};\n        use crate::cards::Elements;\n        match self.0 {\n");
    for (id, card) in cards.iter().enumerate().filter(|(_, c)| c.kind == "Artifact") {
        let mut rules = card.text.lines().filter_map(|line| {
            if let Some(&(_, _, rule)) = ARTIFACT_ACTIVATIONS.iter().find(|(_, clause, _)| *clause == line) {
                return Some(rule.emit());
            }
            relic_discount_rule(card, line)
        }).chain(core_plans::bearer_shot(card).then(|| "Ability::DragShot".to_owned()));
        if let Some(rule) = rules.next() {
            assert!(rules.next().is_none(), "review multiple activations on {}", card.name);
            writeln!(out, "            {id} => Some({rule}), // {}", card.name).unwrap();
        }
    }
    out.push_str("            _ => None,\n        }\n    }\n");
}

#[derive(Debug)]
struct Transformation<'a> { air:usize,earth:usize,fire:usize,water:usize,tribe:&'a str,flooded:bool }
fn transformation(card:&Card)->Option<Transformation<'_>> {
        if card.kind!="Site" {return None;}
        let mut clauses = card.text.lines().filter(|line| line.contains("May transform into"));
        let line=clauses.next()?;
        assert!(clauses.next().is_none(), "multiple transformations on {}", card.name);
        static RULE: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
            Regex::new(r"^((?:\([AEFW]\))+) — May transform into an? ([A-Za-z]+)\. Place (flooded )?Rubble underneath\.$").unwrap()
        });
        let parts = RULE.captures(line).unwrap_or_else(|| panic!("review site transformation on {}: {line}", card.name));
        let tribe = parts.get(2).expect("captured tribe").as_str();
        assert!(MINION_TRIBES.contains(&tribe), "unknown transformation tribe {tribe}");
        let [air, earth, fire, water] = ["(A)", "(E)", "(F)", "(W)"].map(|pip| parts[1].matches(pip).count());
        let flooded = parts.get(3).is_some();
        Some(Transformation {air,earth,fire,water,tribe,flooded})
}

fn site_transforms(cards: &[Card], out: &mut String) {
    out.push_str("    pub(crate) fn site_transform(self) -> Option<crate::ecs::identity::SiteTransform> {\n        use crate::cards::Thresholds;\n        use crate::ecs::identity::SiteTransform;\n        match self.0 {\n");
    for (id, card) in cards.iter().enumerate().filter(|(_, c)| c.kind == "Site") {
        let Some(Transformation {air,earth,fire,water,tribe,flooded})=transformation(card) else {continue};
        writeln!(out, "            {id} => Some(SiteTransform {{ threshold: Thresholds {{ air: {air}, earth: {earth}, fire: {fire}, water: {water} }}, tribe: crate::tribes::{tribe}, flooded_rubble: {flooded} }}), // {}", card.name).unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
}

pub(crate) fn unique_text_bindings<'a, T: Copy + std::fmt::Display>(
    cards: &'a [Card],
    label: &str,
    entries: &[(&str, &str, T)],
) -> Vec<(usize, T, &'a str)> {
    unique_bindings(cards, label, entries, |card, text| card.text == text)
}

fn unique_bindings<'a, T: Copy + std::fmt::Display>(
    cards: &'a [Card],
    label: &str,
    entries: &[(&str, &str, T)],
    matches: impl Fn(&Card, &str) -> bool,
) -> Vec<(usize, T, &'a str)> {
    let mut seen: std::collections::BTreeMap<usize, T> = std::collections::BTreeMap::new();
    let mut bindings = Vec::new();
    for &(kind, text, value) in entries {
        let mut found = false;
        for (id, card) in cards.iter().enumerate().filter(|(_, c)| c.kind == kind && matches(c, text)) {
            if let Some(prev) = seen.insert(id, value) {
                panic!("ambiguous {label} for card {id} ({}): already bound to {prev}, also matches {value}", card.name);
            }
            bindings.push((id, value, card.name.as_str()));
            found = true;
        }
        assert!(found, "review {label} {value}");
    }
    bindings
}

// Several independent clauses can contribute to a form, in declaration order.
fn clause_groups<T: Copy + Eq + std::fmt::Display>(
    cards: &[Card],
    entries: &[(&str, &str, T)],
) -> std::collections::BTreeMap<usize, Vec<T>> {
    let mut groups = std::collections::BTreeMap::<usize, Vec<T>>::new();
    for &(kind, clause, rule) in entries {
        let mut found = false;
        for (id, _) in cards.iter().enumerate().filter(|(_, c)| c.kind == kind && c.clause(clause)) {
            let rules = groups.entry(id).or_default();
            assert!(!rules.contains(&rule), "duplicate clause {rule}");
            rules.push(rule);
            found = true;
        }
        assert!(found, "review clause {rule}");
    }
    groups
}

fn lance_count(text: &str) -> usize {
    text.split([',', '.', '\n']).filter(|part| part.trim() == "Lance").count()
}

#[test]
fn repeated_lances_count_only_keyword_clauses() {
    assert_eq!(lance_count("Charge, Lance"), 1);
    assert_eq!(lance_count("Lance. Genesis → Choose an allied Beast."), 1);
    assert_eq!(lance_count("Lance, Lance, Immobile"), 2);
    assert_eq!(lance_count("Genesis → Conjure a Lance token here."), 0);
}

fn emit_cast_rules(cards: &[Card], slots: &[Slots], out: &mut String) {
    use super::declarations::CastRule::*;
    let mut groups = vec![Vec::new(); cards.len()];
    for (id, slot) in slots.iter().enumerate() {
        for (_, binding) in &slot.sources {
            let Bound::Cast(rules) = binding else { continue };
            for &rule in *rules {
                assert!(!groups[id].iter().any(|r| std::mem::discriminant(r) == std::mem::discriminant(&rule)),
                    "conflicting cast rules on {}: {rule:?}", cards[id].name);
                groups[id].push(rule);
            }
        }
    }
    for (method, rule) in [
        ("replaces_avatar_on_cast", ReplaceAvatar), ("summons_evil_from_hand", SummonEvil),
        ("cast_to_water_only", WaterSite), ("cast_without_nearby_allies", WithoutNearbyAllies),
        ("cast_to_outer_columns", OuterColumn), ("cast_to_corners", Corner),
        ("cast_in_void", Void), ("cast_under_any_site", UnderAnySite),
    ] {
        writeln!(out, "    pub(crate) fn {method}(self) -> bool {{\n        match self.0 {{").unwrap();
        for (id, _) in groups.iter().enumerate().filter(|(_, g)| g.contains(&rule)) {
            writeln!(out, "            {id} => true, // {}", cards[id].name).unwrap();
        }
        out.push_str("            _ => false,\n        }\n    }\n");
    }
    out.push_str("    pub(crate) fn location_reduction(self) -> Option<(crate::casting::minion::Population, u16)> {\n        match self.0 {\n");
    for (id, group) in groups.iter().enumerate() {
        for &rule in group {
            if let Discount(population, amount) = rule {
                assert!(amount > 0);
                writeln!(out, "            {id} => Some((crate::casting::minion::Population::{population:?}, {amount})), // {}", cards[id].name).unwrap();
            }
        }
    }
    out.push_str("            _ => None,\n        }\n    }\n");
}

#[test]
fn placement_and_population_can_be_combined_or_used_independently() {
    use super::declarations::{CastRule::*, Population::*};
    let cards = ["corner", "count", "both"].map(|text| serde_json::from_value(
        serde_json::json!({"name":text, "type":"Minion", "text":text,"keywords":{},"script":{}})
    ).unwrap());
    let mut out = String::new();
    let rules: [&'static [CastRule]; 3] = [&[Corner, Void], &[Discount(HereOrAdjacent, 3)], &[WaterSite, WithoutNearbyAllies, Corner]];
    let slots = rules.map(|r| Slots { sources: vec![(0, Bound::Cast(r))], ..Slots::default() });
    emit_cast_rules(&cards, &slots, &mut out);
    let method = |name: &str| out.split_once(&format!("fn {name}(")).unwrap().1.split_once("_ =>").unwrap().0;
    assert!(method("cast_to_corners").contains("0 => true"));
    assert!(!method("cast_to_corners").contains("1 =>"));
    assert!(!method("location_reduction").contains("0 =>"));
    assert!(method("location_reduction").contains("HereOrAdjacent, 3"));
    for name in ["cast_to_water_only", "cast_without_nearby_allies", "cast_to_corners"] {
        assert!(method(name).contains("2 => true"));
    }
}

pub fn rule_permissions(cards: &[Card]) -> String {
    emit_permissions(cards, &bind_cards(cards))
}

fn emit_sequences(out: &mut String) {
    out.push_str("#[allow(dead_code)]\npub(crate) mod sequence {\n");
    out.push_str(include_str!("sequence_ops.rs"));
    out.push_str("
use self::{Actors::*, Actor::*, Audience::*, Damage::*, HandFilter::*, Relation::*, Side::*, StrikeGuard::*, Striker::*, Strikes::*, Ward::*, Op::*};
pub struct Program { pub replay: &'static str, pub ops: &'static [Op], pub draw: u8 }
pub static PROGRAMS: &[Program] = &[\n");
    assert!(SEQUENCES.len() <= 256);
    for rule in SEQUENCES {
        let plan = rule.lower();
        writeln!(out, "    Program {{ replay: {:?}, ops: &{:?}, draw: {} }},", rule.replay, plan.ops, plan.draw).unwrap();
    }
    out.push_str("];\n}\n");
}

fn damage_trap(card: &Card) -> Option<(&'static str, super::declarations::DamageTrap)> {
    if !card.has(crate::dsl::traits::Property::Trap) { return None; }
    bind_policy(card, super::declarations::DAMAGE_TRAPS)
}

fn emit_damage_traps(out: &mut String, cards: &[Card]) {
    out.push_str("pub(crate) fn damage_traps() -> impl Iterator<Item=(usize,crate::effects::TrapAbility)> {\n    use crate::{cards::Thresholds, effects::{TrapAbility, TrapEffect, TrapDamage}};\n    [\n");
    for (id, card) in cards.iter().enumerate() {
        if let Some((_, rule)) = damage_trap(card) {
            writeln!(out, "        ({id}, {}), // {}", rule.emit(), card.name).unwrap();
        }
    }
    out.push_str("    ].into_iter()\n}\n");
}

pub fn emit_permissions(cards: &[Card], slots: &[Slots]) -> String {
    let mut out = String::from("// Generated from reviewed ability permissions.\n");
    named_targets(cards, &mut out);
    delayed::emit(&mut out, slots);
    out.push_str(include_str!("departure_ops.rs"));
    out.push_str(include_str!("end_turn_ops.rs"));
    // Ruleset pieces are shared by multiple effects, including effects with no source card.
    for (name, kind, role) in [("Rubble", "Site", "RUBBLE_SITE"), ("Treasure", "Artifact", "TREASURE_TOKEN")] {
        let card = cards.iter().find(|c| c.name == name && c.kind == kind).expect("missing ruleset piece");
        assert!(token(card) || kind == "Site", "expected a token for {role}");
        writeln!(out, "pub(crate) const {role}: crate::cards::CardId = named::{name};").unwrap();
    }

    out.push_str("use crate::cards::CardId as OutputCard;\nuse named::{Skeleton, FootSoldier, Shoggoth, Hellhounds, HorribleHybrids};\n");
    emit_sequences(&mut out);
    allocations::emit(&mut out, cards);
    targeted::emit(&mut out,cards);
    magic::emit(&mut out, cards);
    out.push_str("pub(crate) mod immediate {\nuse crate::cards::CardId as Form;\n");
    out.push_str(include_str!("immediate_ops.rs"));
    out.push_str("}\n");
    minion_rule::emit(&mut out,cards);
    shot_rule::emit(&mut out,cards);
    shot_trigger::emit(&mut out,cards);
    out.push_str("pub(crate) mod selection {\n");
    out.push_str(include_str!("dsl/selection.rs"));
    out.push_str("}\n");
    prompted_genesis::emit(&mut out,cards);
    entry_constraint::emit(&mut out,cards);
    zone_plan::emit(&mut out,cards);
    terrain_rule::emit(&mut out,cards);
    battle_rule::emit(&mut out,cards);
    permanent_rule::emit(&mut out,cards);
    equipment_rule::emit(&mut out,cards);
    encounter_rule::emit(&mut out,cards);
    emit_damage_traps(&mut out, cards);
    core_plans::emit(&mut out,cards);
    aim::emit(&mut out, cards, slots);
    payments::emit(&mut out,cards);
    borrowing::emit(&mut out, cards);
    emit_resolutions(&mut out, cards, slots);
    out.push_str("impl crate::cards::CardId {\n");
    out.push_str("    pub(crate) fn attack_trigger(self, weaker: impl FnOnce() -> bool) -> Option<crate::combat::AttackTrigger> {\n        use crate::combat::AttackTrigger;\n        match self.0 {\n");
    for (id,c) in cards.iter().enumerate() {
        if let Some(count)=core_plans::attack_plunder(c) {
            writeln!(out,"            {id} => Some(AttackTrigger::Plunder({count})), // {}", c.name).unwrap();
        }
    }
    for (id, card) in cards.iter().enumerate() {
        if super::declarations::strikes(card).any(|(_,rule)|rule == super::declarations::StrikePolicy::UntapAgainstWeaker) {
            writeln!(out, "            {id} => weaker().then_some(AttackTrigger::UntapAgainstWeaker), // {}",card.name).unwrap();
        }
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    // Dynamic grants provide one copy. Only printed multiplicities override it.
    out.push_str("    pub(crate) fn lance_grant(self) -> (Self, u8) {\n        let count = match self.0 {\n");
    for (id, card) in cards.iter().enumerate() {
        if card.kind == "Minion" && set(&card.keywords["lance"]) {
            let count = lance_count(&card.text);
            assert!(count > 0, "review Lance wording for {}", card.name);
            if count > 1 {
                writeln!(out, "            {id} => {count}, // {}", card.name).unwrap();
            }
        }
    }
    out.push_str("            _ => 1,\n        };\n        (named::Lance, count)\n    }\n");
    let fire_sites = ids(cards, |c| c.kind == "Site" && (element_mask(c) & 4 != 0
        || c.thresholds["fire"].as_u64().unwrap_or(0) > 0));
    assert!(!fire_sites.is_empty(), "missing fire sites");
    writeln!(out, "    pub(crate) fn fire_site_spell(self) -> Option<Self> {{\n        matches!(self.0, {fire_sites}).then_some(named::Fireball)\n    }}").unwrap();
    out.push_str("    pub(crate) fn directional_area(self) -> Option<&'static crate::catalog::damage_allocation::Area> {\n        use crate::catalog::damage_allocation::*;\n        use crate::generated_cards::{BEAST_MINION_TYPE, DRAGON_MINION_TYPE, MORTAL_MINION_TYPE, SPIRIT_MINION_TYPE};\n        match self.0 {\n");
    allocations::emit_areas(&mut out, cards);
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn sequence(self) -> Option<crate::catalog::spell_sequences::ProgramId> {\n        use crate::catalog::spell_sequences::ProgramId;\n        match self.0 {\n");
    let mut found = vec![false; SEQUENCES.len()];
    for (id, slot) in slots.iter().enumerate() {
        for (_, source) in &slot.sources {
            if let Bound::Sequence(index) = source {
                found[*index] = true;
                writeln!(out, "            {id} => Some(ProgramId({index})), // {}", cards[id].name).unwrap();
            }
        }
    }
    for (rule, matched) in SEQUENCES.iter().zip(found) {
        assert!(matched, "review sequence {}", rule.text);
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn aura_behavior(self) -> Option<crate::turn::aura::Behavior> {\n        use crate::turn::aura::{Behavior, EndEffect::*, AfterEffect::*};\n        use crate::{aura_expiry::may_summon_from_hand, grid::Region::Surface, ongoing::{minions, units}};\n        match self.0 {\n");
    for (id, behavior, name) in unique_bindings(cards, "aura behavior", super::declarations::AURA_BEHAVIORS, aura_matches) {
        writeln!(out, "            {id} => Some(Behavior::{behavior}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_aura_end_trigger(self) -> Option<crate::catalog::site_modifiers::AuraEndTrigger> {\n        use crate::catalog::site_modifiers::{AuraEndEffect, AuraEndTiming, AuraEndTrigger, AuraDamage::*, AuraMove::*};\n        match self.0 {\n");
    let mut seen_end: std::collections::BTreeMap<usize, super::declarations::SiteAuraEndEffect> = std::collections::BTreeMap::new();
    for &(kind, text, timing, effect) in super::declarations::SITE_AURA_END_TRIGGERS {
        let mut found = false;
        for (id, card) in cards.iter().enumerate().filter(|(_, c)| c.kind == kind && c.text == text) {
            if let Some(prev) = seen_end.insert(id, effect) {
                panic!("ambiguous site aura end trigger for card {id} ({}): already bound to {prev}, also matches {effect}", card.name);
            }
            writeln!(
                out,
                "            {id} => Some(AuraEndTrigger {{ timing: AuraEndTiming::{timing}, effect: AuraEndEffect::{effect} }}), // {}",
                card.name
            )
            .unwrap();
            found = true;
        }
        assert!(found, "review site aura end trigger {effect}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn single_site_placement(self) -> Option<crate::sites::rules::SingleSitePlacement> {\n        use crate::sites::rules::SingleSitePlacement;\n        match self.0 {\n");
    for (id, placement, name) in unique_text_bindings(cards, "single-site placement", super::declarations::SINGLE_SITE_PLACEMENTS) {
        writeln!(out, "            {id} => Some(SingleSitePlacement::{placement}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn start_destroy_aura(self) -> Option<crate::sites::rules::StartDestroyAura> {\n        use crate::sites::rules::StartDestroyAura;\n        match self.0 {\n");
    for (id, kind, name) in unique_text_bindings(cards, "start destroy aura", super::declarations::START_DESTROY_AURAS) {
        writeln!(out, "            {id} => Some(StartDestroyAura::{kind}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    for (method, rules) in [
        ("aura_summon_rule", super::declarations::AURA_SUMMON_RULES),
        ("aura_field_rule", super::declarations::AURA_FIELD_RULES),
    ] {
        out.push_str(&format!("    pub(crate) fn {method}(self) -> Option<crate::sites::rules::AuraFieldRule> {{\n        use crate::sites::rules::AuraFieldRule;\n        match self.0 {{\n"));
        for (id, rule, name) in unique_bindings(cards, method, rules, Card::clause) {
            writeln!(out, "            {id} => Some(AuraFieldRule::{rule}), // {name}").unwrap();
        }
        out.push_str("            _ => None,\n        }\n    }\n");
    }
    out.push_str("    pub(crate) fn site_static_rule(self) -> Option<crate::sites::rules::SiteStaticRule> {\n        use crate::sites::rules::SiteStaticRule;\n        match self.0 {\n");
    for (id, rule, name) in unique_text_bindings(cards, "site static rule", super::declarations::SITE_STATIC_RULES) {
        writeln!(out, "            {id} => Some(SiteStaticRule::{rule}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_genesis_rule(self) -> Option<crate::sites::rules::SiteGenesisRule> {\n        use crate::sites::rules::SiteGenesisRule;\n        match self.0 {\n");
    for (id, rule, name) in unique_text_bindings(cards, "site genesis rule", super::declarations::SITE_GENESIS_RULES) {
        writeln!(out, "            {id} => Some(SiteGenesisRule::{rule}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn water_aura_rule(self) -> Option<crate::sites::rules::WaterAuraRule> {\n        use crate::sites::rules::WaterAuraRule;\n        match self.0 {\n");
    for (id, rule, name) in unique_text_bindings(cards, "water aura rule", super::declarations::WATER_AURA_RULES) {
        writeln!(out, "            {id} => Some(WaterAuraRule::{rule}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_board_rule(self) -> Option<crate::sites::rules::SiteBoardRule> {\n        use crate::sites::rules::SiteBoardRule;\n        match self.0 {\n");
    for (id, rule, name) in unique_text_bindings(cards, "site board rule", super::declarations::SITE_BOARD_RULES) {
        writeln!(out, "            {id} => Some(SiteBoardRule::{rule}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_activation(self) -> Option<crate::sites::rules::SiteActivation> {\n        use crate::sites::rules::{SiteActivation, SiteActivationEffect};\n        match self.0 {\n");
    for (id, rule, name) in unique_text_bindings(cards, "site activation", super::declarations::SITE_ACTIVATION_RULES) {
        writeln!(out, "            {id} => Some({rule}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_modifier(self) -> Option<crate::sites::rules::SiteModifier> {\n        use crate::cards::Element;\n        use crate::sites::rules::{SiteDrawback, SiteModifier};\n        match self.0 {\n");
    for &(kind, printed, spec) in super::declarations::SITE_MODIFIER_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text == printed {
                writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                found = true;
            }
        }
        assert!(found, "review site modifier {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_modifier_genesis(self) -> Option<crate::sites::rules::SiteModifierGenesis> {\n        use crate::sites::rules::{NearbySiteEffect, SiteModifierGenesis};\n        match self.0 {\n");
    for &(kind, printed, spec) in super::declarations::SITE_MODIFIER_GENESIS_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text == printed {
                writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                found = true;
            }
        }
        assert!(found, "review site modifier genesis {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_trigger(self) -> Option<crate::sites::rules::SiteTrigger> {\n        use crate::sites::rules::SiteTrigger;\n        match self.0 {\n");
    for &(kind, printed, spec) in super::declarations::SITE_TRIGGER_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text == printed {
                writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                found = true;
            }
        }
        assert!(found, "review site trigger {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_trigger_genesis(self) -> Option<crate::sites::rules::SiteTriggerGenesis> {\n        use crate::sites::rules::SiteTriggerGenesis;\n        match self.0 {\n");
    for &(kind, printed, spec) in super::declarations::SITE_TRIGGER_GENESIS_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text == printed {
                writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                found = true;
            }
        }
        assert!(found, "review site trigger genesis {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn artifact_ability(self) -> Option<crate::sites::rules::ArtifactAbility> {\n        use crate::sites::rules::ArtifactAbility;\n        match self.0 {\n");
    for &(kind, printed, spec) in super::declarations::ARTIFACT_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text == printed {
                writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                found = true;
            }
        }
        assert!(found, "review artifact ability {printed}");
    }
    for (id, card) in cards.iter().enumerate() {
        if let Some((_, bonus)) = super::declarations::bearer_movement(card) {
            writeln!(out, "            {id} => Some(ArtifactAbility::BearerMovementBonus {{ bonus: {bonus} }}),").unwrap();
        } else if card.kind == "Artifact" && card.text.lines().any(|line| line.trim().starts_with("Bearer has Movement +")) {
            panic!("review bearer movement for {}", card.name);
        }
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn minion_deathrite(self) -> Option<crate::sites::rules::MinionDeathrite> {\n        use crate::sites::rules::MinionDeathrite;\n        match self.0 {\n");
    for &(kind, printed, _) in super::declarations::MINION_DEATHRITE_RULES {
        assert!(cards.iter().any(|c| c.kind == kind && c.text == printed), "review minion deathrite {printed}");
    }
    for (id, card) in cards.iter().enumerate() {
        if let Some((_, spec)) = super::declarations::minion_deathrite(card) {
            writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
        }
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn movement_rules(self) -> &'static [crate::movement::MovementRule] {\n        use crate::movement::{Displacement::*, MovementRule::*};\n        match self.0 {\n");
    for (id, rules) in clause_groups(cards, super::declarations::MOVEMENT_RULES) {
        writeln!(out, "            {id} => &[{}], // {}", rules.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "), cards[id].name).unwrap();
    }
    out.push_str("            _ => &[],\n        }\n    }\n");
    out.push_str("    pub(crate) fn conditional_keywords(self) -> &'static [(crate::catalog::minion_modifiers::KeywordCondition, u32)] {\n        use crate::catalog::minion_modifiers::KeywordCondition::*;\n        use crate::cards::Keywords;\n        match self.0 {\n");
    let mut keywords = std::collections::BTreeMap::<usize, Vec<String>>::new();
    for &(text, condition, keyword) in CONDITIONAL_KEYWORDS {
        let mut found = false;
        for (id, slot) in slots.iter().enumerate() {
            if slot.sources.iter().any(|(_, b)| *b == Bound::When(condition, keyword)) {
                found = true;
                let mask = format!("{keyword:?}").to_uppercase();
                keywords.entry(id).or_default().push(format!("({condition:?}, Keywords::{mask})"));
            }
        }
        assert!(found, "review clause {text}");
    }
    for (id, rules) in keywords {
        writeln!(out, "            {id} => &[{}], // {}", rules.join(", "), cards[id].name).unwrap();
    }
    out.push_str("            _ => &[],\n        }\n    }\n");
    out.push_str("    pub(crate) fn entry_copy_rule(self) -> Option<crate::ecs::identity::CopySource> {\n        use crate::ecs::identity::CopySource;\n        match self.0 {\n");
    for &(_, _, requirement) in super::declarations::ENTRY_COPY_RULES {
        let mut found = false;
        for (id, slot) in slots.iter().enumerate() {
            if slot.sources.iter().any(|(_, b)| *b == Bound::Copy(requirement)) {
                let name = &cards[id].name;
                writeln!(out, "            {id} => Some(CopySource::{requirement:?}), // {name}").unwrap();
                found = true;
            }
        }
        assert!(found, "review entry copy source {requirement:?}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn zero_unless_adjacent(self) -> Option<crate::catalog::minion_modifiers::AdjacentAlly> {\n        use crate::catalog::minion_modifiers::AdjacentAlly;\n        match self.0 {\n");
    for &(text, rule) in ZERO_UNLESS_ADJACENT {
        let mut found = false;
        for (id, slot) in slots.iter().enumerate() {
            if slot.sources.iter().any(|(_, b)| *b == Bound::Require(rule)) {
                found = true;
                writeln!(out, "            {id} => Some(AdjacentAlly::{rule:?}), // {}", cards[id].name).unwrap();
            }
        }
        assert!(found, "review adjacent power requirement {rule:?} {text}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn minion_passive(self) -> Option<crate::sites::rules::MinionPassive> {\n        use crate::sites::rules::MinionPassive;\n        match self.0 {\n");
    let mut emitted_passives = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::MINION_PASSIVE_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && (card.text == printed || card.text.lines().any(|l| l == printed)) {
                found = true;
                if emitted_passives.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review minion passive {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    let knights = ids(cards, |card| card.name.split(|c: char| !c.is_alphanumeric())
        .any(|word| matches!(word, "Knight" | "Knights" | "Sir" | "Dame")));
    let rivers = ids(cards, |card| card.kind == "Site" && card.name.contains("River"));
    assert!(!knights.is_empty() && !rivers.is_empty(), "missing printed name groups");
    writeln!(out, "    pub(crate) fn is_knight_sir_or_dame(self) -> bool {{ matches!(self.0, {knights}) }}").unwrap();
    writeln!(out, "    pub(crate) fn has_river_name(self) -> bool {{ matches!(self.0, {rivers}) }}").unwrap();
    // A site that adds Genesis to a Deathrite cannot add a second copy of
    // an ability that already fires at both checkpoints.
    let combined = cards.iter().zip(slots).enumerate().filter_map(|(id, (card, slot))| {
        let shared = crate::routes::shared_genesis(card) || slot.sources.iter().any(|(_, bound)| {
            matches!(bound, Bound::Resolution(index) if DEFINITIONS[*index].1.repeated_trigger().is_some())
        });
        assert_eq!(shared, card.text.lines().any(|s| s.starts_with("Genesis & Deathrite →")),
            "review combined trigger on {}", card.name);
        shared.then(|| id.to_string())
    }).collect::<Vec<_>>().join(" | ");
    writeln!(out, "    pub(crate) fn has_combined_genesis_deathrite(self) -> bool {{ matches!(self.0, {combined}) }}").unwrap();
    let genesis = ids(cards, has_standalone_genesis);
    assert!(!genesis.is_empty(), "missing standalone Genesis abilities");
    writeln!(out, "    pub(crate) fn has_standalone_genesis(self) -> bool {{ matches!(self.0, {genesis}) }}").unwrap();
    out.push_str("    pub(crate) fn unit_genesis(self) -> Option<crate::summon::unit_genesis::UnitGenesis> {\n        use crate::summon::unit_genesis::{UnitArea, UnitFilter, UnitGenesis};\n        match self.0 {\n");
    let mut emitted_unit_genesis = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::UNIT_GENESIS_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && (card.text == printed || card.text.lines().any(|l| l == printed)) {
                found = true;
                if emitted_unit_genesis.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review unit genesis {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn unit_activated(self) -> Option<crate::hooks::minions::activated::UnitActivatedSpec> {\n        use crate::hooks::minions::activated::{UnitActivated, UnitActivatedSpec};\n        match self.0 {\n");
    let mut emitted_unit_activated = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::UNIT_ACTIVATED_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && (card.text == printed || card.text.lines().any(|l| l == printed)) {
                found = true;
                if emitted_unit_activated.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review unit activated {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn unit_rule_ability(self) -> Option<crate::hooks::units_artifacts::UnitRuleAbilitySpec> {\n        use crate::hooks::units_artifacts::{TargetRange, UnitRuleAbility, UnitRuleAbilitySpec};\n        match self.0 {\n");
    let mut emitted_unit_rule_ability = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::UNIT_RULE_ABILITIES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_unit_rule_ability.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review unit rule ability {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn unit_rule_deathrite(self) -> Option<crate::hooks::units_artifacts::UnitRuleDeathrite> {\n        use crate::hooks::units_artifacts::UnitRuleDeathrite;\n        match self.0 {\n");
    let mut emitted_unit_rule_deathrite = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::UNIT_RULE_DEATHRITES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_unit_rule_deathrite.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review unit rule deathrite {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn hook_deathrite(self) -> Option<crate::hooks::minions::deathrite::HookDeathrite> {\n        use crate::hooks::minions::deathrite::HookDeathrite;\n        match self.0 {\n");
    let mut emitted_hook_deathrite = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::HOOK_DEATHRITE_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_hook_deathrite.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review hook deathrite {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn hook_end_of_turn(self) -> Option<HookEndOfTurn> {\n        match self.0 {\n");
    let mut emitted_hook_end_of_turn = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::HOOK_END_OF_TURN_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_hook_end_of_turn.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review hook end of turn {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn combat_rule(self) -> Option<crate::catalog::minion_combat::CombatRule> {\n        use crate::catalog::minion_combat::CombatRule;\n        match self.0 {\n");
    let mut emitted_combat_rule = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::COMBAT_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_combat_rule.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review combat rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn permanent_static_rule(self) -> Option<crate::catalog::artifacts_avatars::PermanentStaticRule> {\n        use crate::catalog::artifacts_avatars::{EntryBlockFilter, PermanentStaticRule};\n        match self.0 {\n");
    let mut emitted_perm_static = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::PERMANENT_STATIC_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l.trim() == printed) {
                found = true;
                if emitted_perm_static.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review permanent static rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn site_aura_static_rule(self) -> Option<crate::catalog::sites_auras::SiteAuraStaticRule> {\n        use crate::catalog::sites_auras::SiteAuraStaticRule;\n        match self.0 {\n");
    let mut emitted_site_aura_static = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::SITE_AURA_STATIC_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_site_aura_static.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review site aura static rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn sentinel_trap_damage(self) -> Option<i16> {\n        match self.0 {\n");
    let mut emitted_sentinel = BTreeSet::new();
    for &(kind, printed, dmg) in super::declarations::SENTINEL_TRAP_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_sentinel.insert(id) {
                    writeln!(out, "            {id} => Some({dmg}), // {}", card.name).unwrap();
                }
            }
        }
        assert!(found, "review sentinel trap rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn minion_entry_rule(self) -> Option<crate::catalog::minion_entry::MinionEntryRule> {\n        use crate::catalog::minion_entry::MinionEntryRule;\n        match self.0 {\n");
    let mut emitted_minion_entry = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::MINION_ENTRY_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_minion_entry.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review minion entry rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn minion_trigger_rule(self) -> Option<crate::catalog::minion_triggers::MinionTriggerRule> {\n        use crate::catalog::minion_triggers::MinionTriggerRule;\n        match self.0 {\n");
    let mut emitted_minion_trigger = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::MINION_TRIGGER_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_minion_trigger.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review minion trigger rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn unit_projectile_rule(self) -> Option<crate::catalog::unit_projectiles::UnitProjectileRule> {\n        use crate::catalog::unit_projectiles::UnitProjectileRule;\n        match self.0 {\n");
    let mut emitted_unit_proj = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::UNIT_PROJECTILE_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_unit_proj.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review unit projectile rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn turn_choice_rule(self) -> Option<crate::catalog::minion_turn_choices::TurnChoiceRule> {\n        use crate::catalog::minion_turn_choices::TurnChoiceRule;\n        match self.0 {\n");
    let mut emitted_turn_choice = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::TURN_CHOICE_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_turn_choice.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review turn choice rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn genesis_zone_rule(self) -> Option<crate::catalog::genesis_zones::GenesisZoneRule> {\n        use crate::catalog::genesis_zones::GenesisZoneRule;\n        match self.0 {\n");
    let mut emitted_genesis_zone = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::GENESIS_ZONE_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_genesis_zone.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review genesis zone rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn search_rule(self) -> Option<crate::search::SearchRule> {\n        use crate::search::SearchRule;\n        match self.0 {\n");
    let mut emitted_search = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::SEARCH_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                if emitted_search.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review search rule {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn end_turn_policy(self) -> Option<crate::turn::end::EndTurnPolicy> {\n        use crate::turn::end::EndTurnPolicy;\n        match self.0 {\n");
    let mut emitted_end_turn = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::END_TURN_POLICY_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && printed.on(card) {
                found = true;
                assert!(emitted_end_turn.insert(id), "conflicting turn policies on {}", card.name);
                writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
            }
        }
        assert!(found, "review end turn policy {}", printed.line);
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn start_turn_policy(self) -> Option<crate::turn::start::StartTurnPolicy> {\n        use crate::turn::start::StartTurnPolicy;\n        match self.0 {\n");
    let mut emitted_start_turn = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::START_TURN_POLICY_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && printed.on(card) {
                found = true;
                assert!(emitted_start_turn.insert(id), "conflicting turn policies on {}", card.name);
                writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
            }
        }
        assert!(found, "review start turn policy {}", printed.line);
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn carried_by_beast(self) -> bool {\n        matches!(self.0,\n");
    let mut emitted_beast = BTreeSet::new();
    for &(kind, printed) in super::declarations::CARRIED_BY_BEAST_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.lines().any(|l| l == printed) {
                found = true;
                emitted_beast.insert(id);
            }
        }
        assert!(found, "review carried by beast rule {printed}");
    }
    let beast_ids: Vec<String> = emitted_beast.into_iter().map(|id| id.to_string()).collect();
    writeln!(out, "            {}", beast_ids.join(" | ")).unwrap();
    out.push_str("        )\n    }\n");
    out.push_str("    pub(crate) fn kill_trigger_policy(self) -> Option<crate::catalog::warp::KillTriggerPolicy> {\n        use crate::catalog::warp::KillTriggerPolicy;\n        match self.0 {\n");
    let mut emitted_kill = BTreeSet::new();
    for &(kind, printed, spec) in super::declarations::KILL_TRIGGER_POLICY_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text.contains(printed) {
                found = true;
                if emitted_kill.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review kill trigger policy {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn immediate_magic_rule(self) -> Option<crate::catalog::immediate_magic::ImmediateMagicRule> {\n        use crate::catalog::immediate_magic::ImmediateMagicRule;\n        match self.0 {\n");
    let mut emitted_immediate_magic = BTreeSet::new();
    for &(printed, _, spec) in super::declarations::IMMEDIATE_MAGIC_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == "Magic" && card.text == printed {
                found = true;
                if emitted_immediate_magic.insert(id) {
                    writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                }
            }
        }
        assert!(found, "review immediate magic {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn deck_look_rule(self) -> Option<crate::sites::river_genesis::OrderRule> {\n        use crate::sites::river_genesis::OrderRule;\n        match self.0 {\n");
    for (id, kind, name) in unique_text_bindings(cards, "deck look rule", super::declarations::DECK_LOOK_RULES) {
        writeln!(out, "            {id} => Some(OrderRule::{kind}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn water_flood_rule(self) -> Option<crate::catalog::water_avatar::WaterFloodRule> {\n        use crate::catalog::water_avatar::WaterFloodRule;\n        match self.0 {\n");
    for (id, rule, name) in unique_text_bindings(cards, "water flood rule", super::declarations::WATER_FLOOD_RULES) {
        writeln!(out, "            {id} => Some({rule}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn egg_rule(self) -> Option<crate::artifact_life::Egg> {\n        use crate::artifact_life::Egg;\n        match self.0 {\n");
    for (id, life_delta, name) in unique_text_bindings(cards, "egg rule", super::declarations::EGG_RULES) {
        writeln!(out, "            {id} => Some(Egg {{ life_delta: {life_delta} }}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn death_life_rule(self) -> Option<crate::artifact_life::DeathLifeRule> {\n        use crate::artifact_life::DeathLifeRule;\n        match self.0 {\n");
    for (id, rule, name) in unique_text_bindings(cards, "death life rule", super::declarations::DEATH_LIFE_RULES) {
        writeln!(out, "            {id} => Some({rule}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn unit_transport_ongoing(self) -> Option<crate::ecs::attachment::UnitTransport> {\n        use crate::ecs::attachment::UnitTransport;\n        match self.0 {\n");
    for (id, kind, name) in unique_text_bindings(cards, "ongoing unit transport", super::declarations::UNIT_TRANSPORT_ONGOING) {
        writeln!(out, "            {id} => Some(UnitTransport::{kind}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn unit_transport(self) -> Option<crate::ecs::attachment::UnitTransport> {\n        use crate::ecs::attachment::UnitTransport;\n        match self.0 {\n");
    for (id,c) in cards.iter().enumerate(){
        if let Some(core_plans::Special::PickupAdjacentEnemies{weaker_only,disable})=core_plans::special(c){
            writeln!(out,"            {id} => Some(UnitTransport::AdjacentEnemies {{ weaker_only: {weaker_only}, disable: {disable} }}), // {}",c.name).unwrap();
        }
    }
    for (id, kind, name) in unique_text_bindings(cards, "unit transport", super::declarations::UNIT_TRANSPORTS) {
        writeln!(out, "            {id} => Some(UnitTransport::{kind}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    for (method, label, table) in [
        ("casts_top_dragon_discount", "cradle artifact", super::declarations::CRADLE_ARTIFACTS),
        ("recasts_banished_dead_minion", "deathspeaker avatar", super::declarations::DEATHSPEAKER_AVATARS),
        ("extends_surface_range", "surface range site", super::declarations::SURFACE_RANGE_SITES),
    ] {
        writeln!(out, "    pub(crate) fn {method}(self) -> bool {{\n        match self.0 {{").unwrap();
        for (id, val, name) in unique_text_bindings(cards, label, table) {
            writeln!(out, "            {id} => {val}, // {name}").unwrap();
        }
        out.push_str("            _ => false,\n        }\n    }\n");
    }
    out.push_str("    pub(crate) fn steps_after_ranged_strike(self) -> bool {\n        match self.0 {\n");
    for (id, card) in cards.iter().enumerate() {
        if super::declarations::strikes(card).any(|(_,rule)|rule == super::declarations::StrikePolicy::MayStepAfterRanged) {
            writeln!(out, "            {id} => true, // {}",card.name).unwrap();
        }
    }
    out.push_str("            _ => false,\n        }\n    }\n");
    out.push_str("    pub(crate) fn allies_wrap_vertical(self) -> bool {\n        match self.0 {\n");
    let mut wrap_found = false;
    for (id, card) in cards.iter().enumerate() {
        if card.kind == "Minion" && card.clause(super::declarations::VERTICAL_WRAP_CLAUSE) {
            writeln!(out, "            {id} => true, // {}", card.name).unwrap();
            wrap_found = true;
        }
    }
    assert!(wrap_found, "review vertical wrap clause");
    out.push_str("            _ => false,\n        }\n    }\n");
    out.push_str("    pub(crate) fn avatar_site_action(self) -> Option<crate::sites::play::AvatarSiteAction> {\n        use crate::sites::play::AvatarSiteAction;\n        match self.0 {\n");
    for (id, slot) in slots.iter().enumerate() {
        let card = &cards[id];
        if let Some(draw) = core_plans::site_action(card).or_else(|| slot.sources.iter().any(|(_, b)| *b == Bound::TapSite).then_some(true)) {
            writeln!(out, "            {id} => Some(AvatarSiteAction {{ play_from_hand: true, draw_from_atlas: {draw} }}), // {}", card.name).unwrap();
        }
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    out.push_str("    pub(crate) fn marked_cast_policy(self) -> Option<crate::casting::minion::MarkedCastPolicy> {\n        use crate::casting::minion::MarkedCastPolicy;\n        match self.0 {\n");
    let mut found = false;
    for (id, slot) in slots.iter().enumerate() {
        for (_, b) in &slot.sources {
            if let Bound::MarkedCast(setup_squares, discount) = *b {
                writeln!(out, "            {id} => Some(MarkedCastPolicy {{ setup_squares: {setup_squares}, discount: {discount} }}), // {}", cards[id].name).unwrap();
                found = true;
            }
        }
    }
    assert!(found, "review marked cast");
    out.push_str("            _ => None,\n        }\n    }\n");
    for &(text, rules) in MINION_CAST {
        assert!(slots.iter().any(|s| s.sources.iter().any(|(_, b)| *b == Bound::Cast(rules))),
            "review missing cast instruction {text}");
    }
    emit_cast_rules(cards, slots, &mut out);
    out.push_str("    pub(crate) fn death_preventions(self) -> u8 {\n        match self.0 {\n");
    for (id, slot) in slots.iter().enumerate() {
        if let Some(limit) = slot.preventions {
            writeln!(out, "            {id} => {limit}, // {}", cards[id].name).unwrap();
        }
    }
    out.push_str("            _ => 0,\n        }\n    }\n");
    for rule in [RandomRule::AllByBearerController, RandomRule::OpposingByUnitController] {
        let method = rule.method();
        writeln!(out, "    pub(crate) fn {method}(self) -> bool {{\n        match self.0 {{").unwrap();
        let mut found = false;
        for (id, slot) in slots.iter().enumerate() {
            if slot.random == Some(rule) {
                writeln!(out, "            {id} => true, // {}", cards[id].name).unwrap();
                found = true;
            }
        }
        assert!(found, "missing {rule:?}");
        out.push_str("            _ => false,\n        }\n    }\n");
    }
    out.push_str("    pub(crate) fn equipment_ranged_range(self) -> u8 {\n        match self.0 {\n");
    for (id, range, name) in unique_text_bindings(cards, "equipment ranged range", super::declarations::EQUIPMENT_RANGED_RANGE) {
        writeln!(out, "            {id} => {range}, // {name}").unwrap();
    }
    out.push_str("            _ => 0,\n        }\n    }\n");
    out.push_str("    pub(crate) fn omphalos_elements(self) -> u8 {\n        use crate::cards::Elements;\n        match self.0 {\n");
    for (id, mask, name) in unique_text_bindings(cards, "omphalos elements", super::declarations::OMPHALOS_ELEMENTS) {
        writeln!(out, "            {id} => {mask}, // {name}").unwrap();
    }
    out.push_str("            _ => 0,\n        }\n    }\n");
    out.push_str("    pub(crate) fn minion_condition(self) -> Option<crate::sites::rules::MinionCondition> {\n        use crate::sites::rules::MinionCondition;\n        match self.0 {\n");
    for &(kind, printed, spec) in super::declarations::MINION_CONDITION_RULES {
        let mut found = false;
        for (id, card) in cards.iter().enumerate() {
            if card.kind == kind && card.text == printed {
                writeln!(out, "            {id} => Some({}), // {}", spec.emit(), card.name).unwrap();
                found = true;
            }
        }
        assert!(found, "review minion condition {printed}");
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    artifact_activations(cards, &mut out);
    site_transforms(cards, &mut out);
    out.push_str("    pub(crate) fn site_income(self) -> crate::sites::rules::SiteIncome {\n        use crate::sites::rules::SiteIncome;\n        match self.0 {\n");
    for &(condition, clause) in SITE_INCOME_RULES {
        let group = ids(cards, |c| c.kind == "Site" && c.clause(clause));
        assert!(!group.is_empty(), "review changed site income: {condition:?}");
        writeln!(out, "            {group} => SiteIncome::{condition:?},").unwrap();
    }
    out.push_str("            _ => SiteIncome::Standard,\n        }\n    }\n");
    let seasonal = ids(cards, |c| c.kind == "Site" && c.clause(SEASONAL_RIVER_CLAUSE));
    assert!(!seasonal.is_empty(), "review changed seasonal river genesis");
    writeln!(out, "    pub(crate) fn is_seasonal_river(self) -> bool {{ matches!(self.0, {seasonal}) }}").unwrap();
    for &(method, name, expected) in super::declarations::AVATAR_RULES {
        let group = ids(cards, |c| c.kind == "Avatar" && c.name == name && c.text.contains(expected));
        assert!(!group.is_empty(), "review changed avatar rule for {name}");
        writeln!(out,"    pub fn {method}(self) -> bool {{ matches!(self.0, {group}) }}").unwrap();
    }
    let unlimited = super::declarations::UNLIMITED_SPELLS;
    for &(name, clause) in unlimited {
        assert!(cards.iter().any(|c| c.kind == "Minion" && c.name == name && c.clause(clause)),
            "review changed spellbook allowance for {name}");
    }
    let group = ids(cards, |c| unlimited.iter().any(|&(name, _)| c.name == name));
    writeln!(out, "    pub(crate) fn unlimited_spellbook_copies(self) -> bool {{ matches!(self.0, {group}) }}").unwrap();
    for &(symbol, kind, name, clause) in super::declarations::CHECKED_EFFECT_SOURCES {
        let mut matches = cards.iter().filter(|c| c.kind == kind && c.clause(clause));
        let card = matches.next().unwrap_or_else(|| panic!("review changed effect for {name}"));
        assert_eq!(card.name, name, "review effect attribution for {symbol}");
        assert!(matches.next().is_none(), "review additional source of {symbol}");
    }
    for &(method, kind, name) in super::declarations::CARD_ROLES {
        let group = ids(cards, |c| c.kind == kind && c.name == name);
        assert!(!group.is_empty(), "review changed role for {name}");
        writeln!(out, "    pub(crate) fn {method}(self) -> bool {{ matches!(self.0, {group}) }}").unwrap();
    }
    for &(method, kind, clause) in super::declarations::PRINTED_RULES {
        let group = ids(cards, |c| c.kind == kind && c.clause(clause));
        assert!(!group.is_empty(), "review changed printed rule for {method}");
        writeln!(out, "    pub(crate) fn {method}(self) -> bool {{ matches!(self.0, {group}) }}").unwrap();
    }
    for &(method, name, expected) in super::declarations::RULE_PERMISSIONS {
        let group = ids(cards, |c| c.name == name && c.text.contains(expected));
        assert!(!group.is_empty(), "review changed rule for {name}");
        writeln!(out,"    pub(crate) fn {method}(self) -> bool {{ matches!(self.0, {group}) }}").unwrap();
    }
    use super::declarations::BEARS;
    let minion = |name: &str| {
        cards.iter().position(|c| c.kind == "Minion" && c.name == name)
            .unwrap_or_else(|| panic!("missing minion {name}"))
    };
    collection_rules(cards, &mut out);
    let alpha_beast = |card: &Card| {
        card.kind == "Minion" && !token(card) && card.subtype("Beast")
            && card.sets.iter().any(|set| set == "Alpha")
    };
    let pool = cards.iter().enumerate().filter(|(_, c)| alpha_beast(c))
        .map(|(id, _)| format!("crate::cards::CardId({id})")).collect::<Vec<_>>();
    assert!(!pool.is_empty(), "missing Alpha Beasts");
    writeln!(out, "    pub(crate) const ALPHA_BEASTS: &'static [Self] = &[{}];", pool.join(", ")).unwrap();
    out.push_str("    pub(crate) fn alpha_printing(self) -> Option<AlphaPrinting> {\n        match self.0 {\n");
    for &(name, cost, power) in super::declarations::ALPHA_BEAST_PRINTINGS {
        let id = minion(name);
        let face = &cards[id];
        assert!(alpha_beast(face) && face.attack == face.defence, "review Alpha printing for {name}");
        let power_delta = i8::try_from(i16::from(power) - i16::from(face.attack.expect("printed power"))).expect("Alpha power adjustment");
        writeln!(out, "            {id} => Some(AlphaPrinting {{ cost: {cost}, power_delta: {power_delta} }}), // {name}").unwrap();
    }
    out.push_str("            _ => None,\n        }\n    }\n");
    let bears = BEARS.iter().map(|name| minion(name).to_string()).collect::<Vec<_>>().join(" | ");
    writeln!(out, "    pub(crate) fn is_bear(self) -> bool {{ matches!(self.0, {bears}) }}").unwrap();
    out.push_str("    pub(crate) fn is_cemetery_bear(self) -> bool { self.is_bear() || matches!(self.special_action(),Some(SpecialAction::TransformMortalOrBearFromHand{..})) }\n");
    let targeted = ids(cards, |c| c.text.lines().any(|line| line.split_once('→')
        .is_some_and(|(_, effect)| effect.split_whitespace().any(|w| w.eq_ignore_ascii_case("target")))));
    writeln!(out, "    pub(crate) fn has_targeted_ability(self) -> bool {{ matches!(self.0, {targeted}) }}").unwrap();
    out.push_str("}\n");
    out.push_str("\npub(crate) struct AlphaPrinting {\n    pub cost: u8,\n    pub power_delta: i8,\n}\n");
    for (index, (phase, _)) in REVEAL_PHASES.into_iter().enumerate() {
        writeln!(out, "
impl crate::cards::CardId {{
    pub const fn {phase}_reveal(self) -> Option<crate::reveal::RevealTop> {{
        use crate::reveal::*;
        match self.0 {{").unwrap();
        let mut found = false;
        for (id, slot) in slots.iter().enumerate() {
            let Some(reveal) = &slot.reveals[index] else { continue };
            let rule = emit_reveal(reveal);
            writeln!(out, "            {id} => Some({rule}),").unwrap();
            found = true;
        }
        assert!(found, "missing {phase} spellbook reveals");
        out.push_str("            _ => None,\n        }\n    }\n}\n");
    }
    fn printed_rules<T: Copy + std::fmt::Display>(
        out: &mut String, cards: &[Card], ty: &str, method: &str,
        rules: &[(&str, &str, T)],
    ) {
        writeln!(out, "\n#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub(crate) enum {ty} {{").unwrap();
        let mut variants = BTreeSet::new();
        for (_, _, effect) in rules {
            if variants.insert(effect.to_string()) {
                writeln!(out, "    {effect},").unwrap();
            }
        }
        writeln!(out, "}}\nimpl crate::cards::CardId {{\n    pub(crate) fn {method}(self) -> Option<{ty}> {{\n        Some(match self.0 {{").unwrap();
        for (id, effect, name) in unique_text_bindings(cards, ty, rules) {
            writeln!(out, "            {id} => {ty}::{effect}, // {name}").unwrap();
        }
        out.push_str("            _ => return None,\n        })\n    }\n}\n");
    }
    printed_rules(&mut out, cards, "SitePlacement", "placement", super::declarations::SITE_PLACEMENTS);
    printed_rules(&mut out, cards, "WallRule", "wall_rule", super::declarations::WALL_RULES);
    out
}

pub fn artifact_subtypes(cards: &[Card]) -> String {
    let instruments = ids(cards, |c| c.kind == "Artifact" && c.subtype("Instruments"));
    let documents = ids(cards, |c| c.kind == "Artifact" && c.subtype("Document"));
    let weapons_or_armor = ids(cards, |c| {
        c.kind == "Artifact" && (c.subtype("Weapon") || c.subtype("Armor"))
    });
    assert!(
        !instruments.is_empty() && !documents.is_empty() && !weapons_or_armor.is_empty(),
        "missing artifact subtype data"
    );
    format!(
        "// Generated from upstream artifact subtypes.\nimpl crate::cards::CardId {{\n    pub(crate) fn is_instrument(self) -> bool {{\n        matches!(self.0, {instruments})\n    }}\n    pub fn is_document(self) -> bool {{\n        matches!(self.0, {documents})\n    }}\n    pub fn is_weapon_or_armor(self) -> bool {{\n        matches!(self.0, {weapons_or_armor})\n    }}\n}}\n"
    )
}

#[path = "layers.rs"]
mod layers;

fn continuous_properties(out: &mut String, cards: &[Card], index: &HashMap<&str, usize>) {
    let royalty = ids(cards, |c| c.name.split(|ch: char| !ch.is_alphanumeric())
        .any(|word| matches!(word, "King" | "Queen" | "Queene" | "Prince" | "Princess")));
    writeln!(out, "\nimpl CardId {{\n    pub(crate) fn is_royalty(self) -> bool {{ matches!(self.0, {royalty}) }}").unwrap();
    for (property, names) in [
        ("resists_deed", &["Bedrock"][..]),
        ("supplies_water_while_active", &["Mismanaged Mortuary"]),
        ("animates_as_flying_automaton", &["Tombstone Wardens"]),
        ("innate_spellcaster", &["Wicker Manikin"]),
        ("requires_disable_check", &["Hollow One", "Stone-gaze Gorgons", "A Yeti So Shy"]),
        ("intrinsic_voidwalk", &["Jormungand"]),
    ] {
        let group = names.iter().map(|name| index[*name].to_string()).collect::<Vec<_>>().join(" | ");
        writeln!(out, "    pub(crate) fn {property}(self) -> bool {{ matches!(self.0, {group}) }}").unwrap();
    }
    out.push_str("}\n");
    layers::emit(out, cards, index);
}

#[cfg(test)]
pub fn cards(cards: &[Card], index: &HashMap<&str, usize>) -> String {
    emit_cards(cards, index, &bind_cards(cards))
}

pub fn emit_cards(cards: &[Card], index: &HashMap<&str, usize>, slots: &[Slots]) -> String {
    let mut out = definitions(cards);
    continuous_properties(&mut out, cards, index);
    out.push_str("\npub(crate) fn is_desert_site(card: CardId) -> bool {\n    ");
    let group = ids(cards, |c| {
        c.kind == "Site" && (has!(&c.name, r"(?i)\bdesert\b") || c.subtype("Desert"))
    });
    assert!(!group.is_empty());
    writeln!(out, "matches!(card.0, {group})").unwrap();
    out.push('}');

    out.push_str("\n\npub(crate) fn reactivates_desert_genesis(card: CardId) -> bool {\n    ");
    let group = ids(cards, |c| c.kind == "Site" && c.text == REACTIVATE_DESERT_GENESIS_TEXT);
    assert!(!group.is_empty());
    writeln!(out, "matches!(card.0, {group})").unwrap();
    out.push('}');

    // Pending paid offers serialize the variant name. Keep it stable across
    // catalogue reordering and derive its ID from the same token symbol.
    let paid: BTreeSet<_> = cards.iter().filter_map(paid_token_rule).collect();
    out.push_str("\n\n#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n#[cfg_attr(feature = \"ecs-replay\", derive(serde::Serialize))]\npub(crate) enum PaidToken {\n");
    for symbol in &paid {
        writeln!(out, "    {symbol},").unwrap();
    }
    out.push_str("}\nimpl PaidToken {\n    pub(crate) fn card(self) -> CardId {\n        match self {\n");
    for symbol in &paid {
        writeln!(out, "            Self::{symbol} => crate::cards::named::{symbol},").unwrap();
    }
    out.push_str("        }\n    }\n}");
    out.push_str("\n\npub(crate) fn site_genesis(card: CardId) -> Option<crate::ecs::site_genesis::Rule> {\n    use crate::ecs::site_genesis::Rule;\n    match card.0 {\n");
    sites(&mut out, cards, slots);
    rows(&mut out, cards, |c| {
        paid_token_rule(c).map(|kind| {
            format!("Some(Rule::PaidToken(PaidToken::{kind}))")
        })
    });
    out.push_str("        _ => None,\n    }\n}");
    out.push_str("\n\npub(crate) fn temporary_genesis_affinity(card: CardId) -> Option<Thresholds> {\n    match card.0 {\n");
    rows(&mut out, cards, |c| {
        temp_genesis_affinity_rule(c).map(|value| format!("Some({})", format_affinity(value)))
    });
    out.push_str("        _ => None,\n    }\n}");
    out.push('\n');
    minion_types(&mut out, cards);
    ongoing_grants(&mut out, cards, slots);
    out.push_str("\n\npub(crate) fn is_tower_site(card: CardId) -> bool {\n    match card.0 {\n");
    rows(&mut out, cards, |c| {
        (c.kind == "Site" && has!(&c.name, r"(?:\b(?:Tower|Spire)|Watchtower)$"))
            .then(|| "true".into())
    });
    out.push_str("        _ => false,\n    }\n}");
    out.push_str("\n\npub(crate) fn required_cast_region(card: CardId) -> Option<Region> {\n    match card.0 {\n");
    rows(&mut out, cards, |c| {
        let r = match c.required_region()? {
            "surface" => "Surface",
            "underground" => "Underground",
            "underwater" => "Underwater",
            "void" => "Void",
            other => panic!("unknown region {other}"),
        };
        Some(format!("Some(Region::{r})"))
    });
    out.push_str("        _ => None,\n    }\n}");
    out.push_str("\n\npub(crate) fn casts_minion_from_cemetery(card: CardId) -> bool {\n    match card.0 {\n");
    rows(&mut out, cards, |c| {
        (c.kind == "Minion" && c.has(crate::dsl::traits::Property::CastFromCemetery)).then(|| "true".into())
    });
    out.push_str("        _ => false,\n    }\n}");
    out.push_str(
        "\n\npub fn trap_disguise(card: CardId) -> Option<CardId> {\n    match card.0 {\n",
    );
    rows(&mut out, cards, |c| {
        if !c.has(crate::dsl::traits::Property::Trap) {
            return None;
        }
        let i = ELEMENTS
            .iter()
            .position(|k| c.thresholds[k].as_u64().unwrap_or(0) > 0)
            .expect("trap needs a threshold");
        Some(format!(
            "Some(CardId({}))",
            index[["Spire", "Valley", "Wasteland", "Stream"][i]]
        ))
    });
    out.push_str("        _ => None,\n    }\n}");
    out.push_str(
        "\n\npub(crate) fn aura_duration(card: CardId) -> Option<u8> {\n    match card.0 {\n",
    );
    rows(&mut out, cards, |c| aura_duration(c).map(|turns| format!("Some({turns})")));
    out.push_str("        _ => None,\n    }\n}");
    out.push_str("\n\npub(crate) fn strike_damage_heals(card: CardId) -> bool {\n    ");
    let group = ids(cards, |c| super::declarations::strikes(c).any(|(_,rule)|
        rule == super::declarations::StrikePolicy::HealControllerByDealtDamage));
    assert!(!group.is_empty());
    writeln!(out, "matches!(card.0, {group})").unwrap();
    out.push('}');

    out.push_str("\n\npub(crate) fn bearer_gains_faerie(card: CardId) -> bool {\n    ");
    let group = ids(cards, |c| {
        c.kind == "Artifact"
            && c.text
                == "Bearer minion takes no damage from units with 4 or more power, and is also a Faerie."
    });
    assert!(!group.is_empty());
    writeln!(out, "matches!(card.0, {group})").unwrap();
    out.push('}');

    out.push('\n');
    out
}
pub fn unit_casting(cards: &[Card]) -> String {
    let mut out = String::new();
    out.push_str("// @generated by sorcery-codegen — do not edit manually.\nuse crate::cards::{CardDef, CardId, Rarity};\n\npub(super) fn allows_spell(caster: CardId, spell: &CardDef) -> bool {\n    match caster.0 {\n");
    rows(&mut out, cards, casting);
    out.push_str("        _ => true,\n    }\n}");
    out.push('\n');
    out
}
#[path = "prevention_ops.rs"]
mod prevention_ops;
#[path = "prevention.rs"]
mod prevention;
pub use prevention::damage_prevention;

const REDIRECT_DRAW:&str="If he dies from damage taken this way, draw a card.";
fn redirect_binding(c:&Card)->Option<(&'static str,crate::declarations::Redirect,bool)>{
    let mut rows=crate::declarations::REDIRECTIONS.iter().filter_map(|&(kind,clause,rule)|{
        if c.kind!=kind {return None;}
        let rest=c.text.strip_prefix(clause)?.trim();
        (rest.is_empty() || rest==REDIRECT_DRAW).then_some((clause,rule,!rest.is_empty()))
    });
    let first=rows.next()?;
    assert!(rows.next().is_none(),"conflicting redirects");
    Some(first)
}
pub fn damage_redirect(cards: &[Card]) -> String {
    let mut out = String::new();
    out.push_str("// @generated by sorcery-codegen — do not edit manually.\nuse super::{Range::*, Recipient::*, Rule};\nuse crate::cards::CardId;\n\npub(super) fn printed_redirection(card: CardId) -> Option<Rule> {\n    match card.0 {\n");
    for &(_,clause,_) in crate::declarations::REDIRECTIONS {
        let mut bindings=cards.iter().enumerate().filter_map(|(id,c)|{
            let (line,rule,draw)=redirect_binding(c)?;
            (line==clause).then_some((id,rule,draw,&c.name))
        });
        let (id,rule,draw,name)=bindings.next().expect("missing redirection");
        assert!(bindings.next().is_none(),"duplicate redirection");
        let after=if draw {".draw_on_death()"}else{""};
        let mode=if rule.optional {"optional"}else{"required"};
        writeln!(out,"        {id} => Some(Rule::{mode}({:?}, {:?}){after}), // {name}",rule.protected,rule.reach).unwrap();
    }
    out.push_str("        _ => None,\n    }\n}\n\n");
    let royalty = ids(cards, |card| card.name.split_whitespace().any(|word|
        matches!(word, "King" | "Queen" | "Queene" | "Prince" | "Princess")));
    writeln!(out, "pub(super) fn royalty(card: CardId) -> bool {{ matches!(card.0, {royalty}) }}").unwrap();
    out
}

#[path = "allocations.rs"]
pub(super) mod allocations;
#[path = "borrowing.rs"]
mod borrowing;
#[path="payments.rs"]
pub(crate) mod payments;
#[path="core_plans.rs"]
pub(crate) mod core_plans;
#[path="encounter_rule.rs"]
pub(crate) mod encounter_rule;
#[path="equipment_rule.rs"]
pub(crate) mod equipment_rule;
#[path="permanent_rule.rs"]
pub(crate) mod permanent_rule;
#[path="battle_rule.rs"]
pub(crate) mod battle_rule;
#[path="terrain_rule.rs"]
pub(crate) mod terrain_rule;
#[path="zone_plan.rs"]
pub(crate) mod zone_plan;
#[path="entry_constraint.rs"]
pub(crate) mod entry_constraint;
#[path="prompted_genesis.rs"]
pub(crate) mod prompted_genesis;
#[path="shot_trigger.rs"]
pub(crate) mod shot_trigger;
#[path="shot_rule.rs"]
pub(crate) mod shot_rule;
#[path="minion_rule.rs"]
pub(crate) mod minion_rule;
#[path = "magic.rs"]
pub(crate) mod magic;
#[path="targeted.rs"]
pub(crate) mod targeted;

fn emit_resolutions(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str("#[allow(dead_code)]\npub(crate) mod resolution {\n");
    out.push_str(&include_str!("resolution_ops.rs").replace("#[derive(", "#[cfg_attr(feature = \"ecs-replay\", derive(serde::Serialize))]\n#[derive("));
    out.push_str("use super::selection::Selection::{self, *};\n");
    out.push_str("type DeploymentFilter = &'static [crate::cards::CardId];\n");
    out.push_str("use crate::cards::CardId as Summoned; use super::named::{Ghoul, Skeleton}; use self::{Timing::*, TurnAction::*, ContactEffect::*, Participants::*, Travel::*, DeckOp::*, Filter::*, Outcome::*, PickCount::*, PickFilter::*, PileAccess::*, Placement::*, Program::*, Reach::*, SearchZone::*, Subject::*};\n");
    out.push_str("impl crate::cards::CardId {\n");
    let mut seen = vec![false; DEFINITIONS.len()];
    for &(event, name) in CHECKPOINTS {
        writeln!(out, "pub(crate) fn {name}_program(self) -> Option<&'static Program> {{ match self.0 {{").unwrap();
        for (id, slot) in slots.iter().enumerate() {
            let Some(index) = slot.programs()[event as usize] else { continue };
            seen[index] = true;
            let program = DEFINITIONS[index].1;
            super::declarations::resolutions::validate(program);
            let expression = match program {
                Program::Order(ops) => format!("Order(&{ops:?})"),
                Program::Find(s) | Program::TapToFind(s) => {
                    let op = if matches!(program, Program::TapToFind(_)) { "TapToFind" } else { "Find" };
                    let super::declarations::resolutions::ops::Search { zones, filter, summon, bound_to_source } = s;
                    format!("{op}(Search {{ zones: &{zones:?}, filter: {filter:?}, summon: {summon:?}, bound_to_source: {bound_to_source} }})")
                }
                Program::DeployAdjacent { top, eligible, also_on_death } => {
                    let ids = cards.iter().enumerate()
                        .filter(|(_, c)| eligible.matches(c))
                        .map(|(id, _)| format!("crate::cards::CardId({id})"))
                        .collect::<Vec<_>>();
                    assert!(!ids.is_empty(), "no eligible cards for {}", eligible.describe());
                    format!("DeployAdjacent {{ top: {top}, eligible: const {{ &[{}] }}, also_on_death: {also_on_death} }}", ids.join(", "))
                }
                _ => format!("{program:?}"),
            };
            writeln!(out, "    {id} => Some(&{expression}), // {}", cards[id].name).unwrap();
        }
        out.push_str("    _ => None,\n} }\n");
    }
    for (i, used) in seen.iter().enumerate() {
        assert!(used, "unbound resolution {}", DEFINITIONS[i].0);
    }
    out.push_str("}\n}\n");
}

#[test]
fn independent_checkpoints_compose_in_any_declaration_order() {
    let mut slots = Slots::default();
    for (id, (_, p)) in DEFINITIONS.iter().enumerate().rev() {
        if matches!(p, Program::MayPushHereAfterMagic { .. } | Program::MayReturnAttackedAllyHere { .. } | Program::RiseOnAllyDeath { .. } | Program::ReturnAtStart { .. } | Program::TapToFind(_) | Program::Order(_) | Program::OnTurn(super::declarations::resolutions::ops::Timing::StartAndEnd, _)) {
            slots.sources.push((id, Bound::Resolution(id)));
        }
    }
    let programs = slots.programs();
    assert!(programs.iter().all(Option::is_some));
    assert_eq!(programs[Checkpoint::Start as usize], programs[Checkpoint::End as usize]);
    assert_ne!(programs[Checkpoint::Genesis as usize], programs[Checkpoint::Activated as usize]);
}

#[test]
#[should_panic(expected = "overlapping resolution checkpoint")]
fn a_second_genesis_cannot_be_silently_shadowed() {
    let slots = Slots {
        sources: DEFINITIONS.iter().enumerate()
            .filter(|(_, (_, p))| matches!(p, Program::Select(_)))
            .take(2).map(|(i, _)| (i, Bound::Resolution(i))).collect(),
        ..Slots::default()
    };
    slots.programs();
}

#[path = "dsl/coverage.rs"]
pub(crate) mod coverage;
