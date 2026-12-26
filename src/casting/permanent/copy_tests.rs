use super::{offer_permanent_copy, quote_permanent_copy};
use crate::cards::{CardId, card_by_name};
use crate::effects::{EffectCtx, HookFn, NoopRegistry, ScriptRegistry, summon_token_at};
use crate::engine::{
    Action, CastTarget, DeckSpec, apply_action_with, create_game_in_format,
};
use crate::grid::{Loc, NUM_SQUARES, Region};
use crate::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Avatar of Air"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..NUM_SQUARES as u8 {
        state.sites[usize::from(sq)] = Some(Site::played(card("Pond"), u8::from(sq == 9), sq));
    }
    state.record_mana_spent(0, state.available_mana(0));
    state
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

#[test]
fn copied_permanents_ignore_cast_prices_and_threshold_but_use_ordinary_placement() {
    let mut state = realm();
    let caster = state.players[0].avatar_unit_id;
    let minion = card("Bosk Troll");
    let aura = card("Drought");
    let artifact = card("Plate of the Whale");
    assert!(!state.thresholds_of(0).meets(minion.def().thresholds));
    assert!(!state.thresholds_of(0).meets(aura.def().thresholds));
    assert_eq!(state.available_mana(0), 0);

    for (spell, bad_target, good_target) in [
        (
            minion,
            CastTarget::minion(surface(9)),
            CastTarget::minion(surface(6)),
        ),
        (
            aura,
            CastTarget::Aura { anchor_sq: 19 },
            CastTarget::Aura { anchor_sq: 7 },
        ),
        (
            artifact,
            CastTarget::Artifact(surface(9)),
            CastTarget::CarriedArtifact { unit_id: caster },
        ),
    ] {
        let mut offers = vec![];
        offer_permanent_copy(&state, 0, spell, caster, |origin, target| {
            offers.push((origin, target))
        });
        assert!(offers.contains(&(None, good_target)));
        assert!(!offers.contains(&(None, bad_target)));
        assert!(quote_permanent_copy(&state, 0, spell, caster, None, bad_target).is_err());
        let plan = quote_permanent_copy(&state, 0, spell, caster, None, good_target).unwrap();
        plan.cast::<true, _>(&mut state, &NoopRegistry, &mut vec![]);
        assert_eq!(state.available_mana(0), 0);
    }
    let unit = state.units.iter().find(|unit| unit.card == minion).unwrap();
    assert_eq!(unit.sq, 6);
    assert!(state.unit_is_token(unit));
    let aura = state.auras.iter().find(|row| row.card == aura).unwrap();
    assert!(state.aura_is_token(aura));
    let artifact = state
        .artifacts
        .iter()
        .find(|row| row.card == artifact)
        .unwrap();
    assert_eq!(artifact.carried_by, Some(caster));
    assert!(state.artifact_is_token(artifact));
    assert!(
        state
            .players
            .iter()
            .all(|player| player.hand.is_empty() && player.cemetery.is_empty())
    );
}

struct SpawnOnDeath;

impl ScriptRegistry for SpawnOnDeath {
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        fn spawn(state: &mut GameState, ctx: &EffectCtx) {
            summon_token_at(state, "Field Laborers", ctx.controller, ctx.sq, ctx.region).unwrap();
        }
        (card.def().name == "Field Laborers").then_some(spawn)
    }
}

fn attach_ring(state: &mut GameState) -> u16 {
    let caster = *state.avatar_of(0).unwrap();
    let ring_id = state.alloc_id();
    state.artifacts.push(Artifact {
        id: ring_id,
        card: card("Ring of Morrigan"),
        sq: caster.sq,
        region: caster.region,
        carried_by: Some(caster.id),
        owner: 0,
        controller: 0,
        tapped: false,
        facing: 0,
    });
    caster.id
}

#[test]
fn a_copied_aura_waits_for_ring_and_retains_token_identity_after_a_nested_spawn() {
    let mut state = realm();
    let caster = attach_ring(&mut state);
    let victim = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let victim_slot = state.unit_index(victim).unwrap();
    state.units[victim_slot].damage = 1;
    let aura = card("Drought");
    let at_quote = state.next_id;
    quote_permanent_copy(
        &state,
        0,
        aura,
        caster,
        None,
        CastTarget::Aura { anchor_sq: 6 },
    )
    .unwrap()
    .cast::<true, _>(&mut state, &SpawnOnDeath, &mut vec![]);
    assert!(state.auras.is_empty());
    assert!(state.has_pending_response());
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::ChooseTarget {
            target_id: Some(victim),
        },
        &SpawnOnDeath,
        &mut vec![],
    )
    .unwrap();
    assert!(state.unit_index(victim).is_none());
    assert!(state.unit_index(at_quote).is_some());
    let row = state.auras.iter().find(|row| row.card == aura).unwrap();
    assert_eq!(row.id, at_quote + 1);
    assert!(state.aura_is_token(row));
    assert!(state.players[0].cemetery.is_empty());
}

#[test]
fn mock_court_charges_for_the_summoning_of_a_free_copy() {
    for can_pay in [false, true] {
        let mut state = realm();
        state.sites[9] = Some(Site::played(card("Mock Court"), 1, 9));
        if can_pay {
            state.players[0].mana_spent -= 1;
        }
        let caster = state.players[0].avatar_unit_id;
        quote_permanent_copy(
            &state,
            0,
            card("Bosk Troll"),
            caster,
            None,
            CastTarget::minion(surface(6)),
        )
        .unwrap()
        .cast::<true, _>(&mut state, &NoopRegistry, &mut vec![]);
        assert_eq!(
            state
                .units
                .iter()
                .any(|unit| unit.card == card("Bosk Troll")),
            can_pay
        );
        assert_eq!(state.available_mana(0), 0);
        assert!(state.players[0].banished.is_empty());
    }
}

#[test]
fn a_copied_artifact_does_not_enter_or_reach_the_cemetery_if_its_bearer_dies() {
    let mut state = realm();
    let caster = attach_ring(&mut state);
    let bearer = summon_token_at(&mut state, "Field Laborers", 0, 3, Region::Surface).unwrap();
    let index = state.unit_index(bearer).unwrap();
    state.units[index].damage = 1;
    let copy = card("Plate of the Whale");
    quote_permanent_copy(
        &state,
        0,
        copy,
        caster,
        None,
        CastTarget::CarriedArtifact { unit_id: bearer },
    )
    .unwrap()
    .cast::<true, _>(&mut state, &NoopRegistry, &mut vec![]);
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::ChooseTarget {
            target_id: Some(bearer),
        },
        &NoopRegistry,
        &mut vec![],
    )
    .unwrap();
    assert!(state.unit_index(bearer).is_none());
    assert!(state.artifacts.iter().all(|row| row.card != copy));
    assert!(
        state
            .players
            .iter()
            .all(|seat| !seat.cemetery.contains(&copy))
    );
    assert!(!state.has_pending_response());
}
