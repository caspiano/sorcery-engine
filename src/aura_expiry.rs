//! Optional hand summons on aura expiry. Bind the landing before resolving entry effects.

use crate::engine::Placement;
use crate::ecs::{
    access::{AccessPayload, AccessPrompt},
    geometry::{self, Footprint},
};
use crate::effects::{ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply};
use crate::grid::{Loc, Region, bit};
use crate::ongoing::{Area, Selector};
use crate::state::{Aura, GameState, PlayerId};
use crate::summon::{EffectEntries, EffectEntry, EntrySource};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Program {
    candidates: Selector,
    region: Region,
    strike: Option<Selector>,
}

pub(crate) const fn may_summon_from_hand(candidates: Selector, region: Region) -> Program {
    assert!(
        candidates.minions
            && !candidates.other
            && !candidates.allied
            && matches!(candidates.area, Area::Realm),
        "hand filter requires printed minions"
    );
    Program {
        candidates,
        region,
        strike: None,
    }
}

impl Program {
    pub(crate) const fn then_strike_at_landing(mut self, targets: Selector) -> Self {
        assert!(self.strike.is_none(), "duplicate landing effect");
        self.strike = Some(targets);
        self
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Landing {
    program: &'static Program,
    aura: u16,
    player: PlayerId,
    affected: u32,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum Choice {
    Summon(Landing),
    Strike {
        landing: Landing,
        striker: u16,
        sites: u32,
    },
}

impl AccessPayload for Choice {
    fn source(self, state: &GameState) -> Option<crate::cards::CardId> {
        let (Self::Summon(landing) | Self::Strike { landing, .. }) = self;
        state.auras.iter().find(|a| a.id == landing.aura).map(|a| a.card)
    }

    fn player(self) -> PlayerId {
        match self {
            Self::Summon(landing) | Self::Strike { landing, .. } => landing.player,
        }
    }

    fn actions(self, state: &GameState, _: PlayerId, mut offer: impl FnMut(Action)) {
        match self {
            Self::Summon(landing) => {
                landing.summon_choices(state, &mut offer);
                offer(Action::ChoosePlacement { placement: None });
            }
            Self::Strike { sites, .. } => {
                for sq in geometry::squares(sites) {
                    offer(Action::ChooseSquare { sq: Some(sq) });
                }
            }
        }
    }
}

pub(crate) fn start(
    state: &mut GameState,
    aura: Aura,
    player: PlayerId,
    program: &'static Program,
) {
    let landing = Landing {
        program,
        aura: aura.id,
        player,
        affected: aura.sq_mask,
    };
    let mut can_summon = false;
    landing.summon_choices(state, |_| can_summon = true);
    if can_summon {
        state.aura_expiry = Some(AccessPrompt::new(state, Choice::Summon(landing)));
    } else {
        crate::turn::aura::remove(state, aura.id);
    }
}

impl Landing {
    fn summon_choices(self, state: &GameState, mut offer: impl FnMut(Action)) {
        let terrain = state.terrain_masks();
        let region = self.program.region;
        let sites = terrain.locations(region);
        let affected = self.affected & sites;
        for (hand_idx, &card) in state.players[usize::from(self.player)]
            .hand
            .iter()
            .enumerate()
        {
            if !self.program.candidates.accepts_printed(card) || card.def().is_token {
                continue;
            }
            let anchors = crate::casting::minion::effect_locations(state, self.player, card, &terrain)
                [region as usize]
                & sites;
            let footprint = Footprint::for_entry(card);
            for anchor_sq in geometry::squares(anchors) {
                if geometry::square_mask(footprint, anchor_sq) & affected == 0 {
                    continue;
                }
                let dest = Loc {
                    sq: anchor_sq,
                    region,
                };
                if crate::summon::MinionEntry::prepare(state, card, self.player, self.player, dest)
                    .is_ok()
                {
                    offer(Action::ChoosePlacement { placement: Some(Placement::Hand { hand_idx, sq: anchor_sq }) });
                }
            }
        }
    }

    pub(crate) fn after_entry<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        striker: Option<u16>,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let (Some(striker), Some(_)) = (striker, self.program.strike) else {
            crate::turn::aura::remove(state, self.aura);
            return;
        };
        let valid = state.terrain_masks().locations(self.program.region);
        let sites = state.unit_index(striker).map_or(0, |index| {
            let unit = &state.units[index];
            geometry::locations(state, unit)
                .filter(|at| at.region == self.program.region)
                .fold(0, |mask, at| mask | bit(at.sq))
                & self.affected
                & valid
        });
        match sites.count_ones() {
            0 => crate::turn::aura::remove(state, self.aura),
            1 => self.strike::<TRACE, R>(
                state,
                striker,
                sites.trailing_zeros() as u8,
                registry,
                trace,
            ),
            _ => {
                state.aura_expiry = Some(AccessPrompt::new(
                    state,
                    Choice::Strike {
                        landing: self,
                        striker,
                        sites,
                    },
                ))
            }
        }
    }

    pub(crate) fn bind_landing(self, state: &GameState, striker: u16) -> Self {
        let unit = &state.units[state.unit_index(striker).expect("new entrant")];
        Self {
            affected: self.affected & geometry::occupied_squares(unit),
            ..self
        }
    }

    fn strike<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        striker: u16,
        sq: u8,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let at = Loc {
            sq,
            region: self.program.region,
        };
        let selector = self.program.strike.expect("validated landing strike");
        let source = &state.units[state.unit_index(striker).expect("present entrant")];
        let targets: smallvec::SmallVec<[u16; 4]> = state
            .units
            .iter()
            .filter(|unit| {
                geometry::occupies(state, unit, at) && selector.matches(state, source, unit)
            })
            .map(|unit| unit.id)
            .collect();
        crate::damage::scripted::start_strikes::<TRACE, R>(
            state, striker, targets, self.aura, registry, trace,
        );
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let choice = state
        .aura_expiry
        .as_ref()
        .expect("aura expiry pending")
        .payload();
    AccessPrompt::complete(
        &mut state.aura_expiry,
        player,
        action,
        "illegal aura expiry choice",
    )?;
    match (choice, action) {
        (
            Choice::Summon(landing),
            Action::ChoosePlacement { placement: Some(Placement::Hand { hand_idx, sq: anchor_sq }) },
        ) => {
            let card = state.players[usize::from(player)].remove_hand_card(hand_idx);
            let dest = Loc {
                sq: anchor_sq,
                region: landing.program.region,
            };
            let entry = EffectEntry::new(
                state,
                crate::summon::Origin::Hand,
                card,
                player,
                player,
                dest,
            );
            EffectEntries::new(EntrySource::AuraExpiry(landing), [entry])
                .resume::<TRACE, R>(state, registry, trace);
        }
        (Choice::Summon(landing), Action::ChoosePlacement { placement: None }) => {
            crate::turn::aura::remove(state, landing.aura);
        }
        (
            Choice::Strike {
                landing, striker, ..
            },
            Action::ChooseSquare { sq: Some(sq) },
        ) => {
            landing.strike::<TRACE, R>(state, striker, sq, registry, trace);
        }
        _ => unreachable!("validated aura expiry choice"),
    }
    Ok(())
}

pub(crate) fn cancel(state: &mut GameState) {
    state.aura_expiry = None;
    while let Some(id) = state.aura_turn_counters.iter().find_map(|&(id, count)| {
        let aura = state.auras.iter().find(|aura| {
            aura.id == id
                && matches!(
                    aura.card.aura_behavior(),
                    Some(crate::turn::aura::Behavior::OnExpiry(_))
                )
        })?;
        let duration = crate::generated_cards::aura_duration(aura.card)?;
        (count >= duration).then_some(id)
    }) {
        crate::turn::aura::remove(state, id);
    }
}

#[cfg(test)]
mod tests {
    use crate::ecs::world::Player;
    use super::*;
    use crate::cards::card_by_name;
    use crate::engine::{DeckSpec, create_game_with_first};
    use crate::ongoing::{
        minions,
        tribes::{Beast, Filter},
    };
    use crate::state::{Phase, Site};

    #[test]
    fn filtered_summon_can_finish_without_a_landing_strike() {
        const PROGRAM: Program =
            may_summon_from_hand(minions().filtered(Filter::Any(Beast)), Region::Surface);
        let card = |name| card_by_name(name).unwrap();
        let decks = [0, 1].map(|_| DeckSpec {
            avatar: card("Sorcerer"),
            spellbook: vec![],
            atlas: vec![],
            collection: vec![],
        });
        let mut state = create_game_with_first(decks, 42, 0);
        state.phase = Phase::Main;
        state.turn = 5;
        state.sites[2] = Some(Site::played(card("Valley"), 0, 2));
        state.players[0].hand = vec![card("Apprentice Wizard"), card("Polar Bears")];
        let aura = Aura {
            id: state.alloc_id(),
            card: card("Falling Star"),
            sq_mask: bit(2),
            controller: 0,
            owner: 0,
            entered_turn: 1,
            entered_at: 0,
            border: None,
            mesmerism: None,
            animation: None,
            copied_from: None,
        };
        state.auras.push(aura);
        let life = state.avatar_of(0).unwrap().life;
        start(&mut state, aura, 0, &PROGRAM);
        let summon = Action::ChoosePlacement { placement: Some(Placement::Hand { hand_idx: 1, sq: 2 }) };
        assert_eq!(
            state.actions(Player::P0),
            [
                summon,
                Action::ChoosePlacement { placement: None }
            ]
        );
        state.apply(Player::P0, summon).unwrap();
        assert_eq!(state.players[0].hand, [card("Apprentice Wizard")]);
        assert!(
            state
                .units
                .iter()
                .any(|u| u.card == card("Polar Bears") && u.sq == 2)
        );
        assert_eq!(state.avatar_of(0).unwrap().life, life);
        assert!(state.auras.is_empty());
        assert!(state.aura_expiry.is_none());
    }
}
