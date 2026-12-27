//! One optional operand per printing and family. The table order controls
//! emitted rows. The selected text controls which occurrence owns the operand.
use super::{Card, Slots};
use crate::{declarations as d, dsl::printed as p};
use std::fmt::Write;

// A binding retains declaration order for emission and the exact printed
// fragment for review. Type T is the shared runtime and analysis operand.
#[derive(Debug, Copy, Clone)]
pub(crate) struct PrintedRule<T> {
    pub(super) index: usize,
    pub(crate) text: &'static str,
    pub(crate) op: T,
}

impl<T: Copy> PrintedRule<T> {
    fn bind(
        card: &Card,
        table: &[(&str, &'static str, T)],
        matches: impl Fn(&Card, &str) -> bool,
    ) -> Option<Self> {
        let mut hits = table
            .iter()
            .enumerate()
            .filter_map(|(index, &(kind, text, op))| {
                (kind == card.kind && matches(card, text)).then_some(Self { index, text, op })
            });
        let rule = hits.next()?;
        if let Some(other) = hits.next() {
            panic!(
                "conflicting rules on {} at rows {} and {}: {:?} and {:?}",
                card.name, rule.index, other.index, rule.text, other.text
            );
        }
        Some(rule)
    }

    fn avatar(card: &Card, table: &[(&str, &'static str, T)]) -> Option<Self> {
        if card.kind != "Avatar" {
            return None;
        }
        let mut hits = table.iter().enumerate().filter_map(|(index, &(name, text, op))| {
            (card.name == name && card.text == text).then_some(Self { index, text, op })
        });
        let rule = hits.next()?;
        assert!(hits.next().is_none(), "conflicting deck rules on {}", card.name);
        Some(rule)
    }

    fn named(card: &Card, table: &[(&str, &str, &'static str, T)]) -> Option<Self> {
        let mut hits = table.iter().enumerate().filter_map(|(index, &(kind, name, text, op))| {
            (card.kind == kind && card.name == name && card.text == text)
                .then_some(Self { index, text, op })
        });
        let rule = hits.next()?;
        assert!(hits.next().is_none(), "conflicting named permissions on {}", card.name);
        Some(rule)
    }

    pub(crate) fn exact(card: &Card, table: &[(&str, &'static str, T)]) -> Option<Self> {
        Self::bind(card, table, |card, text| card.text == text)
    }

    fn line(card: &Card, table: &[(&str, &'static str, T)]) -> Option<Self> {
        Self::bind(card, table, |card, text| {
            card.text.lines().any(|line| line == text)
        })
    }

    fn full_or_line(card: &Card, table: &[(&str, &'static str, T)]) -> Option<Self>
    where
        T: PartialEq,
    {
        // Saracen Raiders and Saracen Scout share a clause. A full printing
        // and its individual line can own the same operand only once.
        let line = Self::line(card, table);
        let Some(full) = Self::exact(card, table) else {
            return line;
        };
        if let Some(other) = line {
            assert!(
                full.op == other.op,
                "conflicting rules on {}: {:?} and {:?}",
                card.name,
                full.text,
                other.text
            );
        }
        Some(full)
    }

    pub(super) fn turn(
        card: &Card,
        table: &[(&str, crate::declarations::TurnText, T)],
    ) -> Option<Self> {
        let mut hits = table
            .iter()
            .enumerate()
            .filter_map(|(index, &(kind, text, op))| {
                (kind == card.kind && text.on(card)).then(|| Self {
                    index,
                    text: text.clause(kind),
                    op,
                })
            });
        let rule = hits.next()?;
        assert!(
            hits.next().is_none(),
            "conflicting turn policies on {}",
            card.name
        );
        Some(rule)
    }

    pub(super) fn covers(self, clause: &str) -> bool {
        self.text == clause || super::explicit_split_clause(self.text, clause)
    }
}

// Keep the selector beside the operand type. Each family exposes the same
// binding to runtime emission, route selection and semantic projection.
macro_rules! families {
    ($($field:ident: $ty:ty = $selector:ident($table:ident $(, $matches:expr)?);)+) => {
        #[derive(Default, Debug)]
        pub(crate) struct PrintedRules {
            $(pub(crate) $field: Option<PrintedRule<$ty>>,)+
        }

        impl PrintedRules {
            pub(super) fn bind(card: &Card) -> Self {
                Self {
                    $($field: PrintedRule::$selector(card, d::$table $(, $matches)?),)+
                }
            }
        }
    };
}

families! {
    deck: p::DeckRule = avatar(AVATAR_RULES);
    named_permission: p::NamedPermission = named(RULE_PERMISSIONS);
    permission: p::PrintedRule = line(PRINTED_RULES);

    // Sites and auras
    site_placement: p::SingleSitePlacement = exact(SINGLE_SITE_PLACEMENTS);
    placement: d::SitePlacementSpec = exact(SITE_PLACEMENTS);
    wall: d::WallRuleSpec = exact(WALL_RULES);
    depth_cast: (d::Target, &'static crate::operand::Operand) = exact(DEPTH_CASTS);
    start_destroy: p::StartDestroyAura = exact(START_DESTROY_AURAS);
    site_static: p::SiteStaticRule = exact(SITE_STATIC_RULES);
    site_genesis: p::SiteGenesisRule = exact(SITE_GENESIS_RULES);
    site_board: p::SiteBoardRule = exact(SITE_BOARD_RULES);
    water_aura: p::WaterAuraRule = exact(WATER_AURA_RULES);
    water_flood: d::WaterFloodRule = exact(WATER_FLOOD_RULES);
    surface_range: bool = exact(SURFACE_RANGE_SITES);
    aura_summon: p::AuraFieldRule = line(AURA_SUMMON_RULES);
    aura_field: p::AuraFieldRule = line(AURA_FIELD_RULES);
    aura: d::AuraBehaviorSpec = bind(AURA_BEHAVIORS, super::aura_matches);
    site_aura_static: d::SiteAuraStaticRuleSpec = line(SITE_AURA_STATIC_RULES);
    site_activation: d::SiteActivationSpec = exact(SITE_ACTIVATION_RULES);
    site_modifier: d::SiteModifierSpec = exact(SITE_MODIFIER_RULES);
    site_modifier_genesis: d::SiteModifierGenesisSpec = exact(SITE_MODIFIER_GENESIS_RULES);
    site_trigger: d::SiteTriggerSpec = exact(SITE_TRIGGER_RULES);
    site_trigger_genesis: d::SiteTriggerGenesisSpec = exact(SITE_TRIGGER_GENESIS_RULES);

    // Artifacts and ongoing effects
    equipment_range: u8 = exact(EQUIPMENT_RANGED_RANGE);
    egg: i16 = exact(EGG_RULES);
    omphalos: d::OmphalosElements = exact(OMPHALOS_ELEMENTS);
    artifact: d::ArtifactAbilitySpec = exact(ARTIFACT_RULES);
    permanent_static: d::PermanentStaticRuleSpec = bind(PERMANENT_STATIC_RULES, |c, text| c.text.lines().any(|l| l.trim() == text));
    cradle: bool = exact(CRADLE_ARTIFACTS);
    deathspeaker: bool = exact(DEATHSPEAKER_AVATARS);
    transport_ongoing: p::OngoingTransport = exact(UNIT_TRANSPORT_ONGOING);

    // Combat and minions
    combat: d::CombatRuleSpec = line(COMBAT_RULES);
    sentinel_trap: i16 = line(SENTINEL_TRAP_RULES);
    minion_passive: d::MinionPassiveSpec = full_or_line(MINION_PASSIVE_RULES);
    minion_condition: d::MinionConditionSpec = exact(MINION_CONDITION_RULES);
    unit_genesis: d::UnitGenesisSpec = full_or_line(UNIT_GENESIS_RULES);
    unit_rule_deathrite: d::UnitRuleDeathriteSpec = line(UNIT_RULE_DEATHRITES);
    hook_deathrite: d::DeathTrigger = line(HOOK_DEATHRITE_RULES);
    hook_end_of_turn: d::HookEndOfTurn = line(HOOK_END_OF_TURN_RULES);
    minion_entry: d::MinionEntryRuleSpec = line(MINION_ENTRY_RULES);
    minion_trigger: d::MinionTriggerRuleSpec = line(MINION_TRIGGER_RULES);
    unit_projectile: d::UnitProjectileRuleSpec = line(UNIT_PROJECTILE_RULES);
    kill_trigger_policy: d::KillTriggerPolicySpec = bind(KILL_TRIGGER_POLICY_RULES, |c, text| c.text.contains(text));
    death_life: d::DeathLifeSpec = exact(DEATH_LIFE_RULES);
    unit_transport: d::UnitTransportSpec = exact(UNIT_TRANSPORTS);

    // Deck and turn rules
    search: d::SearchRuleSpec = line(SEARCH_RULES);
    deck_look: d::DeckLookSpec = exact(DECK_LOOK_RULES);
    start_turn: d::StartTurnPolicySpec = turn(START_TURN_POLICY_RULES);
    end_turn: d::EndTurnPolicySpec = turn(END_TURN_POLICY_RULES);
    turn_choice: d::TurnChoiceRuleSpec = line(TURN_CHOICE_RULES);
    genesis_zone: d::GenesisZoneRuleSpec = line(GENESIS_ZONE_RULES);
}

pub(super) fn printed_rows<'a, T: Copy + std::fmt::Display>(
    cards: &'a [Card],
    slots: &[Slots],
    label: &str,
    table: &[(&str, &str, T)],
    get: impl Fn(&Slots) -> Option<PrintedRule<T>>,
) -> Vec<(usize, T, &'a str)> {
    let mut rows = vec![Vec::new(); table.len()];
    for (id, slot) in slots.iter().enumerate() {
        if let Some(rule) = get(slot) {
            rows[rule.index].push((id, rule.op, cards[id].name.as_str()));
        }
    }
    for ((_, _, rule), ids) in table.iter().zip(&rows) {
        assert!(!ids.is_empty(), "review {label} {rule}");
    }
    rows.into_iter().flatten().collect()
}

pub(super) fn emit_printed<K: std::fmt::Debug, T: Copy>(
    out: &mut String,
    cards: &[Card],
    slots: &[Slots],
    rules: &[(&str, K, T)],
    get: impl Fn(&Slots) -> Option<PrintedRule<T>>,
    emit: impl Fn(T) -> String,
) {
    emit_value(out, cards, slots, rules, get, |op| {
        format!("Some({})", emit(op))
    });
}

pub(super) fn emit_value<K: std::fmt::Debug, T: Copy>(
    out: &mut String,
    cards: &[Card],
    slots: &[Slots],
    rules: &[(&str, K, T)],
    get: impl Fn(&Slots) -> Option<PrintedRule<T>>,
    emit: impl Fn(T) -> String,
) {
    let bound = slots
        .iter()
        .enumerate()
        .filter_map(|(id, slot)| get(slot).map(|r| (id, r.index, r.op)));
    emit_rows(out, cards, rules, bound, emit);
}

pub(super) fn emit_rows<K: std::fmt::Debug, T: Copy>(
    out: &mut String,
    cards: &[Card],
    rules: &[(&str, K, T)],
    bound: impl Iterator<Item = (usize, usize, T)>,
    emit: impl Fn(T) -> String,
) {
    let mut by_rule = vec![Vec::new(); rules.len()];
    for (id, rule, op) in bound {
        by_rule[rule].push((id, op));
    }
    for ((kind, key, _), ids) in rules.iter().zip(by_rule) {
        assert!(!ids.is_empty(), "review unused rule {kind} {key:?}");
        for (id, op) in ids {
            writeln!(
                out,
                "            {id} => {}, // {}",
                emit(op),
                cards[id].name
            )
            .unwrap();
        }
    }
}

#[test]
fn full_printing_and_shared_line_must_agree() {
    let card = crate::catalogue()
        .into_iter()
        .find(|c| c.name == "Saracen Raiders")
        .unwrap();
    let full = "Charge\n\nMay be cast to any site without enemies.";
    let line = "May be cast to any site without enemies.";
    for rows in [
        [("Minion", line, 1), ("Minion", full, 1)],
        [("Minion", full, 1), ("Minion", line, 1)],
    ] {
        assert_eq!(PrintedRule::full_or_line(&card, &rows).unwrap().text, full);
    }
    let conflict = [("Minion", full, 1), ("Minion", line, 2)];
    assert!(std::panic::catch_unwind(|| PrintedRule::full_or_line(&card, &conflict)).is_err());
}

#[test]
fn permission_projection_requires_its_registered_printing_and_occurrence() {
    let mut cards = crate::catalogue();
    let project = |card: &Card, key: &str, text: &str| {
        let slots = Slots { printed: PrintedRules::bind(card), ..Slots::default() };
        super::declared_rule_projection(card, &slots, key, text).map(|(meaning, binding, ..)| (meaning, binding))
    };
    for (name, key, expected, named) in [
        ("Bedrock", "Static/0", "site_board_rule", true),
        ("Bluecap Knockers", "Static/1", "protects_own_site", true),
        ("De Vermis Mysteriis", "Static/0", "alternate_minion_cost", true),
        ("Defiler Spire", "EndOfTurn/0", "site_end_of_turn", false),
        ("Thin Ice", "EndOfTurn/0", "site_end_of_turn", false),
        ("Rite of Eruption", "StartOfTurn/0", "aura_behavior", false),
    ] {
        let card = cards.iter_mut().find(|c| c.name == name).unwrap();
        let text = p::fragment(&card.kind, &card.text, key).unwrap();
        let projected = project(card, key, text);
        assert_eq!(projected.as_ref().unwrap().1, expected, "{name}");
        assert_eq!(project(card, "Cast/0", text), None, "{name}");
        assert_eq!(project(card, key, "unrelated"), None, "{name}");
        card.name = "Renamed".into();
        assert_eq!(project(card, key, text), if named { None } else { projected }, "{name}");
        card.name = name.into();
        card.text.push('.');
        assert_eq!(project(card, key, text), None, "{name}");
        card.text.pop();
        card.kind = "Magic".into();
        assert_eq!(project(card, key, text), None, "{name}");
    }
}
