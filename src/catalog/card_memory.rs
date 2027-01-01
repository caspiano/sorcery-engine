//! What the realm remembers about the cards in it, beyond their own rows.
//!
//! A card that fills its belly, chooses a companion or spends its one use stays changed for as long
//! as it is in the realm. Each module keeps its own table of such rows. This list names them all, so
//! Kairos the Archivist returns what a card remembered with the card. His archive includes an effect
//! if it "is currently applying to a card in the realm", but no global effects (FAQ).
//!
//! A new table belongs here if its rows are about cards in the realm. The test below compares every
//! table of the state before and after, and fails for one that was left out.
use super::minion_turn_choices::Frozen;
use crate::cards::CardId;
use crate::state::{GameState, PlayerId};

/// The card that a row is about: a unit, artifact or Aura by its id, a site by when it entered.
enum About {
    Card(u16),
    Site(u32),
}

impl From<u16> for About {
    fn from(id: u16) -> Self {
        Self::Card(id)
    }
}

/// The cards that returned to an earlier state.
pub(crate) struct Returned {
    pub(crate) ids: Vec<u16>,
    /// When each site entered.
    pub(crate) sites: Vec<u32>,
}

impl Returned {
    fn includes(&self, about: impl Into<About>) -> bool {
        match about.into() {
            About::Card(id) => self.ids.contains(&id),
            About::Site(entered_at) => self.sites.contains(&entered_at),
        }
    }
}

/// Each line gives a table, its rows, where it is, and the card that a row is about.
/// A row that names the turn of its use also says where.
macro_rules! card_memory {
    ($($table:ident: $row:ty = $($place:ident).+, $subject:expr $(, used $turn:expr)?;)*) => {
        #[derive(Clone, Debug)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize))]
        pub(crate) struct CardMemory {$(
            #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
            $table: Vec<$row>,
        )*}

        impl CardMemory {
            pub(crate) fn of(state: &GameState) -> Self {
                Self { $($table: state.$($place).+.clone(),)* }
            }

            /// The cards that returned remember what they did then, and nothing since.
            /// Something used on turn `then` is used on the current turn.
            pub(crate) fn recall(&self, state: &mut GameState, returned: &Returned, then: u16) {
                let _now = state.turn;
                $({
                    let about = |row: &$row| {
                        let subject: fn(&$row) -> _ = $subject;
                        returned.includes(subject(row))
                    };
                    let rows = &mut state.$($place).+;
                    rows.retain(|row| !about(row));
                    rows.extend(self.$table.iter().filter(|row| about(row)).copied()$(.map(|mut row| {
                        let used: fn(&mut $row) -> &mut u16 = $turn;
                        if *used(&mut row) == then {
                            *used(&mut row) = _now;
                        }
                        row
                    }))?);
                })*
            }
        }
    };
}

card_memory! {
    copied_tokens: u16 = realm.copied_tokens, |id| *id;
    artifact_copies: u16 = realm.artifact_copies, |id| *id;
    artifact_uses: (u16, u16) = artifact_used_turn, |row| row.0, used |row| &mut row.1;
    artifact_entries: (u16, u16) = realm.artifact_entry_turns, |row| row.0;
    artifact_counters: (u16, u8) = realm.artifact_counters, |row| row.0;
    artifact_levels: (u16, u16) = equipment_rules.artifact_levels, |row| row.0;
    aura_counters: (u16, u8) = realm.aura_turn_counters, |row| row.0;
    aura_visited: (u16, u32) = site_modifiers.aura_visited, |row| row.0;
    tapped_auras: u16 = realm.tapped_auras, |id| *id;
    orbs_copied: (u16, u16) = orbs_copied, |row| row.0, used |row| &mut row.1;
    busts: (u16, CardId) = borrowed_abilities.busts, |row| row.0;
    goblets: (u16, i16) = equipment_rules.stored_sacrifice_power, |row| row.0;
    flame_stops: (u16, u8, u32) = collection_access.flame_stops, |row| row.0;
    souls: super::permanent_actions::Soul = permanent_actions.souls, |soul| soul.artifact;
    grants: crate::abilities_layer::Grant = abilities_layer.grants, |grant| grant.unit, used |grant| &mut grant.turn;
    becomings: super::identity_control::Becoming = identity_control.becomings, |becoming| becoming.unit;
    puppets: super::identity_control::Puppet = identity_control.puppets, |puppet| puppet.victim;
    warps: super::warp::Effect = warps, |warp| warp.unit_id;
    mix_buffs: super::artifacts_avatars::MixBuff = mix_buffs, |buff| buff.unit_id;
    power_curses: super::witch::PowerCurse = witch_curses.power, |curse| curse.target;
    draws_on_attack: super::immediate_magic::DrawOnAttack = immediate_magic.draw_on_attack, |draw| draw.target;
    blades: super::borrowed_abilities::Blade = borrowed_abilities.blades, |blade| blade.unit, used |blade| &mut blade.turn;
    blazes: super::forced_travel::Blaze = forced_travel.blazing, |blaze| blaze.unit, used |blaze| &mut blaze.turn;
    bound: u16 = zone_choices.bound, |id| *id;
    dormant: crate::casting::Fixture = zone_choices.dormant, |sleeper| match *sleeper {
        crate::casting::Fixture::Artifact(id) => About::Card(id),
        crate::casting::Fixture::Site(site) => About::Site(site.entered_at),
    };
    cocooned: u16 = minion_flights.cocooned, |id| *id;
    encased: (u16, PlayerId) = equipment_rules.encased_units, |row| row.0;
    ice: (u16, u8) = minion_drags.ice, |row| row.0;
    frozen: (u16, Frozen) = minion_turn_choices.frozen, |&(_, thing)| match thing {
        Frozen::Unit(id) => About::Card(id),
        Frozen::Site(site) => About::Site(site.entered_at),
    };
    love_potions: (u16, u16, PlayerId, u16) = equipment_rules.control_until_bearer_leaves, |row| row.0;
    infiltrators: (u16, PlayerId, u16) = immediate_magic.control_while_stealthed, |row| row.0;
    heal_on_strike: (u16, PlayerId) = immediate_magic.heal_on_strike, |row| row.0;
    voidwalkers: u16 = special_actions.voidwalk_until_exit, |id| *id;
    castle_haunts: super::minion_conditions::SummoningSite = minion_conditions.castle_haunt_sites, |home| home.unit_id;
    hollow_ones: u16 = minion_conditions.hollow_one_enabled, |id| *id;
    gnarled: u16 = minion_conditions.gnarled_untapped_this_turn, |id| *id;
    road_to_perdition: (u16, i16) = site_triggers.road_to_perdition_mods, |row| row.0;
    demons: u16 = minion_triggers.demons, |id| *id;
    monuments: u16 = minion_drags.monuments, |id| *id;
    companions: (u16, u16) = minion_drags.companions, |row| row.0;
    quests: (u16, u8, u32) = minion_drags.quests, |row| row.0;
    sinterfee: super::minion_entry::SiteBinding = minion_entry.sinterfee, |row| row.source;
    // The Ghoul is protected and the Angel banished, so these rows are about them.
    damion_ghouls: (u16, u16) = minion_entry.damion_ghouls, |row| row.1;
    angels: (u16, u16) = genesis_zones.angels, |row| row.1;
    lingering: (u16, CardId) = minion_drags.lingering, |row| row.0;
    returned: u16 = minion_drags.returned, |id| *id;
    escaping: u16 = permanent_actions.escaping, |id| *id;
    blunderbore: u16 = minion_conditions.blunderbore_banish, |id| *id;
    altars: (u8, u32) = permanent_actions.altars_used, |row| About::Site(row.1);
    bellies: (u16, i16) = minion_turn_choices.bellies, |row| row.0;
    eaten: (u16, u8) = borrowed_abilities.eaten, |row| row.0;
    spent_aims: u16 = minion_entry.spent_aims, |id| *id;
    spent_settlers: u16 = genesis_zones.settlers_spent, |id| *id;
    movers: u16 = minion_turn_choices.movers_used, |id| *id;
    throws: (u16, u16) = minion_drags.throws, |row| row.0, used |row| &mut row.1;
    snails: (u16, u16) = identity_control.snail_used, |row| row.0, used |row| &mut row.1;
    dragonlords: (u16, u16) = borrowed_abilities.dragonlord_used, |row| row.0, used |row| &mut row.1;
    liars: (u16, u16) = borrowed_abilities.lies_used, |row| row.0, used |row| &mut row.1;
    staff_casts: (u16, u16) = equipment_rules.bearer_magic_casts, |row| row.0;
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use crate::cards::CardType;
    use crate::generated_cards::CARDS;
    use crate::prelude::*;
    use crate::state::GameState;
    use serde_json::Value;
    use std::collections::{BTreeMap, BTreeSet};

    /// Tables whose rows aren't about a card in the realm, so a card's return leaves them alone.
    const ABOUT_SOMETHING_ELSE: [&str; 31] = [
        // What a player did or has.
        ".air_thresholds_cast_this_turn", ".cemetery_copy_used_turn", ".drawn_this_turn",
        ".equipment_rules.avatar_of_fire_turn", ".harbinger_used_turn", ".immediate_magic.prevention_per_ally",
        ".permanent_actions.summoned", ".prohibited_spells", ".site_modifiers.gained_affinity",
        ".site_modifiers.spells_drawn_this_turn", ".skipped_turns", ".templar_discount_used_turn",
        ".witch_curses.active_tax", ".witch_curses.pending_tax", ".cast_costs.blood_mana",
        ".immediate_magic.empowerment", ".immediate_magic.strike_doublings", ".minion_entry.tax_active",
        ".minion_entry.tax_pending", ".site_modifiers.max_cast_power",
        // What holds at a location.
        ".destination_cast_grants", ".minion_conditions.silencing_snow",
        ".court_disables", ".nearby_protection", ".site_modifiers.areas", ".site_spellcasters",
        // Cards in no zone of the realm.
        ".pith_spells", ".private_spells",
        // What has happened, and what is still to resolve.
        ".minion_drags.deaths", ".site_triggers.stepped_out_of", ".zone_choices.starts",
    ];

    fn first_number(row: &Value) -> Option<u64> {
        match row {
            Value::Number(number) => number.as_u64(),
            Value::Array(items) => items.first().and_then(first_number),
            Value::Object(fields) => ["unit", "unit_id", "artifact", "victim", "target", "source"].iter()
                .find_map(|name| fields.get(*name)).or_else(|| fields.values().next()).and_then(first_number),
            _ => None,
        }
    }

    /// The rows of every table that start with one of these cards.
    fn rows(path: &str, value: &Value, ids: &BTreeSet<u64>, out: &mut BTreeMap<String, BTreeSet<String>>) {
        match value {
            Value::Object(fields) => for (name, field) in fields {
                rows(&format!("{path}.{name}"), field, ids, out);
            },
            Value::Array(items) => for item in items.iter().filter(|item| first_number(item).is_some_and(|id| ids.contains(&id))) {
                out.entry(path.to_owned()).or_default().insert(item.to_string());
            },
            _ => {}
        }
    }

    fn remembered(state: &GameState, ids: &BTreeSet<u64>) -> BTreeMap<String, BTreeSet<String>> {
        let Value::Object(mut state) = serde_json::to_value(state).unwrap() else { unreachable!() };
        for part in ["archive", "units", "artifacts", "auras", "animated_artifacts", "sites", "players"] {
            state.remove(part);
        }
        let mut out = BTreeMap::new();
        rows("", &Value::Object(state), ids, &mut out);
        out.retain(|table, _| !ABOUT_SOMETHING_ELSE.contains(&table.as_str()));
        // These name the watching Idols and the Legion, which can freeze a later minion too.
        out.remove(".permanent_actions.tapped");
        out.remove(".minion_turn_choices.frozen");
        out
    }

    fn archive(state: &GameState) -> Value {
        serde_json::to_value(&state.archive).unwrap()
    }

    /// Each card in the realm. A Mimic takes the place of an artifact but is another card.
    fn cards(state: &GameState) -> BTreeSet<(u64, &'static str)> {
        state.units.iter().map(|unit| (unit.id, unit.physical_card()))
            .chain(state.artifacts.iter().map(|artifact| (artifact.id, state.artifact_physical_card(artifact))))
            .chain(state.auras.iter().map(|aura| (aura.id, aura.copied_from.unwrap_or(aura.card))))
            .map(|(id, card)| (u64::from(id), card.def().name)).collect()
    }

    #[test]
    fn a_card_that_returns_to_an_earlier_state_remembers_what_it_did_then() {
        let games = std::env::var("GAMES").map_or(40, |games| games.parse().unwrap());
        for seed in 1..=games {
            let mut dice = u64::from(seed);
            let mut roll = move |sides: usize| {
                dice = dice.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
                (dice >> 33) as usize % sides
            };
            let mut deck = || {
                let mut draw = |count: usize, keep: fn(CardType) -> bool| -> Vec<&'static str> {
                    let mut pool: Vec<_> = CARDS.iter().filter(|card| !card.is_token && keep(card.card_type)).collect();
                    (0..count).map(|_| pool.swap_remove(roll(pool.len())).name).collect()
                };
                let avatar = draw(1, |kind| kind == CardType::Avatar)[0];
                let spells = draw(60, |kind| !matches!(kind, CardType::Avatar | CardType::Site));
                let sites = draw(30, |kind| kind == CardType::Site);
                let deck = spells.into_iter().fold(DeckSpec::new(avatar).unwrap(), |deck, name| deck.spellbook(1, name).unwrap());
                sites.into_iter().fold(deck, |deck, name| deck.atlas(1, name).unwrap())
            };
            let Ok(mut game) = GameConfig::new([deck(), deck()]).seed(seed).deal() else { continue };
            let mut recorded: Option<GameState> = None;
            for _ in 0..1_500 {
                if game.phase == Phase::Over {
                    break;
                }
                if !game.has_pending_response() && roll(30) == 0 {
                    // Kairos may have archived the realm again since.
                    if let Some(then) = recorded.take().filter(|then| archive(then) == archive(&game)) {
                        let mut state = GameState::clone(&game);
                        // The same turn number, so that what was used then is still used now.
                        state.turn = then.turn;
                        crate::archive::restore(&mut state, 0, false);
                        let back: BTreeSet<u64> = cards(&then).intersection(&cards(&state)).map(|(id, _)| *id).collect();
                        let (then, now) = (remembered(&then, &back), remembered(&state, &back));
                        for table in then.keys().chain(now.keys()).collect::<BTreeSet<_>>() {
                            assert_eq!(then.get(table), now.get(table), "game {seed}: {table}");
                        }
                    }
                    crate::archive::capture(&mut game);
                    recorded = Some(GameState::clone(&game));
                }
                let (player, offered) = {
                    let decision = game.pending_decisions().next().unwrap();
                    (decision.player(), decision.actions().to_vec())
                };
                let action = offered[roll(offered.len())];
                game.apply(player, action).unwrap();
            }
        }
    }
}
