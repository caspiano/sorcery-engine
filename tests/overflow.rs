#![cfg(feature = "ecs-replay")]

use sorcery_engine::engine::Placement;
use sorcery_engine::engine::CastTarget;
use sorcery_engine::engine::CastSource;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::ecs::snapshot::{attempt_for_parity, capture};
use sorcery_engine::effects::{HookFn, ScriptRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, create_game_in_format, draw_spellbook,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

struct WaterGenesis;
impl ScriptRegistry for WaterGenesis {
    fn genesis(&self, source: CardId) -> Option<HookFn> {
        (source == card("Deep Sea")).then_some(|state, ctx| {
            assert!(!state.players[0].cemetery.contains(&card("Overflow")));
            draw_spellbook(state, ctx.controller, 1);
        })
    }
}

fn realm(atlas_top: Option<&str>) -> GameState {
    let deck = || DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        17,
        0,
        GameFormat::Constructed,
    );
    state.turn = 3;
    state.phase = Phase::Main;
    for sq in [1, 2, 7] {
        state.sites[sq] = Some(Site::played(card("Deep Sea"), 0, sq as u8));
    }
    let caster = state.unit_index(state.players[0].avatar_unit_id).unwrap();
    state.units[caster].tapped = true;
    state.players[0]
        .hand
        .extend([card("Overflow"), card("Valley")]);
    state.players[0].atlas.extend(atlas_top.map(card));
    state
}

fn cast(state: &GameState) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    }
}

fn place(hand_idx: usize, sq: u8) -> Action {
    Action::ChoosePlacement { placement: Some(Placement::Hand { hand_idx, sq }) }
}

fn tap(unit_id: u16) -> Action {
    Action::ChooseUnit { unit_id }
}

#[test]
fn overflow_waits_for_chains_before_site_play_and_its_genesis() {
    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm(Some("Deep Sea"));
        state.players[0].spellbook.push(card("Zap!"));
        let strongest = [1, 2, 7]
            .map(|sq| summon_token_at(&mut state, "Bosk Troll", 0, sq, Region::Surface).unwrap());
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card("Chains of Prometheus"),
            owner: 1,
            controller: 1,
            sq: 7,
            region: Region::Surface,
            carried_by: None,
            tapped: false,
            facing: 0,
        });

        let spell = cast(&state);
        let mana = state.available_mana(0);
        assert!(expand_actions_with(&state, 0, &WaterGenesis).contains(&spell));
        let draw = attempt_for_parity(&mut state, 0, 0, spell, &WaterGenesis);
        assert_eq!(state.available_mana(0), mana - 3);
        assert_eq!(
            state.players[0].hand.as_slice(),
            &[card("Valley"), card("Deep Sea")]
        );
        assert!(state.players[0].cemetery.is_empty());
        assert_eq!(
            expand_actions_with(&state, 0, &WaterGenesis),
            strongest.map(tap)
        );
        assert!(state.sites[3].is_none());

        let after_draw = attempt_for_parity(&mut state, 1, 0, tap(strongest[0]), &WaterGenesis);
        assert_eq!(after_draw["boundary"], "waiting");
        let decline = Action::ChoosePlacement { placement: None };
        let offers: Vec<_> = (0..20)
            .filter(|sq| state.legal_site_mask(0) & (1 << sq) != 0)
            .map(|sq| place(1, sq))
            .chain([decline])
            .collect();
        assert_eq!(expand_actions_with(&state, 0, &WaterGenesis), offers);
        let view = observe_for_policy(&state, 0u8.try_into().unwrap(), &WaterGenesis);
        assert_eq!(view.visible_choices, offers);
        let other_view = observe_for_policy(&state, 1u8.try_into().unwrap(), &WaterGenesis);
        assert!(other_view.visible_choices.is_empty());
        let mut hidden = state.clone();
        hidden.players[0].hand[1] = card("Thin Ice");
        assert_eq!(
            other_view,
            observe_for_policy(&hidden, 1u8.try_into().unwrap(), &WaterGenesis)
        );

        let waiting = capture(&state);
        for (player, action) in [(1, place(1, 3)), (0, place(0, 3)), (0, place(1, 2))] {
            let refused = attempt_for_parity(&mut state, 2, player, action, &WaterGenesis);
            assert_eq!(refused["result"]["variant"], "Refused");
            assert_eq!(capture(&state), waiting);
        }

        let mut declined = state.clone();
        let skip = attempt_for_parity(&mut declined, 2, 0, decline, &WaterGenesis);
        assert_eq!(skip["boundary"], "action");
        assert_eq!(declined.players[0].cemetery.as_slice(), &[card("Overflow")]);
        assert_eq!(declined.players[0].spellbook.len(), 1);

        let mut decked_out = state.clone();
        decked_out.players[0].spellbook.clear();
        let terminal = attempt_for_parity(&mut decked_out, 2, 0, place(1, 3), &WaterGenesis);
        assert_eq!(terminal["boundary"], "terminal");
        assert!(!decked_out.has_pending_response());
        assert_eq!(
            decked_out.players[0].cemetery.as_slice(),
            &[card("Overflow")]
        );

        let genesis = attempt_for_parity(&mut state, 2, 0, place(1, 3), &WaterGenesis);
        assert_eq!(genesis["boundary"], "waiting");
        assert!(state.avatar_of(0).unwrap().tapped);
        assert_eq!(state.sites[3].unwrap().card, card("Deep Sea"));
        assert_eq!(
            state.players[0].hand.as_slice(),
            &[card("Valley"), card("Zap!")]
        );
        assert!(state.players[0].cemetery.is_empty());
        assert_eq!(
            expand_actions_with(&state, 0, &WaterGenesis),
            [tap(strongest[1]), tap(strongest[2])]
        );
        let finish = attempt_for_parity(&mut state, 3, 0, tap(strongest[2]), &WaterGenesis);
        assert_eq!(finish["boundary"], "action");
        assert_eq!(state.players[0].cemetery.as_slice(), &[card("Overflow")]);
        let settled = capture(&state);
        let stale = attempt_for_parity(&mut state, 4, 0, place(1, 3), &WaterGenesis);
        assert_eq!(stale["result"]["variant"], "Refused");
        assert_eq!(capture(&state), settled);

        [draw, after_draw, skip, terminal, genesis, finish, stale]
    });
    assert_eq!(first, replay);

}

#[test]
fn overflow_finishes_without_a_choice_if_the_draw_ends_the_game_or_no_site_is_legal() {
    for (top, boundary) in [(None, "terminal"), (Some("Valley"), "action")] {
        let mut state = realm(top);
        let spell = cast(&state);
        let result = attempt_for_parity(&mut state, 0, 0, spell, &WaterGenesis);
        assert_eq!(result["boundary"], boundary);
        assert_eq!(state.players[0].cemetery.as_slice(), &[card("Overflow")]);
        assert!(!state.has_pending_response());
    }
}

#[test]
fn stolen_overflow_can_play_an_older_water_site_and_returns_to_its_owner() {
    let mut state = realm(Some("Valley"));
    state.sites[6] = Some(Site::played(card("Spire"), 0, 6));
    state.gain_mana(0, 1);
    state.players[0].hand[0] = card("Pith Imp");
    state.players[0].hand[1] = card("Stream");
    state.players[1].hand.push(card("Overflow"));
    let deploy = Action::CastMinion {
        hand_idx: 0,
        sq: 2,
        region: Region::Surface,
    };
    let entered = attempt_for_parity(&mut state, 0, 0, deploy, &WaterGenesis);
    assert_eq!(entered["boundary"], "action");
    let imp = state
        .units
        .iter_mut()
        .find(|unit| unit.card == card("Pith Imp"))
        .unwrap();
    imp.extra_keywords.0 |= sorcery_engine::cards::Keywords::SPELLCASTER;
    let spell = Action::CastSpell { source: CastSource::Stolen(0), caster_id: imp.id, target: CastTarget::Magic { target_sq: None, target_unit: None } };
    assert!(expand_actions_with(&state, 0, &WaterGenesis).contains(&spell));
    let choice = attempt_for_parity(&mut state, 1, 0, spell, &WaterGenesis);
    assert_eq!(choice["boundary"], "waiting");
    assert!(state.players[1].cemetery.is_empty());
    assert_eq!(
        state.players[0].hand.as_slice(),
        &[card("Stream"), card("Valley")]
    );
    let finish = attempt_for_parity(&mut state, 2, 0, place(0, 3), &WaterGenesis);
    assert_eq!(finish["boundary"], "action");
    assert_eq!(state.sites[3].unwrap().card, card("Stream"));
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Overflow")]);
    assert!(state.players[0].cemetery.is_empty());
}
