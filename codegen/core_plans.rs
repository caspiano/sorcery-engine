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

// Full printed identity binds execution. Explicit occurrences scope the review
// to the clauses implemented by this policy, including split paragraphs.
pub(super) type Definition<T> = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
    T,
);
pub(super) fn bind<'a, T>(c: &Card, defs: &'a [Definition<T>]) -> Option<&'a Definition<T>> {
    let mut candidates = defs
        .iter()
        .filter(|(kind, text, ..)| c.kind == *kind && c.text == *text);
    let binding = candidates.next()?;
    assert!(
        candidates.next().is_none(),
        "conflicting rules for {}",
        c.name
    );
    Some(binding)
}
pub(super) fn review<T: std::fmt::Debug>(
    c: &Card,
    key: &str,
    line: &str,
    defs: &[Definition<T>],
) -> Option<String> {
    let (_, _, keys, op) = bind(c, defs)?;
    let decoded;
    let line = if let Some(quoted) = line.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        decoded = quoted.replace("\"\"", "\"");
        decoded.as_str()
    } else {
        line
    };
    keys.contains(&(key, line)).then(|| format!("{op:?}"))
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
    super::emit_policy(out, cards, "spell_sequence", "SpellSequence", |c| {
        bind(c, SPELL_SEQUENCE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "cast_response", "CastResponse", |c| {
        bind(c, CAST_RESPONSE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "avatar_action", "AvatarAction", |c| {
        bind(c, AVATAR_ACTION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "turn_event", "TurnEvent", |c| {
        bind(c, TURN_EVENT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "interaction", "Interaction", |c| {
        bind(c, INTERACTION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "entry_choice", "EntryChoice", |c| {
        bind(c, ENTRY_CHOICE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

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
    super::emit_policy(out, cards, "trap_rule", "TrapRule", |c| {
        bind(c, TRAP_RULE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "relic_event", "RelicEvent", |c| {
        bind(c, RELIC_EVENT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_event", "SiteEvent", |c| {
        bind(c, SITE_EVENT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "movement_trap", "MovementTrap", |c| {
        bind(c, MOVEMENT_TRAP).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "random_event", "RandomEvent", |c| {
        bind(c, RANDOM_EVENT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "special_action", "SpecialAction", |c| {
        bind(c, SPECIAL_ACTION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "spell_plan", "SpellPlan", |c| {
        bind(c, SPELL_PLAN).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "area_damage", "AreaDamage", |c| {
        bind(c, AREA_DAMAGE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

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
    super::emit_policy(out, cards, "attack_kill", "AttackKill", |c| {
        bind(c, ATTACK_KILL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "strike_rider", "StrikeRider", |c| {
        bind(c, STRIKE_RIDER).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_defence", "SiteDefence", |c| {
        bind(c, SITE_DEFENCE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "mortality", "Mortality", |c| {
        bind(c, MORTALITY).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "summon_when_seen", "SightTrigger", |c| {
        bind(c, SUMMON_WHEN_SEEN).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "reveal_genesis", "RevealGenesis", |c| {
        bind(c, REVEAL_GENESIS).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "artifact_copy", "ArtifactCopy", |c| {
        bind(c, ARTIFACT_COPY).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "inheritance", "Inheritance", |c| {
        bind(c, INHERITANCE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "document_cast", "DocumentCast", |c| {
        bind(c, DOCUMENT_CAST).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "resurrection", "Resurrection", |c| {
        bind(c, RESURRECTION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "plunder_rule", "PlunderRule", |c| {
        bind(c, PLUNDER_RULE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "map_bonus", "MapBonus", |c| {
        bind(c, MAP_BONUS).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "marked_reward", "MarkedReward", |c| {
        bind(c, MARKED_REWARD).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "animation_rule", "AnimationRule", |c| {
        bind(c, ANIMATION_RULE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "archive_cycle", "ArchiveCycle", |c| {
        bind(c, ARCHIVE_CYCLE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "change_control", "ChangeControl", |c| {
        bind(c, CHANGE_CONTROL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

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
    super::emit_policy(out, cards, "draw_effect", "DrawEffect", |c| {
        bind(c, DRAW_EFFECT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "court_rule", "CourtRule", |c| {
        bind(c, COURT_RULE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "relocation", "RelocationSpell", |c| {
        bind(c, RELOCATION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "on_unburrow", "Unburrow", |c| {
        bind(c, ON_UNBURROW).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "water_pursuit", "WaterPursuit", |c| {
        bind(c, WATER_PURSUIT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "tether", "Tether", |c| {
        bind(c, TETHER).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "collection_entry", "CollectionEntry", |c| {
        bind(c, COLLECTION_ENTRY).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "rift_action", "RiftAction", |c| {
        bind(c, RIFT_ACTION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "unit_response", "UnitResponse", |c| {
        bind(c, UNIT_RESPONSE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "end_movement", "EndMovement", |c| {
        bind(c, END_MOVEMENT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "unit_action", "UnitAction", |c| {
        bind(c, UNIT_ACTION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "encounter_genesis", "EncounterGenesis", |c| {
        bind(c, ENCOUNTER_GENESIS).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "travel", "Travel", |c| {
        bind(c, TRAVEL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_contact", "SiteContact", |c| {
        bind(c, SITE_CONTACT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_exchange", "SiteExchange", |c| {
        bind(c, SITE_EXCHANGE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_overlap", "SiteOverlap", |c| {
        bind(c, SITE_OVERLAP).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "body_shape", "BodyShape", |c| {
        bind(c, BODY_SHAPE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_flight", "SiteFlight", |c| {
        bind(c, SITE_FLIGHT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "entry_spell", "EntrySpell", |c| {
        bind(c, ENTRY_SPELL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "ambush", "Ambush", |c| {
        bind(c, AMBUSH).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "top_access", "TopAccess", |c| {
        bind(c, TOP_ACCESS).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "summon_modifier", "SummonModifier", |c| {
        bind(c, SUMMON_MODIFIER).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "cast_reaction", "CastReaction", |c| {
        bind(c, CAST_REACTION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "area_silence", "AreaSilence", |c| {
        bind(c, AREA_SILENCE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "edge_rule", "EdgeRule", |c| {
        bind(c, EDGE_RULE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(
        out,
        cards,
        "equipment_permission",
        "EquipmentPermission",
        |c| bind(c, EQUIPMENT_PERMISSION).map(|(_, text, _, op)| (*text, *op)),
    );
    out.push('\n');

    super::emit_policy(out, cards, "artifact_pull", "ArtifactPull", |c| {
        bind(c, ARTIFACT_PULL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_upkeep", "SiteUpkeep", |c| {
        bind(c, SITE_UPKEEP).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "artifact_liability", "Liability", |c| {
        bind(c, ARTIFACT_LIABILITY).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    out.push_str("use PriceRarity::{Ordinary, Elite, Unique};\n");
    super::emit_policy(
        out,
        cards,
        "collection_access",
        "CollectionAccessRule",
        |c| bind(c, COLLECTION_ACCESS).map(|(_, text, _, op)| (*text, *op)),
    );
    out.push('\n');

    super::emit_policy(out, cards, "digging_grant", "DiggingGrant", |c| {
        bind(c, DIGGING_GRANT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "destination_price", "DestinationPrice", |c| {
        bind(c, DESTINATION_PRICE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    out.push_str("use crate::cards::CardId as Companion; use named::{Tawny, Bruin}; use PriceRarity::Exceptional;\n");
    // The public observation exposes a fixed array. Derive its width and
    // the commitment point from the same declaration.
    let mut widths = AVATAR_CAST_MODE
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
    super::emit_policy(out, cards, "site_stack", "SiteStack", |c| {
        bind(c, SITE_STACK).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "atlas_play", "AtlasPlay", |c| {
        bind(c, ATLAS_PLAY).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "companion_rule", "CompanionRule", |c| {
        bind(c, COMPANION_RULE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "avatar_cast_mode", "AvatarCastMode", |c| {
        bind(c, AVATAR_CAST_MODE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    // A single power band has a single board mask. Fail at generation if a
    // second distinct band would require another mask.
    let mut bands = TERRAIN_POLICY.iter().filter_map(|(_, _, _, op)| match op {
        TerrainPolicy::ForbidEntry { min_power } => Some(*min_power),
        _ => None,
    });
    let threshold = bands.next().expect("entry band");
    assert!(
        bands.all(|n| n == threshold),
        "distinct power bands need independent masks"
    );
    out.push_str(&format!("pub(crate) const ENTRY_POWER:i16={threshold};\n"));
    super::emit_policy(out, cards, "atlas_replacement", "AtlasReplacement", |c| {
        bind(c, ATLAS_REPLACEMENT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_caster_grant", "SiteCasterGrant", |c| {
        bind(c, SITE_CASTER_GRANT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "end_site_removal", "EndSiteRemoval", |c| {
        bind(c, END_SITE_REMOVAL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_engagement", "SiteEngagement", |c| {
        bind(c, SITE_ENGAGEMENT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "artifact_income", "ArtifactIncome", |c| {
        bind(c, ARTIFACT_INCOME).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "unit_trait", "UnitTrait", |c| {
        bind(c, UNIT_TRAIT).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "terrain_policy", "TerrainPolicy", |c| {
        bind(c, TERRAIN_POLICY).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "atlas_spell", "AtlasSpell", |c| {
        bind(c, ATLAS_SPELL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_sacrifice", "SiteSacrifice", |c| {
        bind(c, SITE_SACRIFICE).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "site_arrival", "SiteArrival", |c| {
        bind(c, SITE_ARRIVAL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');

    super::emit_policy(out, cards, "opening_hand", "OpeningRule", |c| {
        bind(c, OPENING_HAND).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');
    super::emit_policy(out, cards, "avatar_activation", "AvatarActivation", |c| {
        bind(c, AVATAR_ACTIVATION).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');
    super::emit_policy(out, cards, "entry_hand_or_control", "EntryCommand", |c| {
        bind(c, ENTRY_HAND_OR_CONTROL).map(|(_, text, _, op)| (*text, *op))
    });
    out.push('\n');
    out.push_str("impl crate::cards::CardId { pub fn uses_spellbook_for_sites(self)->bool {matches!(self.opening_hand(), Some(OpeningRule::Hand{sites_in_spellbook:true,..}))} }\n");
}
pub(super) fn projection(c: &Card, key: &str, line: &str) -> Option<(String, &'static str)> {
    if let Some(op) = review(c, key, line, OPENING_HAND) {
        return Some((op, "opening_hand"));
    }
    if let Some(op) = review(c, key, line, AVATAR_ACTIVATION) {
        return Some((op, "avatar_activation"));
    }
    if let Some(op) = review(c, key, line, ENTRY_HAND_OR_CONTROL) {
        return Some((op, "entry_hand_or_control"));
    }
    if let Some(op) = review(c, key, line, SITE_ARRIVAL) {
        return Some((op, "site_arrival"));
    }
    if let Some(op) = review(c, key, line, SITE_SACRIFICE) {
        return Some((op, "site_sacrifice"));
    }
    if let Some(op) = review(c, key, line, ATLAS_SPELL) {
        return Some((op, "atlas_spell"));
    }
    if key == "Activated/0" {
        for &(kind, text, rule) in crate::declarations::WATER_FLOOD_RULES {
            if c.kind == kind
                && c.text == text
                && text.split_once("\n\n").map(|(_, ability)| ability) == Some(line)
            {
                return Some((rule.to_string(), "water_flood_rule"));
            }
        }
    }
    if let Some(op) = review(c, key, line, TERRAIN_POLICY) {
        return Some((op, "terrain_policy"));
    }
    if let Some(op) = review(c, key, line, UNIT_TRAIT) {
        return Some((op, "unit_trait"));
    }
    if let Some(op) = review(c, key, line, ARTIFACT_INCOME) {
        return Some((op, "artifact_income"));
    }
    if let Some(op) = review(c, key, line, SITE_ENGAGEMENT) {
        return Some((op, "site_engagement"));
    }
    if let Some(op) = review(c, key, line, END_SITE_REMOVAL) {
        return Some((op, "end_site_removal"));
    }
    if let Some(op) = review(c, key, line, SITE_CASTER_GRANT) {
        return Some((op, "site_caster_grant"));
    }
    if let Some(op) = review(c, key, line, ATLAS_REPLACEMENT) {
        return Some((op, "atlas_replacement"));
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
    if let Some(op) = review(c, key, line, AVATAR_CAST_MODE) {
        return Some((op, "avatar_cast_mode"));
    }
    if let Some(op) = review(c, key, line, COMPANION_RULE) {
        return Some((op, "companion_rule"));
    }
    if let Some(op) = review(c, key, line, ATLAS_PLAY) {
        return Some((op, "atlas_play"));
    }
    if let Some(op) = review(c, key, line, SITE_STACK) {
        return Some((op, "site_stack"));
    }
    if key == "Activated/0" && bind(c, ATLAS_PLAY).is_some()
        || key == "Activated/0" && bind(c, OPENING_HAND).is_some()
    {
        if let Some(draw) = site_action(c)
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
    }
    if key == "Keyword/0" && c.text.lines().next() == Some(line) && super::casting(c).is_some() {
        let elements = c.keywords["spellcasterElements"].as_array()?;
        let label = elements
            .iter()
            .map(|v| {
                let s = v.as_str().unwrap();
                s[..1].to_uppercase() + &s[1..]
            })
            .collect::<Vec<_>>()
            .join(" and ");
        if line == format!("{label} Spellcaster") {
            return Some((format!("Spellcaster {elements:?}"), "allows_spell"));
        }
    }
    if key == "Genesis/0"
        && c.kind == "Site"
        && c.text == line
        && let Some((_, names)) = crate::declarations::COLLECTION_GENESIS
            .iter()
            .find(|(printed, _)| *printed == line)
    {
        return Some((
            format!(
                "Optional cast here, threshold {:?}, choices {names:?}",
                super::pip_label(super::collection_requirement(line),true)
            ),
            "collection_genesis",
        ));
    }
    if key == "Activated/0"
        && c.kind == "Artifact"
        && line == format!("\"{}\"", c.text.replace('"', "\"\""))
        && let Some((_, _, op)) = crate::declarations::ARTIFACT_ACTIVATIONS
            .iter()
            .find(|(_, text, _)| *text == c.text)
    {
        return Some((op.emit(), "artifact_activation"));
    }
    if let Some(op) = review(c, key, line, COLLECTION_ACCESS) {
        return Some((op, "collection_access"));
    }
    if let Some(op) = review(c, key, line, DESTINATION_PRICE) {
        return Some((op, "destination_price"));
    }
    if let Some(op) = review(c, key, line, DIGGING_GRANT) {
        return Some((op, "digging_grant"));
    }
    if let Some(op) = review(c, key, line, ARTIFACT_LIABILITY) {
        return Some((op, "artifact_liability"));
    }
    if let Some(op) = review(c, key, line, SITE_UPKEEP) {
        return Some((op, "site_upkeep"));
    }
    if let Some(op) = review(c, key, line, ARTIFACT_PULL) {
        return Some((op, "artifact_pull"));
    }
    if let Some(op) = review(c, key, line, EQUIPMENT_PERMISSION) {
        return Some((op, "equipment_permission"));
    }
    if let Some(op) = review(c, key, line, EDGE_RULE) {
        return Some((op, "edge_rule"));
    }
    if let Some(op) = review(c, key, line, AREA_SILENCE) {
        return Some((op, "area_silence"));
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
    if let Some(op) = review(c, key, line, CAST_REACTION) {
        return Some((op, "cast_reaction"));
    }
    if let Some(op) = review(c, key, line, SUMMON_MODIFIER) {
        return Some((op, "summon_modifier"));
    }
    if let Some(op) = review(c, key, line, TOP_ACCESS) {
        return Some((op, "top_access"));
    }
    if let Some(op) = review(c, key, line, AMBUSH) {
        return Some((op, "ambush"));
    }
    if let Some(op) = review(c, key, line, ENTRY_SPELL) {
        return Some((op, "entry_spell"));
    }
    if let Some(op) = review(c, key, line, SITE_FLIGHT) {
        return Some((op, "site_flight"));
    }
    if let Some(op) = review(c, key, line, BODY_SHAPE) {
        return Some((op, "body_shape"));
    }
    if let Some(op) = review(c, key, line, SITE_OVERLAP) {
        return Some((op, "site_overlap"));
    }
    if let Some(op) = review(c, key, line, SITE_EXCHANGE) {
        return Some((op, "site_exchange"));
    }
    if let Some(op) = review(c, key, line, SITE_CONTACT) {
        return Some((op, "site_contact"));
    }
    if let Some(op) = review(c, key, line, TRAVEL) {
        return Some((op, "travel"));
    }
    if let Some(op) = review(c, key, line, ENCOUNTER_GENESIS) {
        return Some((op, "encounter_genesis"));
    }
    if let Some(op) = review(c, key, line, UNIT_ACTION) {
        return Some((op, "unit_action"));
    }
    if let Some(op) = review(c, key, line, END_MOVEMENT) {
        return Some((op, "end_movement"));
    }
    if let Some(op) = review(c, key, line, UNIT_RESPONSE) {
        return Some((op, "unit_response"));
    }
    if let Some(op) = review(c, key, line, RIFT_ACTION) {
        return Some((op, "rift_action"));
    }
    if let Some(op) = review(c, key, line, COLLECTION_ENTRY) {
        return Some((op, "collection_entry"));
    }
    if let Some(op) = review(c, key, line, TETHER) {
        return Some((op, "tether"));
    }
    if let Some(op) = review(c, key, line, WATER_PURSUIT) {
        return Some((op, "water_pursuit"));
    }
    if let Some(op) = review(c, key, line, ON_UNBURROW) {
        return Some((op, "on_unburrow"));
    }
    if let Some(op) = review(c, key, line, RELOCATION) {
        return Some((op, "relocation"));
    }
    if let Some(op) = review(c, key, line, COURT_RULE) {
        return Some((op, "court_rule"));
    }
    if let Some(op) = review(c, key, line, DRAW_EFFECT) {
        return Some((op, "draw_effect"));
    }
    if let Some(op) = review(c, key, line, CHANGE_CONTROL) {
        return Some((op, "change_control"));
    }
    if let Some(op) = review(c, key, line, ARCHIVE_CYCLE) {
        return Some((op, "archive_cycle"));
    }
    if let Some(op) = review(c, key, line, ANIMATION_RULE) {
        return Some((op, "animation_rule"));
    }
    if let Some(op) = review(c, key, line, MARKED_REWARD) {
        return Some((op, "marked_reward"));
    }
    if let Some(op) = review(c, key, line, MAP_BONUS) {
        return Some((op, "map_bonus"));
    }
    if let Some(op) = review(c, key, line, PLUNDER_RULE) {
        return Some((op, "plunder_rule"));
    }
    if let Some(op) = review(c, key, line, RESURRECTION) {
        return Some((op, "resurrection"));
    }
    if let Some(op) = review(c, key, line, DOCUMENT_CAST) {
        return Some((op, "document_cast"));
    }
    if let Some(op) = review(c, key, line, INHERITANCE) {
        return Some((op, "inheritance"));
    }
    if let Some(op) = review(c, key, line, ARTIFACT_COPY) {
        return Some((op, "artifact_copy"));
    }
    if let Some(op) = review(c, key, line, REVEAL_GENESIS) {
        return Some((op, "reveal_genesis"));
    }
    if let Some(op) = review(c, key, line, SUMMON_WHEN_SEEN) {
        return Some((op, "summon_when_seen"));
    }
    if let Some(op) = review(c, key, line, MORTALITY) {
        return Some((op, "mortality"));
    }
    if let Some(op) = review(c, key, line, SITE_DEFENCE) {
        return Some((op, "site_defence"));
    }
    if let Some(op) = review(c, key, line, STRIKE_RIDER) {
        return Some((op, "strike_rider"));
    }
    if let Some(op) = review(c, key, line, ATTACK_KILL) {
        return Some((op, "attack_kill"));
    }
    if let Some(op) = review(c, key, line, BURST) {
        return Some((op, "burst"));
    }
    if let Some(op) = review(c, key, line, AREA_DAMAGE) {
        return Some((op, "area_damage"));
    }
    if let Some(op) = review(c, key, line, SPELL_PLAN) {
        return Some((op, "spell_plan"));
    }
    if let Some(op) = review(c, key, line, SPECIAL_ACTION) {
        return Some((op, "special_action"));
    }
    if let Some(op) = review(c, key, line, RANDOM_EVENT) {
        return Some((op, "random_event"));
    }
    if let Some(op) = review(c, key, line, MOVEMENT_TRAP) {
        return Some((op, "movement_trap"));
    }
    if let Some(op) = review(c, key, line, SITE_EVENT) {
        return Some((op, "site_event"));
    }
    if let Some(op) = review(c, key, line, RELIC_EVENT) {
        return Some((op, "relic_event"));
    }
    if let Some(op) = review(c, key, line, TRAP_RULE) {
        return Some((op, "trap_rule"));
    }
    if let Some(op) = review(c, key, line, ENTRY_CHOICE) {
        return Some((op, "entry_choice"));
    }
    if let Some(op) = review(c, key, line, INTERACTION) {
        return Some((op, "interaction"));
    }
    if let Some(op) = review(c, key, line, TURN_EVENT) {
        return Some((op, "turn_event"));
    }
    if let Some(op) = review(c, key, line, AVATAR_ACTION) {
        return Some((op, "avatar_action"));
    }
    if let Some(op) = review(c, key, line, CAST_RESPONSE) {
        return Some((op, "cast_response"));
    }
    if let Some(op) = review(c, key, line, SPELL_SEQUENCE) {
        return Some((op, "spell_sequence"));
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
    for &(kind, text, keys, op) in OPENING_HAND {
        let mut c: Card = serde_json::from_value(
            serde_json::json!({"name":"Renamed","type":kind,"text":text,"keywords":{},"script":{}}),
        )
        .unwrap();
        let mut reversed = OPENING_HAND.to_vec();
        reversed.reverse();
        assert_eq!(bind(&c, &reversed).unwrap().3, op);
        assert!(projection(&c, keys[0].0, keys[0].1).is_some());
        assert!(projection(&c, keys[0].0, "changed").is_none());
        reversed.extend_from_slice(OPENING_HAND);
        assert!(std::panic::catch_unwind(|| bind(&c, &reversed)).is_err());
        c.kind.clear();
        assert!(bind(&c, OPENING_HAND).is_none());
    }
}

pub(crate) fn ally_travel(c: &Card) -> bool {
    matches!(
        bind(c, TRAVEL),
        Some((
            _,
            _,
            _,
            Travel::TrailThisTurn { .. } | Travel::AllyFires { .. }
        ))
    )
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

pub(crate) fn relocation_target(c: &Card, declared: bool) -> Option<crate::declarations::Target> {
    use crate::declarations::Target;
    use RelocationSpell::*;
    Some(match (declared, bind(c, RELOCATION)?.3) {
        (true, TeleportAllyThenDraw { .. }) => Target::None,
        (true, ExchangeLocations { .. }) => Target::Swap,
        (true, DiagonalTeleport { .. }) => Target::Displace,
        (false, StepToWaterThenSubmerge { .. }) => Target::WaterSite,
        (false, PushSurfaceCardinal { .. }) => Target::CardinalDirection,
        (false, RotateSurfaceSquare { .. }) => Target::SquareRotation,
        (false, FloodLineFromAlliedWater { .. }) => Target::WaterLine,
        _ => return None,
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
        defs: &[Definition<T>],
    ) {
        let mut reversed = defs.to_vec();
        reversed.reverse();
        for &(kind, text, keys, op) in defs {
            let mut card: Card = serde_json::from_value(serde_json::json!({
                "name":"New printing","type":kind,"text":text,"keywords":{},"script":{}
            }))
            .unwrap();
            assert_eq!(bind(&card, &reversed).unwrap().3, op);
            for &(key, instruction) in keys {
                assert_eq!(
                    review(&card, key, instruction, defs),
                    Some(format!("{op:?}"))
                );
                assert!(review(&card, key, "changed", defs).is_none());
                assert!(review(&card, "Absent/999", instruction, defs).is_none());
            }
            let duplicate = [(kind, text, keys, op); 2];
            assert!(std::panic::catch_unwind(|| bind(&card, &duplicate)).is_err());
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
