use crate::Card;
pub(super) mod ops {
    #[allow(dead_code)]
    mod arrival {
        include!("shot_arrival.rs");
    }
    pub use arrival::OnArrival;
    use crate::catalog::OutputCard;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Companion {
        Tawny,
        Bruin,
    }
    /// Printed rows are ordered from top to bottom. Offsets are positive
    /// toward the printed top, before rotation, clipping or placement.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Grid {
        pub rows: &'static [&'static [i16]],
        pub origin: (usize, usize),
    }
    impl Grid {
        pub fn centred(rows: &'static [&'static [i16]]) -> Self {
            assert!(rows.len() % 2 == 1 && rows.iter().all(|row| row.len() == rows.len()));
            Self { rows, origin: (rows.len() / 2, rows.len() / 2) }
        }
        pub fn cells(self) -> impl Iterator<Item = (i8, i8, i16)> {
            let (oy, ox) = self.origin;
            self.rows.iter().enumerate().flat_map(move |(y, row)| {
                row.iter().enumerate().filter_map(move |(x, &amount)| {
                    if amount == 0 { return None; }
                    assert!(amount > 0, "negative printed damage");
                    let lateral = i8::try_from(x as isize - ox as isize).expect("invalid grid column");
                    let forward = i8::try_from(oy as isize - y as isize).expect("invalid grid row");
                    Some((lateral, forward, amount))
                })
            })
        }
    }
    include!("core_ops.rs");
}
pub(crate) use ops::Grid;
use ops::*;

// Execution matches the entire printing. Only review resolves occurrence
// keys, either from a single complete instruction or an explicit list.
pub(super) type Definition<T> = (
    &'static str,
    &'static str,
    crate::dsl::printed::Evidence,
    T,
);
// Keep declaration order for generated tables. Each family indexes the same
// typed rows once for runtime, occurrence review and semantic projection.
pub(crate) struct Scoped<'a, T> {
    pub(super) rows: &'a [Definition<T>],
    method: &'static str,
    ty: &'static str,
    index: std::sync::OnceLock<std::collections::HashMap<(&'static str, &'static str), usize>>,
}

impl<'a, T> Scoped<'a, T> {
    pub(super) const fn new(rows: &'a [Definition<T>], method: &'static str, ty: &'static str) -> Self {
        Self { rows, method, ty, index: std::sync::OnceLock::new() }
    }

    #[cfg(test)]
    fn with_rows<'b>(&self, rows: &'b [Definition<T>]) -> Scoped<'b, T> {
        Scoped::new(rows, self.method, self.ty)
    }

    fn emit(&self, out: &mut String, cards: &[Card]) where T: std::fmt::Debug {
        super::emit_bound_policy(out, cards, self.method, self.ty,
            cards.iter().map(|card| bind(card, self).map(|(_, _, _, op)| op)));
        out.push('\n');
    }
}

pub(super) fn bind<'a, T>(c: &Card, defs: &Scoped<'a, T>) -> Option<&'a Definition<T>> {
    let index = defs.index.get_or_init(|| {
        let mut index = std::collections::HashMap::with_capacity(defs.rows.len());
        for (i, &(kind, text, ..)) in defs.rows.iter().enumerate() {
            if let Some(previous) = index.insert((kind, text), i) {
                panic!("conflicting rules for {kind} {text:?} on {:?} at rows {previous} and {i}",
                    crate::dsl::printed::owners(kind, text));
            }
        }
        index
    });
    index.get(&(c.kind.as_str(), c.text.as_str())).map(|&i| &defs.rows[i])
}

pub(super) fn rule<T: Copy>(c: &Card, key: &str, defs: &Scoped<'_, T>) -> Option<T> {
    let (_, _, keys, op) = bind(c, defs)?;
    keys.contains(key).then_some(*op)
}

pub(super) fn occurrence<'a, T>(
    c: &Card,
    key: &str,
    line: &str,
    defs: &Scoped<'a, T>,
) -> Option<&'a T> {
    let (_, _, keys, op) = bind(c, defs)?;
    crate::dsl::printed::matches_clause(c, keys, key, line).then_some(op)
}

pub(super) fn review<T: std::fmt::Debug>(
    c: &Card,
    key: &str,
    line: &str,
    defs: &Scoped<'_, T>,
) -> Option<String> {
    occurrence(c, key, line, defs).map(|op| format!("{op:?}"))
}

// Each registered table supplies both its native method and the operation
// used to review an occurrence. Index these once instead of probing every
// policy on every clause or duplicating the table names at both call sites.
struct Owner {
    method: &'static str,
    review: fn(&Card, &str, &str) -> Option<String>,
}
type Owners = std::collections::HashMap<(&'static str, &'static str, &'static str), Owner>;

macro_rules! scoped {
    ($($name:ident: $ty:ty => $tag:ident;)+) => {
        mod rows {
            use super::*;
            crate::dsl::cards::register! {
                @single;
                $(pub(super) $name: Definition<$ty> => $tag;)+
            }
        }
        $(pub(crate) const $name: &Scoped<'static, $ty> = {
            static RULES: Scoped<'static, $ty> = Scoped::new(rows::$name, stringify!($tag), stringify!($ty));
            &RULES
        };)+
        pub(super) fn index(owners: &mut Owners) {
            $(for &(kind, text, keys, _) in $name.rows {
                for key in keys.iter() {
                    let owner = Owner {
                        method: $name.method,
                        review: |card, key, line| review(card, key, line, $name),
                    };
                    if let Some(previous) = owners.insert((kind, text, key), owner) {
                        panic!("conflicting {} and {} owners of {:?}#{key}",
                            previous.method, $name.method, crate::dsl::printed::owners(kind, text));
                    }
                }
            })+
        }
    };
}
#[path = "dsl/families/policies.rs"]
mod policies;
pub(crate) use policies::*;

pub(crate) fn grid_literal(grid: Grid) -> String {
    format!("Grid(&{:?})", grid.cells().collect::<Vec<_>>())
}

pub(super) fn emit(out: &mut String, cards: &[Card]) {
    out.push_str("#[derive(Debug,Clone,Copy,PartialEq,Eq)]\npub struct Grid(pub &'static [(i8, i8, i16)]);\n");
    out.push_str(include_str!("core_ops.rs"));
    SPELL_SEQUENCE.emit(out, cards);
    CAST_RESPONSE.emit(out, cards);

    AVATAR_ACTION.emit(out, cards);
    TURN_EVENT.emit(out, cards);

    INTERACTION.emit(out, cards);
    ENTRY_CHOICE.emit(out, cards);

    // The collection trap names the printed rolling artifact. Reindex its
    // unique printed instruction even in fixtures with renamed definitions.
    let mut targets = cards.iter().enumerate().filter(|(_, c)| {
        matches!(
            bind(c, RELIC_EVENT),
            Some((_, _, _, RelicEvent::TapHereToRoll { .. }))
        )
    });
    let (target, _) = targets.next().expect("missing rolling artifact");
    assert!(targets.next().is_none(), "ambiguous rolling artifact");
    out.push_str(&format!("pub(crate) const COLLECTION_BOULDER: crate::cards::CardId = crate::cards::CardId({target});\n"));
    TRAP_RULE.emit(out, cards);
    RELIC_EVENT.emit(out, cards);

    SITE_EVENT.emit(out, cards);
    MOVEMENT_TRAP.emit(out, cards);

    RANDOM_EVENT.emit(out, cards);
    SPECIAL_ACTION.emit(out, cards);

    SPELL_PLAN.emit(out, cards);
    AREA_DAMAGE.emit(out, cards);

    out.push_str(
        "impl crate::cards::CardId { pub(crate) fn burst(self)->Option<Burst> { match self.0 {\n",
    );
    for (id, c) in cards.iter().enumerate() {
        if let Some((_, _, _, op)) = bind(c, BURST) {
            let (verb, grid, tail) = match op {
                Burst::SacrificeSiteOnEntry { grid } => {
                    ("SacrificeSiteOnEntry", grid, String::new())
                }
                Burst::StartDamageOthers { grid } => ("StartDamageOthers", grid, String::new()),
                Burst::DiscardSiteForBlast { grid, destroy } => {
                    ("DiscardSiteForBlast", grid, format!(",destroy:{destroy}"))
                }
            };
            let grid = grid_literal(*grid);
            out.push_str(&format!(" {id} => Some(Burst::{verb} {{grid:{grid}{tail}}}), // {}\n", c.name));
        }
    }
    out.push_str("_=>None, } } }");
    out.push('\n');

    out.push_str(
        "impl crate::cards::CardId { pub(crate) fn frog_token(self)->bool { match self.0 {\n",
    );
    for (id, c) in cards.iter().enumerate() {
        if crate::declarations::frog_token(c) {
            out.push_str(&format!("{id} => true, // {}\n", c.name));
        }
    }
    out.push_str("_=>false, } } }\n");
    ATTACK_KILL.emit(out, cards);
    STRIKE_RIDER.emit(out, cards);

    SITE_DEFENCE.emit(out, cards);
    MORTALITY.emit(out, cards);

    SUMMON_WHEN_SEEN.emit(out, cards);
    REVEAL_GENESIS.emit(out, cards);

    ARTIFACT_COPY.emit(out, cards);
    INHERITANCE.emit(out, cards);

    DOCUMENT_CAST.emit(out, cards);
    RESURRECTION.emit(out, cards);

    PLUNDER_RULE.emit(out, cards);
    MAP_BONUS.emit(out, cards);

    MARKED_REWARD.emit(out, cards);
    ANIMATION_RULE.emit(out, cards);

    ARCHIVE_CYCLE.emit(out, cards);
    CHANGE_CONTROL.emit(out, cards);

    // The printed noun covers both minions and sites. Classify once at lowering.
    out.push_str("impl crate::cards::CardId { pub(crate) fn court(self)->bool { match self.0 {\n");
    for (id, card) in cards.iter().enumerate() {
        if card
            .name
            .split(|ch: char| !ch.is_alphanumeric())
            .any(|word| word == "Court")
        {
            out.push_str(&format!("{id} => true, // {}\n", card.name));
        }
    }
    out.push_str("_=>false, } } }\n");
    DRAW_EFFECT.emit(out, cards);
    COURT_RULE.emit(out, cards);

    RELOCATION.emit(out, cards);
    ON_UNBURROW.emit(out, cards);

    WATER_PURSUIT.emit(out, cards);
    TETHER.emit(out, cards);

    COLLECTION_ENTRY.emit(out, cards);
    RIFT_ACTION.emit(out, cards);

    UNIT_RESPONSE.emit(out, cards);
    END_MOVEMENT.emit(out, cards);

    UNIT_ACTION.emit(out, cards);
    ENCOUNTER_GENESIS.emit(out, cards);

    TRAVEL.emit(out, cards);
    SITE_CONTACT.emit(out, cards);

    SITE_EXCHANGE.emit(out, cards);
    SITE_OVERLAP.emit(out, cards);

    BODY_SHAPE.emit(out, cards);
    SITE_FLIGHT.emit(out, cards);

    ENTRY_SPELL.emit(out, cards);
    AMBUSH.emit(out, cards);

    TOP_ACCESS.emit(out, cards);
    SUMMON_MODIFIER.emit(out, cards);

    CAST_REACTION.emit(out, cards);
    AREA_SILENCE.emit(out, cards);

    EDGE_RULE.emit(out, cards);
    EQUIPMENT_PERMISSION.emit(out, cards);

    ARTIFACT_PULL.emit(out, cards);
    SITE_UPKEEP.emit(out, cards);

    ARTIFACT_LIABILITY.emit(out, cards);

    out.push_str("use PriceRarity::{Ordinary, Elite, Unique};\n");
    COLLECTION_ACCESS.emit(out, cards);
    DIGGING_GRANT.emit(out, cards);

    DESTINATION_PRICE.emit(out, cards);

    out.push_str("use crate::cards::CardId as Companion; use named::{Tawny, Bruin}; use PriceRarity::Exceptional;\n");
    // The public observation exposes a fixed array. Derive its width and
    // the commitment point from the same declaration.
    let mut widths = AVATAR_CAST_MODE.rows
        .iter()
        .filter_map(|(_, _, _, op)| match op {
            AvatarCastMode::BanishCemeteryMagicCopyOne { offerings } => Some(*offerings),
            _ => None,
        });
    let width = widths.next().expect("copy offering width");
    assert!(
        width > 0 && widths.all(|n| n == width),
        "copy views require a uniform positive width"
    );
    out.push_str(&format!("pub const COPY_OFFERINGS:usize={width};\n"));
    out.push_str("impl crate::cards::CardId {
        pub fn plays_only_from_atlas(self)->bool { matches!(self.atlas_play(),Some(AtlasPlay::TopAdjacentOnly { .. })) }
        pub fn replaces_rubble_from_atlas(self)->bool { matches!(self.atlas_play(),Some(AtlasPlay::ReplaceRubble { .. })) }
    }\n");
    SITE_STACK.emit(out, cards);
    ATLAS_PLAY.emit(out, cards);

    COMPANION_RULE.emit(out, cards);
    AVATAR_CAST_MODE.emit(out, cards);

    // A single power band has a single board mask. Fail at generation if a
    // second distinct band would require another mask.
    let mut bands = TERRAIN_POLICY.rows.iter().filter_map(|(_, _, _, op)| match op {
        TerrainPolicy::ForbidEntry { min_power } => Some(*min_power),
        _ => None,
    });
    let threshold = bands.next().expect("entry band");
    assert!(
        bands.all(|n| n == threshold),
        "distinct power bands need independent masks"
    );
    out.push_str(&format!("pub(crate) const ENTRY_POWER:i16={threshold};\n"));
    ATLAS_REPLACEMENT.emit(out, cards);
    SITE_CASTER_GRANT.emit(out, cards);

    END_SITE_REMOVAL.emit(out, cards);
    SITE_ENGAGEMENT.emit(out, cards);

    ARTIFACT_INCOME.emit(out, cards);
    UNIT_TRAIT.emit(out, cards);

    TERRAIN_POLICY.emit(out, cards);
    ATLAS_SPELL.emit(out, cards);

    SITE_SACRIFICE.emit(out, cards);
    SITE_ARRIVAL.emit(out, cards);

    OPENING_HAND.emit(out, cards);
    AVATAR_ACTIVATION.emit(out, cards);
    ENTRY_HAND_OR_CONTROL.emit(out, cards);
    out.push_str("impl crate::cards::CardId { pub fn uses_spellbook_for_sites(self)->bool {matches!(self.opening_hand(), Some(OpeningRule::Hand{sites_in_spellbook:true,..}))} }\n");
}
/// What this printing changes about building a deck, for `DeckRules` in `src/deck.rs`.
pub(crate) fn deck_rules(c: &Card) -> Vec<&'static str> {
    let sites_in_spellbook =
        bind(c, OPENING_HAND).is_some_and(|row| matches!(row.3, OpeningRule::Hand { sites_in_spellbook: true, .. }));
    let distinct_marks =
        bind(c, MAP_BONUS).is_some_and(|row| matches!(row.3, MapBonus::MarkedDocuments { distinct: true, .. }));
    [
        (sites_in_spellbook, "sites_in_spellbook"),
        (distinct_marks, "distinct_marks"),
        (bind(c, MARKED_REWARD).is_some(), "marked"),
        (super::unlimited_copies(c), "unlimited_copies"),
    ]
    .into_iter()
    .filter_map(|(applies, rule)| applies.then_some(rule))
    .collect()
}
pub(super) fn projection(c: &Card, slots: &super::Slots, key: &str, line: &str) -> Option<(String, &'static str)> {
    static OWNERS: std::sync::OnceLock<Owners> = std::sync::OnceLock::new();
    let owners = OWNERS.get_or_init(policies::owners);
    if let Some(owner) = owners.get(&(c.kind.as_str(), c.text.as_str(), key)) {
        return (owner.review)(c, key, line).map(|op| (op, owner.method));
    }
    if key == "Activated/0"
        && let Some(rule) = slots.printed.water_flood
        && rule.text.split_once("\n\n").map(|(_, ability)| ability) == Some(line)
    {
        return Some((rule.op.to_string(), "water_flood_rule"));
    }
    if c.kind == "Artifact"
        && key == "Static/0"
        && line == "Provides (1)."
        && c.text.lines().next() == Some(line)
        && crate::effects::income(c).0 == 1
    {
        return Some(("static_extra_mana=1".into(), "CARD_IR"));
    }
    if c.kind == "Artifact"
        && key == "Static/1"
        && line == "and can see stealthed enemies."
        && c.text == "Bearer has Ranged and can see stealthed enemies."
        && super::keywords(c) & (1 << 24) != 0
    {
        return Some((
            "Bearer sees stealthed enemies".into(),
            "Keywords::BEARER_TRUESIGHT",
        ));
    }
    if (key == "Activated/0" && bind(c, ATLAS_PLAY).is_some()
        || key == "Activated/0" && bind(c, OPENING_HAND).is_some())
        && let Some(draw) = site_action(c)
        && line
            == if draw {
                "Tap → Play or draw a site."
            } else {
                "Tap → Play a site."
            }
    {
        return Some((
            format!("play_from_hand=true, draw_from_atlas={draw}"),
            "avatar_site_action",
        ));
    }
    if key == "Keyword/0"
        && c.text.lines().next() == Some(line)
        && let Some(rule) = &slots.spell_restriction
        && rule.permitted.len() > 1
    {
        let label = rule.permitted.iter().map(|s| s[..1].to_uppercase() + &s[1..])
            .collect::<Vec<_>>().join(" and ");
        if line == format!("{label} Spellcaster") {
            // The review ledger displays elements as structured JSON values.
            let elements = rule.permitted.iter().copied().map(serde_json::Value::from).collect::<Vec<_>>();
            return Some((format!("Spellcaster {elements:?}"), "allows_spell"));
        }
    }
    if key == "Genesis/0" && c.text == line && let Some(plan) = slots.collection {
        return Some((
            format!(
                "Optional cast here, threshold {:?}, choices {:?}",
                super::pip_label(plan.thresholds, true), plan.choices
            ),
            "collection_genesis",
        ));
    }
    if key == "Activated/0"
        && c.kind == "Artifact"
        && line == format!("\"{}\"", c.text.replace('"', "\"\""))
        && let Some(super::ArtifactActivation::Declared(_, _, op)) = slots.artifact_activation
    {
        return Some((op.emit(), "artifact_activation"));
    }
    let flags = super::keywords(c);
    let printed = match (key, line) {
        ("Carry/0", "May carry an ally.") => Some((30, "OneAlly")),
        ("Carry/0", "May carry any number of allied minions.") => Some((22, "AlliedMinions")),
        ("Static/1", "but it can't drop this Weapon")
            if c.text
                == "Bearer has +3 power, but it can't drop this Weapon and its controller loses 2 life at the end of their turn." =>
        {
            Some((17, "CANT_DROP"))
        }
        ("Static/0", "Artifacts can't be carried here.") if c.text.lines().next() == Some(line) => {
            Some((19, "BLOCKS_CARRYING_HERE"))
        }
        _ => None,
    };
    if let Some((bit, meaning)) = printed
        && flags & (1 << bit) != 0
    {
        return Some((meaning.into(), "generated_cards"));
    }
    super::payments::projection(c, key, line).map(|v| (v, "payment"))
}
pub(super) fn site_action(c: &Card) -> Option<bool> {
    if c.kind != "Avatar" {
        return None;
    }
    c.text.lines().find_map(|line|match line {
      "Tap → Play or draw a site."|"Tap → Play, draw, or digest a site."|"Tap → Play or draw a site. If you played an earth site, fill a void adjacent to you with Rubble."|"Tap → Play or draw a site. If this is your first turn, summon Tawny here."=>Some(true),
      "Tap → Play a site."=>Some(false),
      _=>None
    })
}
#[test]
fn bindings_are_exact_and_independent_of_catalogue_order() {
    for &(kind, text, keys, op) in OPENING_HAND.rows {
        let mut c: Card = serde_json::from_value(
            serde_json::json!({"name":"Renamed","type":kind,"text":text,"keywords":{},"script":{}}),
        )
        .unwrap();
        let key = keys.iter().next().unwrap();
        let mut reversed = OPENING_HAND.rows.to_vec();
        reversed.reverse();
        assert_eq!(bind(&c, &OPENING_HAND.with_rows(&reversed)).unwrap().3, op);
        assert!(projection(&c, &super::instructions(&c), key, crate::dsl::printed::fragment(kind, text, key).unwrap()).is_some());
        assert!(projection(&c, &super::instructions(&c), key, "changed").is_none());
        reversed.extend_from_slice(OPENING_HAND.rows);
        assert!(std::panic::catch_unwind(|| bind(&c, &OPENING_HAND.with_rows(&reversed))).is_err());
        c.kind.clear();
        assert!(bind(&c, OPENING_HAND).is_none());
    }
}

pub(crate) fn travel_target(c: &Card) -> Option<crate::declarations::Target> {
    use crate::declarations::Target;
    match bind(c, TRAVEL)?.3 {
        Travel::TrailThisTurn { .. } => Some(Target::AllyUnit),
        Travel::AllyFires { .. } => Some(Target::None),
        _ => None,
    }
}
pub(super) fn bearer_shot(c: &Card) -> bool {
    matches!(
        bind(c, TRAVEL),
        Some((_, _, _, Travel::TapBearerToFire { .. }))
    )
}

pub(crate) fn encounter_genesis(c: &Card) -> bool {
    bind(c, ENCOUNTER_GENESIS).is_some()
}

pub(crate) fn relocation_target(c: &Card) -> Option<crate::declarations::Target> {
    use crate::declarations::Target;
    use RelocationSpell::*;
    Some(match bind(c, RELOCATION)?.3 {
        TeleportAllyToSurface => Target::Site,
        TeleportAllyThenDraw { .. } => Target::None,
        ExchangeLocations { .. } => Target::Swap,
        DiagonalTeleport { .. } => Target::Displace,
        StepToWaterThenSubmerge { .. } => Target::WaterSite,
        PushSurfaceCardinal { .. } => Target::CardinalDirection,
        RotateSurfaceSquare { .. } => Target::SquareRotation,
        FloodLineFromAlliedWater { .. } => Target::WaterLine,
    })
}

pub(crate) fn control_genesis(c: &Card) -> bool {
    matches!(
        bind(c, CHANGE_CONTROL),
        Some((
            _,
            _,
            _,
            ChangeControl::ControlHereWhilePresent { .. }
                | ChangeControl::NextAvatarStrikePullBothHere { .. }
        ))
    )
}

pub(super) fn attack_plunder(c: &Card) -> Option<usize> {
    match bind(c, PLUNDER_RULE)?.3 {
        PlunderRule::OnAttack { spells } => Some(spells),
        _ => None,
    }
}

pub(crate) fn conjure_copy(c: &Card) -> bool {
    bind(c, ARTIFACT_COPY).is_some()
}

pub(crate) fn site_blast(c: &Card) -> bool {
    matches!(
        bind(c, BURST),
        Some((_, _, _, Burst::DiscardSiteForBlast { .. }))
    )
}
pub(crate) fn group_target(c: &Card) -> Option<crate::declarations::Target> {
    use crate::declarations::Target;
    Some(match bind(c, AREA_DAMAGE)?.3 {
        AreaDamage::OtherNearbyMinionsLethal { .. } => Target::None,
        AreaDamage::EnemiesFromCasterOrWard { .. } => Target::CasterOrAlliedWard,
        AreaDamage::LocationWithinTwoSteps { .. } => Target::LocationWithinTwoSteps,
    })
}

pub(crate) use ops::SpellPlan as Spell;
pub(crate) fn spell(c: &Card) -> Option<Spell> {
    Some(bind(c, SPELL_PLAN)?.3)
}

pub(crate) use ops::SpecialAction as Special;
pub(crate) fn special(c: &Card) -> Option<Special> {
    Some(bind(c, SPECIAL_ACTION)?.3)
}
pub(crate) fn fight_target(c: &Card) -> Option<crate::declarations::Target> {
    use crate::declarations::Target;
    let Special::Fight { each_nearby, .. } = special(c)? else {
        return None;
    };
    Some(if each_nearby {
        Target::None
    } else {
        Target::Duel
    })
}

pub(crate) fn random_damage(c: &Card) -> bool {
    matches!(
        bind(c, RANDOM_EVENT),
        Some((_, _, _, RandomEvent::DamageUnitAtLocation { .. }))
    )
}

pub(crate) use ops::SpellSequence as Sequence;
pub(crate) fn sequence(c: &Card) -> Option<Sequence> {
    Some(bind(c, SPELL_SEQUENCE)?.3)
}

pub(crate) fn flood_operand(c: &Card) -> Option<&'static crate::operand::Operand> {
    matches!(sequence(c), Some(Sequence::FloodRealmAndSubmerge { .. }))
        .then_some(&crate::operand::Operand::TheFlood)
}

#[test]
fn rules_follow_printed_occurrences_and_reject_duplicate_bindings() {
    fn exercise<T: Copy + std::fmt::Debug + Eq + std::panic::RefUnwindSafe>(
        defs: &Scoped<'_, T>,
    ) {
        let mut reversed = defs.rows.to_vec();
        reversed.reverse();
        for &(kind, text, keys, op) in defs.rows {
            let mut card: Card = serde_json::from_value(serde_json::json!({
                "name":"New printing","type":kind,"text":text,"keywords":{},"script":{}
            }))
            .unwrap();
            assert_eq!(bind(&card, &defs.with_rows(&reversed)).unwrap().3, op);
            assert_eq!(rule(&card, "Absent/999", defs), None);
            for key in keys.iter() {
                assert_eq!(rule(&card, key, defs), Some(op));
                let instruction = crate::dsl::printed::fragment(kind, text, key).unwrap();
                assert_eq!(
                    review(&card, key, instruction, defs),
                    Some(format!("{op:?}"))
                );
                assert!(review(&card, key, "changed", defs).is_none());
                assert!(review(&card, "Absent/999", instruction, defs).is_none());
            }
            let duplicate = [(kind, text, keys, op); 2];
            assert!(std::panic::catch_unwind(|| bind(&card, &defs.with_rows(&duplicate))).is_err());
            card.text.push('!');
            assert!(bind(&card, defs).is_none());
        }
    }
    exercise(OPENING_HAND);
    exercise(AVATAR_ACTIVATION);
    exercise(ENTRY_HAND_OR_CONTROL);
    exercise(SITE_ARRIVAL);
    exercise(SITE_SACRIFICE);
    exercise(ATLAS_SPELL);
    exercise(TERRAIN_POLICY);
    exercise(UNIT_TRAIT);
    exercise(ARTIFACT_INCOME);
    exercise(SITE_ENGAGEMENT);
    exercise(END_SITE_REMOVAL);
    exercise(SITE_CASTER_GRANT);
    exercise(ATLAS_REPLACEMENT);
    exercise(AVATAR_CAST_MODE);
    exercise(COMPANION_RULE);
    exercise(ATLAS_PLAY);
    exercise(SITE_STACK);
    exercise(DESTINATION_PRICE);
    exercise(DIGGING_GRANT);
    exercise(COLLECTION_ACCESS);
    exercise(ARTIFACT_LIABILITY);
    exercise(SITE_UPKEEP);
    exercise(ARTIFACT_PULL);
    exercise(EQUIPMENT_PERMISSION);
    exercise(EDGE_RULE);
    exercise(AREA_SILENCE);
    exercise(CAST_REACTION);
    exercise(SUMMON_MODIFIER);
    exercise(TOP_ACCESS);
    exercise(AMBUSH);
    exercise(ENTRY_SPELL);
    exercise(SITE_FLIGHT);
    exercise(BODY_SHAPE);
    exercise(SITE_OVERLAP);
    exercise(SITE_EXCHANGE);
    exercise(SITE_CONTACT);
    exercise(TRAVEL);
    exercise(ENCOUNTER_GENESIS);
    exercise(UNIT_ACTION);
    exercise(END_MOVEMENT);
    exercise(UNIT_RESPONSE);
    exercise(RIFT_ACTION);
    exercise(COLLECTION_ENTRY);
    exercise(TETHER);
    exercise(WATER_PURSUIT);
    exercise(ON_UNBURROW);
    exercise(RELOCATION);
    exercise(COURT_RULE);
    exercise(DRAW_EFFECT);
    exercise(CHANGE_CONTROL);
    exercise(ARCHIVE_CYCLE);
    exercise(ANIMATION_RULE);
    exercise(MARKED_REWARD);
    exercise(MAP_BONUS);
    exercise(PLUNDER_RULE);
    exercise(RESURRECTION);
    exercise(DOCUMENT_CAST);
    exercise(INHERITANCE);
    exercise(ARTIFACT_COPY);
    exercise(REVEAL_GENESIS);
    exercise(SUMMON_WHEN_SEEN);
    exercise(MORTALITY);
    exercise(SITE_DEFENCE);
    exercise(STRIKE_RIDER);
    exercise(ATTACK_KILL);
    exercise(BURST);
    exercise(AREA_DAMAGE);
    exercise(SPELL_PLAN);
    exercise(SPECIAL_ACTION);
    exercise(RANDOM_EVENT);
    exercise(MOVEMENT_TRAP);
    exercise(SITE_EVENT);
    exercise(RELIC_EVENT);
    exercise(TRAP_RULE);
    exercise(ENTRY_CHOICE);
    exercise(INTERACTION);
    exercise(TURN_EVENT);
    exercise(AVATAR_ACTION);
    exercise(CAST_RESPONSE);
    exercise(SPELL_SEQUENCE);
}

pub(crate) fn summon_at_avatar(c: &Card) -> bool {
    matches!(bind(c, COLLECTION_ACCESS), Some((_, _, _, CollectionAccessRule::SummonAtAvatar { .. })))
}

pub(crate) fn replaces_cast(c: &Card) -> bool {
    matches!(bind(c, ENTRY_SPELL), Some((_, _, _, EntrySpell::DealMinionsToRow { .. })))
        || summon_at_avatar(c)
}
