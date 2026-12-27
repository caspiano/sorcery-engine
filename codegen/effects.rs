use crate::compact::Timing as HookTime;
use crate::dsl::programs::{Phase, Income, HOOKS, MANA};
use crate::dsl::printed::exact;
use super::{
    Card, Value,
    catalog::format_affinity,
    declarations::*,
    operand::{Draw, Duration, Hook, Operand, Recipient, Subject},
    vendor::extract,
};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};
mod resolution;
#[cfg(test)]
#[path = "name_audit.rs"]
mod name_audit;

type Ids<'a> = HashMap<&'a str, usize>;
fn lookup<T: Copy>(table: &[(&str, T)], name: &str) -> Option<T> {
    table
        .iter()
        .find_map(|(key, v)| (*key == name).then_some(*v))
}
fn mill(text: &str, count: u8, evidence: &str) -> Operand {
    assert!(!evidence.trim().is_empty());
    let word = match count {
        1 => "spell",
        2 => "two spells",
        3 => "three spells",
        4 => "four spells",
        5 => "five spells",
        _ => panic!("unsupported mill count"),
    };
    assert_eq!(text, format!("Genesis → Discard your top {word}."));
    Operand::MillSpellbook(count)
}
fn site_damage(text: &str, amount: i16) -> Operand {
    assert!(amount > 0);
    assert_eq!(
        text,
        format!("At the end of your turn, deal {amount} damage to this site.")
    );
    Operand::DamageSite(amount)
}
fn end_turn_area(text: &str, amount: i16, subject: Subject) -> Operand {
    assert!(amount > 0);
    let expected = match subject {
        Subject::OtherAdjacentUnits => {
            format!("At the end of your turn, deal {amount} damage to each other adjacent unit.")
        }
        Subject::OtherUnitsHere => {
            format!("At the end of your turn, each other unit here takes {amount} damage.")
        }
        _ => panic!("unsupported end-turn area subject"),
    };
    assert_eq!(text, expected);
    Operand::Area(amount, subject)
}
/// Validate each declaration before coalescing identical instructions. A
/// keyword on another paragraph does not participate in the trigger lookup.
pub(crate) fn printed_trigger(c: &Card) -> Option<Operand> {
    use crate::dsl::printed::InstructionIndex;
    static INDEX: std::sync::LazyLock<InstructionIndex<Operand>> = std::sync::LazyLock::new(|| {
        let mut rows = Vec::new();
        for r in MILL {
            rows.push(("Site", r.printed, mill(r.printed, r.count, r.scenario)));
        }
        for r in DAMAGE_SITE {
            let line = r.printed.rsplit("\n\n").next().unwrap();
            rows.push(("Minion", line, site_damage(line, r.amount)));
        }
        for r in END_TURN_AREA {
            let line = r.printed.rsplit("\n\n").next().unwrap();
            rows.push(("Minion", line, end_turn_area(line, r.amount, r.subject)));
        }
        InstructionIndex::new(&rows)
    });
    let (_, op) = INDEX.bind(&c.kind, &c.text, &c.name)?;
    let count = c
        .text
        .lines()
        .map(str::trim)
        .filter(|line| match op {
            Operand::MillSpellbook(_) => line.starts_with("Genesis →"),
            _ => end_trigger(line),
        })
        .count();
    assert_eq!(count, 1, "multiple triggers for {}", c.name);
    Some(op)
}

// One trigger owns the ordered operations. Separate triggers need independent
// ordering decisions and must never be flattened into this program.
pub(crate) fn end_step_program(kind: &str, name: &str, line: &str) -> Option<Hook> {
    use Subject::*;
    let minion = kind == "Minion";
    let body = match line {
        "Untaps at the end of your turn." if minion => "untap this",
        "Gains Stealth at the end of your turn." if minion => "this gains Stealth",
        _ => line.strip_prefix("At the end of your turn, ")?.strip_suffix('.')?,
    };
    let mut ops = Vec::new();
    for step in body.split(", then ") {
        let op = match step {
            "untap all nearby allies" if minion || kind == "Artifact" =>
                Operand::UntapUnit(NearbyAllies(true)),
            "untap all allies here" if minion || kind == "Artifact" =>
                Operand::UntapUnit(NearbyAllies(false)),
            "untap this" if minion => Operand::UntapUnit(SelfUnit),
            _ if minion && step.strip_prefix("untap ") == Some(name) => Operand::UntapUnit(SelfUnit),
            "this gains Stealth" if minion => grant(SelfUnit),
            "if no enemies are nearby, this gains Stealth" if minion => grant(SelfWithoutNearbyEnemies),
            _ => return None,
        };
        ops.push(op);
    }
    // The artifact dispatcher accepts exactly one proximity operation.
    if kind == "Artifact" && ops.len() != 1 {
        return None;
    }
    Some(Hook { ops, incomplete: false })
}

/// Select a shared Genesis executor from the same policy that supplies its operands.
#[cfg(test)]
pub(crate) fn prompted_genesis(c: &Card) -> Option<&'static str> {
    prompted_genesis_route(c, &crate::catalog::instructions(c))
}

fn prompted_genesis_route(c: &Card, slots: &crate::catalog::Slots) -> Option<&'static str> {
    use MinionEntryRuleSpec as Entry;
    use MinionTriggerRuleSpec as Trigger;
    use TurnChoiceRuleSpec as Turn;
    let mut routes = slots.printed.minion_entry.into_iter().filter_map(|rule| match rule.op {
        Entry::GenesisSilenceAdjacentSite | Entry::GenesisSummonUndyingGhouls{..}
        | Entry::GenesisTapAdjacentEnemyStepAway | Entry::GenesisTapNearbyEnemyDropAll
        | Entry::GenesisDiscardSpellDrawSpell | Entry::GenesisSacrificeMinionOrDamage{..}
        | Entry::GenesisTaxOpponentSpells{..} | Entry::GenesisBounceAdjacentEvilMinion => Some("catalog::minion_entry::genesis"),
        _ => None,
    }).chain(slots.printed.minion_trigger.into_iter().filter_map(|rule| match rule.op {
        Trigger::GenesisPrivateSpell | Trigger::GenesisStepThenStrikeEnemies
        | Trigger::GenesisStrikeOrWardNearbyAvatar | Trigger::GenesisBanishFromOneCemetery{..}
        | Trigger::GenesisStrikeAvatarUnlessDiscard | Trigger::GenesisMayReturnMinionDiedThisTurn
        | Trigger::GenesisBanishBecomeDemon{..} | Trigger::GenesisMayDamageAdjacent{..} => Some("catalog::minion_triggers::genesis"),
        _ => None,
    })).chain(slots.printed.turn_choice.into_iter().filter_map(|rule| {
        matches!(rule.op, Turn::GenesisDrawPrivateSpell).then_some("catalog::minion_turn_choices::genesis")
    }));
    let route = routes.next();
    assert!(routes.next().is_none(), "ambiguous prompted Genesis on {}", c.name);
    route
}

pub(crate) fn genesis_draw(c:&Card)->Option<Draw>{
    GENESIS_COUNTED_DRAW.iter().find(|r| r.kind==c.kind && r.instruction==c.text).map(|r|r.rule)
}
fn counted_draw(text:&str, rule:Draw)->Hook {
    assert!(GENESIS_COUNTED_DRAW.iter().any(|r| r.instruction==text && r.rule==rule));
    Hook::fixed(&[Operand::DrawCounted(rule)])
}
fn grant(target: Subject) -> Operand {
    Operand::GrantKeyword(crate::operand::GrantedKeyword::Stealth, Duration::Permanent, target)
}
fn genesis(c: &Card) -> Hook {
    // The draw belongs to the merge event, never to an ordinary site entry.
    if c.text.trim() == "When the Tower of Babel is built, draw a spell, then you may cast a spell for free." {
        return Hook::fixed(&[]);
    }
    if let Some(op @ Operand::MillSpellbook(_)) = printed_trigger(c) {
        return Hook::fixed(&[op]);
    }
    if let Some(rule) = exact(c, GENESIS_RULES) {
        return Hook::fixed(std::slice::from_ref(rule));
    }
    if let Some(rule) = genesis_draw(c) {
        return counted_draw(&c.text,rule);
    }
    hook_or_extract(c, DrawHook::Genesis)
}
pub(crate) fn single_draw(line: &str) -> Option<(DrawHook, Operand)> {
    let (trigger, draw) = line.split_once(" → ")?;
    let hook = match trigger {
        "Genesis" => DrawHook::Genesis,
        "Deathrite" => DrawHook::Deathrite,
        _ => return None,
    };
    let op = match draw {
        "Draw a spell." => Operand::DrawSpellbook(1),
        "Draw a site." => Operand::DrawAtlas(1),
        _ => return None,
    };
    Some((hook, op))
}

// The local catalogue stores typed operands. Explicit --input also accepts
// historical exports whose hooks are strings.
fn catalogue_hook(value: &Value) -> Hook {
    match value {
        Value::Null => Hook::default(),
        Value::String(source) => extract(Some(source)),
        _ => serde_json::from_value(value.clone()).expect("invalid catalogue hook"),
    }
}

fn declared_hook(c: &Card, phase: Phase) -> Option<Hook> {
    let mut matches = HOOKS.iter().filter(|(kind, line, timing, _)| {
        phase == *timing && c.kind == *kind && c.text.lines().any(|s| s == *line)
    });
    let (_, _, _, ops) = matches.next()?;
    assert!(matches.next().is_none(), "conflicting {phase:?} programs on {}", c.name);
    let prefix = match phase {
        Phase::Genesis => Some("Genesis →"),
        Phase::Deathrite => Some("Deathrite →"),
        Phase::Start => Some("At the start of your turn,"),
        Phase::Cast => None,
    };
    if let Some(prefix) = prefix {
        assert_eq!(c.text.lines().filter(|s| s.starts_with(prefix)).count(), 1,
            "review multiple {phase:?} triggers on {}", c.name);
    } else {
        assert_eq!(c.text.lines().count(), 1, "review cast companion on {}", c.name);
    }
    Some(Hook::fixed(ops))
}

pub(crate) fn income(c: &Card) -> (i64, i64) {
    match exact(c, MANA) {
        Some(Income::Controller(n)) => (n.into(), 0),
        Some(Income::AffectedSite(n)) => (0, n.into()),
        None => (number(&c.script["extraManaEachTurn"]), number(&c.script["auraSiteExtraMana"])),
    }
}

// Keep the exact source of a grammar draw for both emission and ownership checks.
pub(crate) fn grammar_draw(c: &Card, hook: DrawHook) -> Option<(&str, Operand)> {
    let text = c.text.trim();
    if c.kind == "Site" && text == FIRST_ATTACK_DISCARD && hook == DrawHook::Genesis {
        let line = crate::dsl::printed::sentences(FIRST_ATTACK_DISCARD).0;
        let (DrawHook::Genesis, op) = single_draw(line).expect("expected opening draw") else {
            panic!("expected Genesis draw")
        };
        return Some((line, op));
    }
    if c.kind != "Minion" {
        return None;
    }
    let (line, op) = text.lines().find_map(|line| {
        let (phase, op) = single_draw(line)?;
        (phase == hook).then_some((line, op))
    })?;
    let prefix = match hook { DrawHook::Genesis => "Genesis →", DrawHook::Deathrite => "Deathrite →" };
    assert_eq!(text.lines().filter(|s| s.starts_with(prefix)).count(), 1,
        "review multiple {prefix} abilities on {}", c.name);
    Some((line, op))
}

fn hook_or_extract(c: &Card, hook: DrawHook) -> Hook {
    let field = match hook {
        DrawHook::Genesis => "genesis",
        DrawHook::Deathrite => "deathrite",
    };
    let text = c.text.trim();
    if let Some(expected) = lookup(REVIEWED_DRAWS, &c.name) {
        assert_eq!(text, expected, "review companion abilities on {}", c.name);
    }
    if let Some((_, op)) = grammar_draw(c, hook) {
        return Hook::fixed(&[op]);
    }
    let phase = match hook {
        DrawHook::Genesis => Phase::Genesis,
        DrawHook::Deathrite => Phase::Deathrite,
    };
    declared_hook(c, phase).or_else(|| c.compact.hook(match hook { DrawHook::Genesis => HookTime::Genesis, DrawHook::Deathrite => HookTime::Deathrite })).unwrap_or_else(|| catalogue_hook(&c.script[field]))
}
fn positive(text: &str, prefix: &str, suffix: &str) -> Option<i16> {
    let n = text.strip_prefix(prefix)?.strip_suffix(suffix)?;
    if n.starts_with('0') || !n.bytes().all(|b| b.is_ascii_digit()) || n.is_empty() {
        return None;
    }
    Some(n.parse().expect("positive i16 damage"))
}
fn end_trigger(line: &str) -> bool {
    line.starts_with("At the end of your turn,") || line.ends_with(" at the end of your turn.")
}
fn end_turn(c: &Card) -> Hook {
    let triggers = c.text.lines().map(str::trim).filter(|line| end_trigger(line));
    if let Some(program) = triggers.clone().find_map(|line| end_step_program(&c.kind, &c.name, line)) {
        assert_eq!(triggers.count(), 1, "multiple end triggers for {}", c.name);
        return program;
    }
    if let Some(ops) = exact(c, SITE_DRAIN) {
        return Hook::fixed(ops);
    }
    if let Some(op @ (Operand::DamageSite(_) | Operand::Area(..))) = printed_trigger(c) {
        return Hook::fixed(&[op]);
    }
    c.compact.hook(HookTime::End).unwrap_or_else(|| catalogue_hook(&c.script["endOfTurn"]))
}
// Read the detailed cast selector once. The historic CardIr column is
// coarser and still participates in reactions to casting a spell.
fn declared_target(
    c: &Card,
    slots: &crate::catalog::Slots,
    route: Option<crate::routes::CastRoute>,
) -> Option<Target> {
    use crate::catalog::{core_plans, payments};
    slots.zone_plan().and_then(|plan| plan.target())
        .or_else(|| slots.targeted().map(|v| v.0))
        .or_else(|| slots.magic().and_then(|v| v.0.map(|selection| selection.subject())))
        .or_else(|| payments::target(c))
        .or_else(|| core_plans::ally_travel(c).then_some(Target::AllyUnit))
        .or_else(|| core_plans::relocation_target(c, true))
        .or_else(|| core_plans::fight_target(c))
        .or_else(|| core_plans::site_blast(c).then_some(Target::AnySite))
        .or_else(|| route.map(crate::routes::CastRoute::target))
        .or_else(|| slots.chooses_on_resolution().then_some(Target::None))
}

fn target(c: &Card) -> Target {
    let slots = crate::catalog::instructions(c);
    let route = crate::routes::cast_route(c, slots.immediate());
    target_for(c, &slots, declared_target(c, &slots, route))
}

fn target_for(c: &Card, slots: &crate::catalog::Slots, declared: Option<Target>) -> Target {
    if let Some(target)=super::catalog::core_plans::relocation_target(c,false) {return target;}
    if let Some(rule) = slots.printed.depth_cast { return rule.op.0; }
    if let Some(plan) = slots.allocation { return plan.target(); }
    if slots.shot_rule().is_some() { return Target::None; }
    if let Some(target)=super::catalog::core_plans::group_target(c){return target;}
    match spell(c){Some(Spell::StrikeAdjacentEnemy{..})=>return Target::Smite,Some(Spell::AllyPowerThisTurn{..})=>return Target::None,_=>{}}
    if crate::catalog::core_plans::random_damage(c){return Target::RandomUnitAtLocation;}
    match exact(c, CASTS) {
        Some(Cast::Dispel) => return Target::LocationWithinTwoSteps,
        Some(Cast::Shrink) => return Target::NearbyUnit,
        Some(Cast::Control | Cast::Transform(_)) => return Target::NearbyMinion,
        _ => {}
    }
    exact(c, TARGET_OVERRIDES).unwrap_or_else(|| {
        if let Some(domain) = crate::compact::target(c, slots, declared) { return domain; }
        match c.script["targets"][0]["what"].as_str() {
            Some("unit") => Target::Unit,
            Some("enemyUnit") => Target::EnemyUnit,
            Some("allyUnit") => Target::AllyUnit,
            Some("site") => Target::Site,
            Some("square") => Target::Square,
            Some("artifact") => Target::Artifact,
            _ => Target::None,
        }
    })
}
pub fn reviewed_cast(c: &Card) -> Option<Cast> {
    let text = c.text.trim();
    if let Some(Spell::DamageNearbyMinion{damage,any_ally})=spell(c){return Some(Cast::Damage(damage,Target::NearbyMinion,any_ally));}
    exact(c, CASTS).or_else(|| {
        if c.kind == "Magic" {
            positive(text, "Deal ", " damage to each aboveground minion.").map(Cast::Aboveground)
        } else {
            None
        }
    })
}
impl Cast {
    fn window(self) -> &'static str {
        if matches!(self, Self::Aboveground(_) | Self::Dispel) {
            "AfterGroup"
        } else {
            "AfterInstruction"
        }
    }
    // A direct program summary. It does not certify eligibility or downstream events.
    pub fn summary(self, card: &Card) -> String {
        use Cast::*;
        let (operation, amount, selector) = match self {
            Damage(n, t, _) => ("DamageChosen", Some(n), t),
            Aboveground(n) => ("DamageGroup", Some(n), Target::None),
            Heal(n) => ("HealController", Some(n), target(card)),
            Dispel => ("DispelAtChosenLocation", None, target(card)),
            Search => ("FinishOrdinarySearch", None, target(card)),
            Shrink => ("ShrinkChosen", None, target(card)),
            Control => ("ControlChosen", None, target(card)),
            Transform(_) => ("TransformChosen", None, target(card)),
        };
        let window = self.window();
        format!(
            "Some(Program {{operation:{operation:?}, amount:{amount:?}, selector:\"{selector:?}\", window:{window:?}}})"
        )
    }

    fn validate(self, text: &str, domain: Target, hook: &mut Hook, imported: bool) -> Target {
        use Cast::*;
        let (required, expected) = match self {
            Damage(amount, selector, ally) => {
                let label = match selector {
                    Target::NearbyUnit => "nearby unit",
                    Target::UnitInRegion => "unit",
                    Target::NearbyMinion => "minion nearby",
                    _ => panic!("unsupported damage selector"),
                };
                let prefix = if ally { "May be cast by any ally.\n\n" } else { "" };
                assert!(amount > 0 && !hook.incomplete);
                if imported || !hook.ops.is_empty() {
                    assert_eq!(hook.ops, [Operand::Damage(amount)]);
                }
                assert_eq!(text, format!("{prefix}Deal {amount} damage to target {label}."));
                // The vendor extraction is evidence only. Both outputs use the declaration.
                hook.ops = vec![Operand::Damage(amount)];
                return selector;
            }
            Aboveground(amount) => {
                assert!(amount > 0);
                assert_eq!(text, format!("Deal {amount} damage to each aboveground minion."));
                *hook=Hook::fixed(&[Operand::Area(amount,Subject::AbovegroundMinions)]);
                return Target::None;
            }
            Heal(n) => {
                assert!(n > 0 && !hook.incomplete);
                if imported || !hook.ops.is_empty() {
                    assert_eq!(hook.ops, [Operand::GainLife(n, Recipient::Controller)]);
                }
                hook.ops = vec![Operand::GainLife(n, Recipient::Controller)];
                (Target::None, format!("You gain {n} life."))
            }
            Dispel => {
                *hook = Hook::fixed(&[Operand::Dispel]);
                (Target::LocationWithinTwoSteps,
                 "Destroy all auras and artifacts at target location up to two steps away.".into())
            }
            Search => (Target::None,
                "Search your spellbook for an Ordinary card, reveal it, and put it into your hand. Shuffle your spellbook.".into()),
            Shrink => (Target::NearbyUnit,
                "Set the base power of target nearby unit to 0 until your next turn.".into()),
            Control => (Target::NearbyMinion, "Gain control of target nearby minion.".into()),
            Transform(_) => (Target::NearbyMinion, "Transform target nearby minion into a Frog token.".into()),
        };
        assert_eq!(domain, required);
        assert_eq!(text, expected);
        domain
    }
    fn emit(self, out: &mut String, ids: &Ids, id: usize, name: &str) {
        use Cast::*;
        let operation = match self {
            Damage(n, ..) => format!("DamageChosen({n})"),
            Aboveground(n) => {
                format!("DamageGroup {{ amount: {n}, target: OpTarget::AbovegroundMinions }}")
            }
            Heal(n) => format!("HealController({n})"),
            Dispel => "DispelAtChosenLocation".into(),
            Search => "FinishOrdinarySearch".into(),
            Shrink => "ShrinkChosen".into(),
            Control => "ControlChosen".into(),
            Transform(form) => format!("TransformChosen(const {{ CardId({}) }})", ids[form]),
        };
        let window = self.window();
        writeln!(out, "        {id} => const {{ CastProgram::new({id}, &[").unwrap();
        if self == Search {
            out.push_str("            Instruction::DecideOrdinarySearch,\n")
        }
        writeln!(out,"            Instruction::Apply {{ op: Operation::{operation}, window: Window::{window} }},\n            Instruction::Return,\n        ]) }}, // {name}").unwrap();
    }
}
fn validate<'a>(
    names: impl IntoIterator<Item = &'a str>,
    kind: Option<&str>,
    ids: &Ids,
    cards: &[Card],
) {
    let mut seen = HashSet::new();
    for name in names {
        assert!(seen.insert(name), "duplicate declaration for {name}");
        let id = ids
            .get(name)
            .unwrap_or_else(|| panic!("missing declaration key {name}"));
        if let Some(kind) = kind {
            assert_eq!(cards[*id].kind, kind, "wrong type for {name}")
        }
    }
}
fn number(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}
#[cfg(test)]
pub fn generate(cards: &[Card], ids: &Ids) -> (String, Vec<crate::review::Owner>) {
    let (out, owners, _) = emit_with_evidence(cards, ids, &super::catalog::bind_cards(cards));
    (out, owners)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgramEvidence {
    pub cast: Option<Cast>,
    pub operations: [Vec<Operand>; 5],
    pub incomplete: [bool;5],
    pub cast_program: Option<String>,
    pub domain: String,
    pub hooks: [Vec<String>; 5],
    pub static_extra_mana: i64,
    pub aura_extra_mana: i64,
    pub static_power: i64,
}

pub fn emit_with_evidence(
    cards: &[Card],
    ids: &Ids,
    bindings: &[super::catalog::Slots],
) -> (String, Vec<crate::review::Owner>, Vec<ProgramEvidence>) {
    let mut owners = Vec::new();
    let mut evidence = Vec::with_capacity(cards.len());
    fn check_sources<T>(cards: &[Card], rules: &[(&str, &str, T)]) {
        for (kind, text, _) in rules {
            assert!(cards.iter().any(|c| c.kind == *kind && c.text == *text),
                "review missing {kind} rule: {text}");
        }
    }
    check_sources(cards, CASTS);
    check_sources(cards, TARGET_OVERRIDES);
    check_sources(cards, SPECIAL_CASTS);
    check_sources(cards, GENESIS_RULES);
    check_sources(cards, SITE_DRAIN);
    validate(MILL.iter().map(|r| r.card), Some("Site"), ids, cards);
    validate(
        DAMAGE_SITE.iter().map(|r| r.card),
        Some("Minion"),
        ids,
        cards,
    );
    validate(
        END_TURN_AREA.iter().map(|r| r.card),
        Some("Minion"),
        ids,
        cards,
    );
    for rule in GENESIS_COUNTED_DRAW {
        assert_eq!(cards.iter().filter(|c| c.kind==rule.kind && c.text==rule.instruction).count(),1,"review {}",rule.instruction);
    }
    validate(REVIEWED_DRAWS.iter().map(|r| r.0), None, ids, cards);
    let mut out = String::from(
        "// @generated by sorcery-codegen — do not edit manually.\nuse crate::cards::{CardId, Keywords, Thresholds};\nuse crate::ecs::program::{CastProgram, Instruction, Operation, Window};\nuse crate::effects::{CardIr, CountedDraw, Duration, EffectOp, OpLoc, OpTarget, TargetSpec, Who};\nuse crate::grid::Region;\n\npub static CARD_IR: &[CardIr] = &[\n",
    );
    let mut programs = String::new();
    let mut ally = vec![];
    let mut life_difference = Vec::new();
    let routes: Vec<_> = cards.iter().zip(bindings).map(|(card, slots)| crate::routes::cast_route(card, slots.immediate())).collect();
    let declared: Vec<_> = cards.iter().zip(bindings).zip(&routes)
        .map(|((card, slots), route)| declared_target(card, slots, *route))
        .collect();
    for (id, c) in cards.iter().enumerate() {
        let name = c.name.as_str();
        let script = &c.script;
        let text = c.text.trim();
        let mut cast = declared_hook(c, Phase::Cast).or_else(|| c.compact.hook(HookTime::Cast)).unwrap_or_else(|| catalogue_hook(&script["onCast"]));
        let mut domain = target_for(c, &bindings[id], declared[id]);
        let program = reviewed_cast(c);
        if let Some(rule) = program {
            assert_eq!(c.kind, "Magic");
            domain = rule.validate(text, domain, &mut cast, !script.is_null());
            if matches!(rule, Cast::Damage(_, _, true)) {
                ally.push(name)
            }
            rule.emit(&mut programs, ids, id, name)
        } else if crate::catalog::core_plans::replaces_cast(c) || crate::catalog::core_plans::random_damage(c) || matches!(spell(c),Some(Spell::EnemySurfaceMinions{..})) {
            cast = Hook {
                incomplete: true,
                ..Hook::default()
            }
        } else if let Some(Spell::StrikeAdjacentEnemy{any_ally,..})=spell(c) {
            if any_ally {ally.push(name)}
            cast = Hook::default()
        } else if let Some(rule) = bindings[id].printed.depth_cast.map(|r| r.op.1)
            .or_else(|| crate::catalog::core_plans::flood_operand(c))
            .or_else(|| exact(c, SPECIAL_CASTS)) {
            cast = Hook::fixed(std::slice::from_ref(rule))
        } else if let Some(Spell::StealthAlliedMinions{draw})=spell(c) {
            cast = Hook::fixed(&[grant(Subject::AllAllyMinions), Operand::DrawSpellbook(draw)])
        }
        let hooks = [
            cast,
            genesis(c),
            hook_or_extract(c, DrawHook::Deathrite),
            declared_hook(c, Phase::Start).or_else(|| c.compact.hook(HookTime::Start)).unwrap_or_else(|| catalogue_hook(&script["startOfTurn"])),
            end_turn(c),
        ];
        if matches!(routes[id], Some(crate::routes::CastRoute::Immediate(_, ImmediateMagicRuleSpec::ExchangeLifeTotals))) {
            life_difference.push(name);
            assert_eq!(domain, Target::None, "life difference has no target");
            assert!(
                !bindings[id].shot_rule().is_some_and(|rule| rule.declares_x()),
                "life difference is determined by state"
            );
        }
        if bindings[id].printed.end_turn.is_some_and(|rule| matches!(rule.op, EndTurnPolicySpec::ClaimUnoccupiedSite | EndTurnPolicySpec::MayBurrow)) {
            assert!(
                hooks[4].ops.is_empty(),
                "duplicate end-turn program for {name}"
            );
        }
        if let Some(owner) = crate::review::bound_owner(id, c, &bindings[id], domain, &hooks) {
            owners.push(owner);
        }
        let (static_extra_mana, aura_extra_mana) = income(c);
        let static_power = number(&script["selfPower"]);
        evidence.push(ProgramEvidence {
            cast: program,
            operations: hooks.each_ref().map(|h| h.ops.to_vec()),
            incomplete: hooks.each_ref().map(|h|h.incomplete),
            cast_program: program.map(|rule| format!("{rule:?}")),
            domain: format!("{domain:?}"),
            hooks: hooks.each_ref().map(|h| h.ops.iter().map(|op| format!("{op:?}")).collect()),
            static_extra_mana: static_extra_mana.into(),
            aura_extra_mana: aura_extra_mana.into(),
            static_power: static_power.into(),
        });
        if matches!(c.compact, crate::compact::Legacy::None) && c.properties.is_empty() && script.as_object().is_none_or(|v|v.is_empty())
            && program.is_none()
            && (static_extra_mana, aura_extra_mana) == (0, 0)
            && hooks.iter().all(|h| h.ops.is_empty())
        {
            writeln!(out, "    CardIr::EMPTY, // {name}").unwrap();
            continue;
        }
        let complex = c.compact.classified()
            || hooks.iter().any(|h| h.incomplete)
            || crate::compact::imported_tier2(script);
        let [cast, genesis, death, start, end] = hooks.map(|h| h.render());
        writeln!(out,"    CardIr {{ target: TargetSpec::{domain:?}, on_cast: {cast}, genesis: {genesis}, deathrite: {death}, start_of_turn: {start}, end_of_turn: {end}, static_extra_mana: {}, aura_extra_mana: {}, static_power: {}, is_tier2: {complex} }}, // {name}",static_extra_mana,aura_extra_mana,static_power).unwrap();
    }
    out.push_str("];\n");
    out.push_str("pub(crate) fn is_combat_spell(card: CardId) -> bool { crate::combat::magic::window(card).is_some() }\n");
    let mut cemetery:Vec<_>=cards.iter().filter(|c| matches!(spell(c),Some(
        Spell::StepAlliedMinion{cemetery_then_banish:true} | Spell::EnemySurfaceMinions{cemetery_then_banish:true,..}
    ))).map(|c|c.name.as_str()).collect();
    let mut variable = vec![];
    for (card, slot) in cards.iter().zip(bindings) {
        if let Some(rule) = slot.shot_rule() {
            if rule.cemetery() { cemetery.push(card.name.as_str()); }
            if rule.declares_x() { variable.push(card.name.as_str()); }
        }
    }
    variable.extend(cards.iter().zip(bindings).filter_map(|(card, slot)|
        matches!(slot.printed.search?.op, SearchRuleSpec::DistinctBeastsUpToCostX).then_some(card.name.as_str())));
    for (name, keys) in [
        ("any_ally_can_cast", ally.as_slice()),
        ("life_difference_cost", life_difference.as_slice()),
        ("declares_x", variable.as_slice()),
        ("casts_from_cemetery", cemetery.as_slice()),
    ] {
        validate(keys.iter().copied(), Some("Magic"), ids, cards);
        assert!(!keys.is_empty());
        let numbers = keys
            .iter()
            .map(|k| ids[k].to_string())
            .collect::<Vec<_>>()
            .join(" | ");
        writeln!(
            out,
            "\npub(crate) fn {name}(card: CardId) -> bool {{\n    matches!(card.0, {numbers})\n}}"
        )
        .unwrap();
    }
    let end = "        _ => return None,\n    })\n}\n";
    resolution::emit(cards, &mut out);
    out.push_str("\n#[derive(Clone, Copy)]\npub(crate) enum CastRule {\n    Pact,\n    LightningBolt,\n    Vanishment,\n");
    out.push_str("    CallToWar,\n");
    out.push_str("}\n\npub(crate) fn cast_rule(card: CardId) -> Option<CastRule> {\n    Some(match card.0 {\n");
    for (id,c) in cards.iter().enumerate(){
        if matches!(sequence(c),Some(Sequence::SacrificeCasterOrLoseHalf{..})){
            writeln!(out,"        {id} => CastRule::Pact, // {}",c.name).unwrap();
        }
        if crate::catalog::core_plans::random_damage(c){
            writeln!(out,"        {id} => CastRule::LightningBolt, // {}",c.name).unwrap();
        }
        if matches!(spell(c),Some(Spell::StealthAlliedMinions{..})){
            writeln!(out,"        {id} => CastRule::Vanishment, // {}",c.name).unwrap();
        }
    }
    let mut matched_search = false;
    for (id, c) in cards.iter().enumerate() {
        if bindings[id].printed.search.is_some_and(|r| r.text == c.text && matches!(r.op, SearchRuleSpec::ExceptionalMortal)) {
            matched_search = true;
            writeln!(out, "        {id} => CastRule::CallToWar, // {}", c.name).unwrap();
        }
    }
    assert!(matched_search, "review cast rule for Call to War");
    out.push_str(end);
    out.push_str("\npub fn native_group_cast(card: CardId) -> Option<crate::effects::NativeCast> {\n    card.area_damage().map(|_| crate::effects::NativeCast::AreaDamage)\n}\n");
    out.push_str("\npub(crate) fn declared_target(card: CardId) -> Option<TargetSpec> {\n    Some(match card.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some(rule) = declared[id] {
            let selector = if rule == Target::OtherMinion {
                super::catalog::targeted::other_minion(bindings[id].targeted())
            } else {
                format!("{rule:?}")
            };
            writeln!(out, "        {id} => TargetSpec::{selector}, // {}", c.name).unwrap()
        }
    }
    out.push_str(end);
    for (name, kind, params, zones) in [
        (
            "spell_handler",
            "SpellHandler",
            "crate::effects::EffectCtx, crate::state::PlayerId, bool",
            Some(bindings),
        ),
        (
            "genesis_handler",
            "GenesisHandler",
            "&crate::effects::EffectCtx",
            None,
        ),
    ] {
        writeln!(out,"\npub(crate) type {kind}<const TRACE: bool, R> = fn(&mut crate::state::GameState, {params}, &R, &mut Vec<crate::effects::TraceHit>) -> bool;\n\npub(crate) fn {name}<const TRACE: bool, R: crate::effects::ScriptRegistry>(card: CardId) -> Option<{kind}<TRACE, R>> {{\n    let handler: {kind}<TRACE, R> = match card.0 {{").unwrap();
        for (id, c) in cards.iter().enumerate() {
            let declared = if zones.is_some() {
                routes[id].map(crate::routes::CastRoute::handler)
            } else {
                crate::routes::genesis_route(c, &bindings[id])
            };
            if zones.is_none() && let Some(path) = prompted_genesis_route(c, &bindings[id]) {
                assert!(declared.is_none() && bindings[id].genesis_resolution().is_none(), "duplicate Genesis on {}", c.name);
                writeln!(out,"        {id} => crate::{path}::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_none() && super::catalog::core_plans::control_genesis(c) {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::identity_control::genesis::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_none() && super::catalog::core_plans::encounter_genesis(c) {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::minion_flights::encounter_genesis::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_none() && super::catalog::encounter_rule::on_entry(&bindings[id]) {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::minion_drags::genesis::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_none() && super::catalog::permanent_rule::on_entry(&bindings[id]) {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::permanent_actions::genesis::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_some() && super::catalog::core_plans::fight_target(c).is_some() {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::special_actions::start_fights::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_some() && super::catalog::core_plans::site_blast(c) {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::area_effects::craterize::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_some() && super::catalog::core_plans::ally_travel(c) {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::forced_travel::cast::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_some() && super::catalog::payments::spell(c) {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::cast_costs::resolve::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_some() && bindings[id].zone_plan().and_then(|plan| plan.target()).is_some() {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::zone_choices::resolve::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_none() && c.kind=="Minion" && bindings[id].zone_plan().is_some() {
                assert!(declared.is_none());
                writeln!(out,"        {id} => crate::catalog::minion_drags::bind_on_entry::<TRACE, R>, // {}",c.name).unwrap();
            } else if zones.is_some() && bindings[id].targeted().is_some() {
                assert!(declared.is_none());
                writeln!(out, "        {id} => crate::catalog::targeted_magic::resolve::<TRACE, R>, // {}", c.name).unwrap();
            } else if zones.is_some() && bindings[id].magic().is_some() {
                assert!(declared.is_none());
                writeln!(out, "        {id} => crate::catalog::magic::run::<TRACE, R>, // {}", c.name).unwrap();
            } else if zones.is_some() && bindings[id].allocation.is_some() {
                assert!(declared.is_none(), "duplicate allocation on {}", c.name);
                writeln!(out, "        {id} => crate::catalog::damage_allocation::resolve::<TRACE, R>, // {}", c.name).unwrap();
            } else if let Some(handler) = zones.and_then(|slots| slots[id].zone_handler()) {
                assert!(declared.is_none(), "duplicate spell handler on {}", c.name);
                writeln!(out, "        {id} => crate::catalog::zone_choices::{handler}, // {}", c.name).unwrap();
            } else if zones.is_none() && let Some(path) = bindings[id].genesis_resolution() {
                assert!(declared.is_none(), "duplicate Genesis on {}", c.name);
                writeln!(out, "        {id} => crate::{path}::<TRACE, R>, // {}", c.name).unwrap();
            } else if let Some(path) = declared {
                assert!(has!(path, r"^[a-z_][a-z_0-9]*(?:::[a-z_][a-z_0-9]*)+$"));
                writeln!(
                    out,
                    "        {id} => crate::{path}::<TRACE, R>, // {}",
                    c.name
                )
                .unwrap()
            }
        }
        out.push_str("        _ => return None,\n    };\n    Some(handler)\n}\n")
    }
    out.push_str("\npub(crate) fn cast_program(card: CardId) -> Option<CastProgram> {\n    Some(match card.0 {\n");
    out.push_str(&programs);
    out.push_str(end);
    out.push_str("\npub(crate) fn affinity_bonus(card: CardId) -> Option<Thresholds> {\n    Some(match card.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some(v) = c.affinity() {
            writeln!(out, "        {id} => {}, // {}", format_affinity(v), c.name).unwrap()
        }
    }
    out.push_str(end);
    (out, owners, evidence)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reject(f: impl FnOnce() + std::panic::UnwindSafe) {
        assert!(std::panic::catch_unwind(f).is_err())
    }
    #[test]
    fn reviewed_triggers_bind_by_instruction_and_kind() {
        use crate::dsl::book::*;
        let fixture = |kind: &str, text: &str| -> Card {
            serde_json::from_value(serde_json::json!({
                "name":"Renamed", "type":kind, "text":text, "keywords":[]
            }))
            .unwrap()
        };
        let mill = ShallowGrave::TEXT;
        assert_eq!(
            genesis(&fixture("Site", mill)).ops,
            [Operand::MillSpellbook(2)]
        );
        assert_eq!(
            printed_trigger(&fixture("Minion", CemeteryRats::TEXT)),
            None
        );
        let hit = DesecratorKite::LINE_2;
        for text in [
            DesecratorKite::TEXT,
            GriefLarvae::TEXT,
            hit,
            &format!("Ward\n\n{hit}"),
        ] {
            assert_eq!(
                end_turn(&fixture("Minion", text)).ops,
                [Operand::DamageSite(1)]
            );
        }
        assert_eq!(
            end_turn(&fixture("Minion", CorruptorFreak::TEXT)).ops,
            [Operand::DamageSite(2)]
        );
        assert_eq!(
            end_turn(&fixture("Minion", InfernalLegion::TEXT)).ops,
            [Operand::Area(3, Subject::OtherAdjacentUnits)]
        );
        assert_eq!(
            end_turn(&fixture("Minion", RedbreastRobin::TEXT)).ops,
            [Operand::Area(1, Subject::OtherUnitsHere)]
        );
        assert_eq!(printed_trigger(&fixture("Site", hit)), None);
        assert_eq!(
            printed_trigger(&fixture("Minion", &hit.to_lowercase())),
            None
        );
        for other in [
            hit,
            InfernalLegion::TEXT,
            "At the end of your turn, untap this.",
        ] {
            reject(|| {
                end_turn(&fixture("Minion", &format!("{hit}\n\n{other}")));
            });
        }
        reject(|| {
            genesis(&fixture(
                "Site",
                &format!("{mill}\n\nGenesis → Draw a spell."),
            ));
        });
    }

    #[test]
    fn mill_validates_printed_count_and_evidence() {
        for (word, n) in [("two", 2), ("three", 3)] {
            assert_eq!(
                Hook::fixed(&[mill(
                    &format!("Genesis → Discard your top {word} spells."),
                    n,
                    "fixture"
                )])
                .render(),
                format!("&[EffectOp::MillSpellbook {{ count: {n} }}]")
            );
        }
        for (text, n, source) in [
            ("Genesis → Discard your top two spells.", 0, "fixture"),
            ("Genesis → Discard your top two spells.", 2, ""),
            ("Genesis → Discard your top two spells.", 3, "fixture"),
            ("Genesis → Discard two cards.", 2, "fixture"),
            (
                "Genesis → Discard your top two spells. Draw a spell.",
                2,
                "fixture",
            ),
        ] {
            reject(|| {
                mill(text, n, source);
            })
        }
    }
    #[test]
    fn site_damage_rejects_different_timing_and_subject() {
        for n in [1, 2] {
            assert!(
                Hook::fixed(&[site_damage(
                    &format!("At the end of your turn, deal {n} damage to this site."),
                    n
                )])
                .render()
                .contains("OpLoc::SourceSq")
            );
        }
        for text in [
            "Genesis → Deal 2 damage to this site.",
            "At the end of your turn, deal 2 damage to that site.",
            "At the end of your turn, deal 1 damage to this site.",
        ] {
            reject(|| {
                site_damage(text, 2);
            })
        }
        reject(|| {
            site_damage("", 0);
        })
    }
    #[test]
    fn canonical_cast_uses_one_declaration_for_both_outputs() {
        let mut hook = Hook::default();
        let rule = Cast::Damage(4, Target::NearbyUnit, false);
        let domain = rule.validate("Deal 4 damage to target nearby unit.", Target::None, &mut hook, false);
        assert_eq!(domain, Target::NearbyUnit);
        assert_eq!(hook.ops, [Operand::Damage(4)]);
        let mut out = String::new();
        rule.emit(&mut out, &HashMap::new(), 1, "example");
        assert!(out.contains("DamageChosen(4)"));
        let mut hook = Hook::default();
        Cast::Heal(7).validate("You gain 7 life.", Target::None, &mut hook, false);
        assert_eq!(hook.ops, [Operand::GainLife(7, Recipient::Controller)]);
    }
    #[test]
    fn chosen_damage_requires_a_single_complete_matching_vendor_call() {
        let cast = Cast::Damage(4, Target::NearbyUnit, false);
        let text = "Deal 4 damage to target nearby unit.";
        for src in [
            "ctx.dealDamage(x,3)",
            "ctx.dealDamage(x,4);ctx.kill(x)",
            "while(x){ctx.dealDamage(x,4)}",
            "",
        ] {
            reject(|| {
                cast.validate(text, Target::Unit, &mut extract(Some(src)), true);
            })
        }
        let mut hook = extract(Some("ctx.dealDamage(x,4)"));
        assert_eq!(
            cast.validate(text, Target::Unit, &mut hook, true),
            Target::NearbyUnit
        );
        let mut out = String::new();
        cast.emit(&mut out, &HashMap::new(), 1, "example");
        assert!(hook.render().contains("amount: 4") && out.contains("DamageChosen(4)"));
    }
    #[test]
    fn healing_requires_controller() {
        for src in [
            "ctx.gainLife(1 - ctx.player, 7)",
            "ctx.gainLife(u.controller,7)",
            "ctx.gainLife(ctx.player,6)",
        ] {
            reject(|| {
                Cast::Heal(7).validate("You gain 7 life.", Target::None, &mut extract(Some(src)), true);
            })
        }
    }
    #[test]
    fn reviewed_programs_require_matching_domain_and_order() {
        for (cast, text, domain) in [
            (
                Cast::Dispel,
                "Destroy all auras and artifacts at target location up to two steps away.",
                Target::LocationWithinTwoSteps,
            ),
            (
                Cast::Search,
                "Search your spellbook for an Ordinary card, reveal it, and put it into your hand. Shuffle your spellbook.",
                Target::None,
            ),
        ] {
            reject(|| {
                cast.validate(text, Target::Unit, &mut Hook::default(), false);
            });
            reject(|| {
                cast.validate("wrong", domain, &mut Hook::default(), false);
            });
            cast.validate(text, domain, &mut Hook::default(), false);
            let mut out = String::new();
            cast.emit(&mut out, &HashMap::new(), 0, "example");
            if cast == Cast::Search {
                assert!(
                    out.find("DecideOrdinarySearch").unwrap()
                        < out.find("FinishOrdinarySearch").unwrap()
                )
            } else {
                assert!(out.contains("Window::AfterGroup"))
            }
        }
    }
    #[test]
    fn missing_mistyped_and_duplicate_bindings_fail() {
        let c: Card = serde_json::from_value(
            serde_json::json!({"type":"Magic","name":"test","keywords":{},"script":{}}),
        )
        .unwrap();
        let cards = [c];
        let ids = HashMap::from([("test", 0)]);
        reject(|| validate(["test", "test"], None, &ids, &cards));
        reject(|| validate(["missing"], None, &ids, &cards));
        reject(|| validate(["test"], Some("Site"), &ids, &cards));
    }
    #[test]
    fn end_turn_area_validates_amount_subject_and_wording() {
        let legion = end_turn_area(
            "At the end of your turn, deal 3 damage to each other adjacent unit.",
            3,
            Subject::OtherAdjacentUnits,
        );
        assert_eq!(
            Hook::fixed(&[legion]).render(),
            "&[EffectOp::DealDamage { amount: 3, target: OpTarget::OtherAdjacentUnits }]"
        );
        let robin = end_turn_area(
            "At the end of your turn, each other unit here takes 1 damage.",
            1,
            Subject::OtherUnitsHere,
        );
        assert_eq!(
            Hook::fixed(&[robin]).render(),
            "&[EffectOp::DealDamage { amount: 1, target: OpTarget::OtherUnitsHere }]"
        );
        reject(|| {
            end_turn_area(
                "At the end of your turn, deal 0 damage to each other adjacent unit.",
                0,
                Subject::OtherAdjacentUnits,
            );
        });
        reject(|| {
            end_turn_area(
                "At the end of your turn, deal 3 damage to each other adjacent unit.",
                3,
                Subject::OtherUnitsHere,
            );
        });
        reject(|| {
            end_turn_area(
                "At the end of your turn, deal 3 damage to each other adjacent unit.",
                3,
                Subject::ChosenUnit,
            );
        });
    }
    #[test]
    fn end_step_sequences_preserve_order_scope_and_conditions() {
        use Subject::*;
        let compile = |body: &str| end_step_program("Minion", "Fixture", &format!("At the end of your turn, {body}."));
        let a = Operand::UntapUnit(NearbyAllies(false));
        let b = grant(SelfWithoutNearbyEnemies);
        assert_eq!(compile("untap all allies here, then if no enemies are nearby, this gains Stealth").unwrap().ops, [a.clone(), b.clone()]);
        assert_eq!(compile("if no enemies are nearby, this gains Stealth, then untap all allies here").unwrap().ops, [b, a]);
        assert_eq!(compile("untap Fixture").unwrap().ops, [Operand::UntapUnit(SelfUnit)]);
        assert!(compile("untap Other").is_none());
        assert!(compile("untap this, then unsupported").is_none());
        assert!(compile("if enemies are nearby, this gains Stealth").is_none());
        let nearby = "At the end of your turn, untap all nearby allies.";
        assert_eq!(end_step_program("Artifact", "Fixture", nearby).unwrap().ops, [Operand::UntapUnit(NearbyAllies(true))]);
        assert!(end_step_program("Site", "Fixture", nearby).is_none());
        assert!(end_step_program("Artifact", "Fixture", "At the end of your turn, untap all allies here, then untap all nearby allies.").is_none());
    }
    #[test]
    fn independent_end_triggers_cannot_shadow_each_other() {
        let known = "Untaps at the end of your turn.";
        let other = "At the end of your turn, draw a spell.";
        for lines in [[known, other], [other, known]] {
            let card: Card = serde_json::from_value(serde_json::json!({
                "name": "Fixture", "type": "Minion", "text": lines.join("\n"),
                "keywords": {}, "script": {}
            })).unwrap();
            reject(|| { end_turn(&card); });
        }
    }

    #[test]
    fn counted_draw_validates_rule_and_wording() {
        assert_eq!(
            counted_draw(
                "Genesis → Draw a spell for each minion in the void.",
                Draw::SpellPerVoidMinion,
            )
            .render(),
            "&[EffectOp::DrawCounted(CountedDraw::SpellPerVoidMinion)]"
        );
        assert_eq!(
            counted_draw(
                "Genesis → If you control fewer sites than any opponent, draw three sites.",
                Draw::SitesWhenBehind(3),
            )
            .render(),
            "&[EffectOp::DrawCounted(CountedDraw::SitesWhenBehind(3))]"
        );
        reject(|| {
            counted_draw(
                "Genesis → Draw a spell for each minion in the void.",
                Draw::SitesWhenBehind(0),
            );
        });
        reject(|| {
            counted_draw(
                "Deathrite → Draw a spell for each minion in the void.",
                Draw::SpellPerVoidMinion,
            );
        });
    }
    #[test]
    fn genesis_draw_requires_the_reviewed_companion_ability() {
        for (name, kind, text, changed) in [
            (
                "Apprentice Wizard",
                "Minion",
                "Spellcaster\nGenesis → Draw a spell.",
                "Stealth\nGenesis → Draw a spell.",
            ),
            (
                "Wizard's Den",
                "Site",
                "Genesis → Draw a spell. Discard a spell when this site is first attacked successfully.",
                "Genesis → Draw a spell. Discard a spell when this site is attacked successfully.",
            ),
        ] {
            let mut card: Card = serde_json::from_value(serde_json::json!({
                "type": kind, "name": name, "text": text, "keywords": {}, "script": {}
            }))
            .unwrap();
            assert_eq!(
                genesis(&card).render(),
                "&[EffectOp::DrawSpellbook { count: 1, who: Who::Controller }]"
            );
            card.text = changed.into();
            reject(|| {
                genesis(&card);
            });
        }
    }
    #[test]
    #[should_panic(expected = "review multiple Genesis → abilities on Test minion")]
    fn a_draw_cannot_hide_another_trigger_in_the_same_phase() {
        let card: Card = serde_json::from_value(serde_json::json!({
            "name": "Test minion", "type": "Minion", "keywords": {}, "script": {},
            "text": "Genesis → Draw a site.\nGenesis → Draw a spell."
        })).unwrap();
        genesis(&card);
    }

    #[test]
    fn single_draw_validates_hook_deck_count_and_wording() {
        assert!(matches!(single_draw("Genesis → Draw a site."),
            Some((DrawHook::Genesis, Operand::DrawAtlas(1)))));
        assert!(matches!(single_draw("Deathrite → Draw a spell."),
            Some((DrawHook::Deathrite, Operand::DrawSpellbook(1)))));
        for line in ["Genesis → Draw two sites.", "Genesis → Draw a card.",
                     "Genesis → Draw a site. Discard a spell.", "Death → Draw a spell."] {
            assert!(single_draw(line).is_none());
        }
    }
}

use crate::catalog::core_plans::{spell,Spell,sequence,Sequence};
