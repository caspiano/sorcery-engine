use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{HookKind, NoopRegistry, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

const KEEP: Action = Action::ChooseBottom { bottom: false };
const BOTTOM: Action = Action::ChooseBottom { bottom: true };
const DECLINE: Action = Action::ChooseSquare { sq: None };

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(avatar: &str) -> GameState {
    let decks = [avatar, "Avatar of Air"].map(|avatar| DeckSpec {
        avatar: card(avatar),
        spellbook: Vec::new(),
        atlas: Vec::new(),
        collection: Vec::new(),
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Spire"), 0, sq as u8));
    }
    state
}

fn act(state: &mut GameState, player: u8, action: Action) -> Vec<TraceHit> {
    let mut hits = vec![];
    apply_action_with::<true, _>(state, player, action, &NoopRegistry, &mut hits).unwrap();
    hits
}

fn effects(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &NoopRegistry)
}

#[test]
fn all_seasonal_rivers_privately_look_then_return_to_pathfinders_movement() {
    let spells = [card("Research"), card("Zap!")];
    for river in [
        "Autumn River",
        "Spring River",
        "Summer River",
        "Winter River",
    ] {
        let mut state = realm("Pathfinder");
        let start = state.avatar_of(0).unwrap().sq;
        let sq = start + 5;
        state.sites[usize::from(sq)] = None;
        state.players[0].atlas.push(card(river));
        state.players[0].spellbook.extend(spells);
        let play = Action::AvatarPlayAtlasSite { sq };
        let mut empty = state.clone();
        empty.players[0].spellbook.clear();
        act(&mut empty, 0, play);
        assert_eq!(empty.avatar_of(0).unwrap().sq, sq);
        assert_eq!(empty.phase, Phase::Main);
        assert!(!empty.has_pending_response());
        let hits = act(&mut state, 0, play);
        assert!(
            hits.iter()
                .any(|hit| hit.card == card(river) && hit.hook_kind == HookKind::Genesis)
        );
        assert_eq!(effects(&state, 0), [KEEP, BOTTOM]);
        assert_eq!(state.avatar_of(0).unwrap().sq, start);
        assert!(effects(&state, 1).is_empty());
        let viewer =
            |player: u8| observe_for_policy(&state, player.try_into().unwrap(), &NoopRegistry);
        assert_eq!(viewer(0).visible_choices, [KEEP, BOTTOM]);
        assert_eq!(viewer(0).known_spellbook.unwrap().top, Some(spells[1]));
        assert!(viewer(1).visible_choices.is_empty());
        assert_eq!(viewer(1).known_spellbook, None);
        assert!(
            apply_action_with::<true, _>(&mut state, 1, KEEP, &NoopRegistry, &mut vec![])
                .is_err()
        );

        let mut keep = state.clone();
        act(&mut keep, 0, KEEP);
        assert_eq!(keep.players[0].spellbook.as_slice(), spells);
        assert_eq!(keep.avatar_of(0).unwrap().sq, sq);
        assert!(!keep.has_pending_response());

        act(&mut state, 0, BOTTOM);
        assert_eq!(
            state.players[0].spellbook.as_slice(),
            [spells[1], spells[0]]
        );
        assert_eq!(state.avatar_of(0).unwrap().sq, sq);
        assert!(!state.has_pending_response());
        assert!(state.players[0].hand.is_empty());
    }
}

#[test]
fn fenvale_chooses_an_enemy_river_on_resolution_and_its_spell_sees_the_updated_deck() {
    let spells = [card("Research"), card("Zap!")];
    let mut state = realm("Avatar of Air");
    let muse = summon_token_at(&mut state, "Fenvale Muse", 0, 7, Region::Surface).unwrap();
    state.sites[8] = Some(Site::played(card("Winter River"), 1, 8));
    state.sites[13] = Some(Site::played(card("Summer River"), 1, 13));
    state.sites[13].as_mut().unwrap().ward = true;
    state.sites[19] = Some(Site::played(card("Spring River"), 0, 19));
    state.players[0].spellbook.extend(spells);
    state.players[1].spellbook.push(card("Shield Maidens"));
    state.players[0].hand.push(card("Apprentice Wizard"));
    let cast = Action::CastMinionWithCaster {
        hand_idx: 0,
        caster_id: muse,
        sq: 11,
        region: Region::Surface,
    };
    assert!(effects(&state, 0).contains(&cast));
    act(&mut state, 0, cast);
    let winter = Action::ChooseSquare { sq: Some(8) };
    let summer = Action::ChooseSquare { sq: Some(13) };
    assert_eq!(effects(&state, 0), [winter, summer, DECLINE]);
    assert!(state.players[0].hand.is_empty());
    assert!(
        state
            .units
            .iter()
            .all(|unit| unit.card != card("Apprentice Wizard"))
    );
    let mut refuse = state.clone();
    act(&mut refuse, 0, DECLINE);
    assert_eq!(refuse.players[0].hand.as_slice(), &[spells[1]]);

    let hits = act(&mut state, 0, summer);
    assert!(
        hits.iter()
            .any(|hit| hit.card == card("Summer River") && hit.controller == 0)
    );
    assert_eq!(effects(&state, 0), [KEEP, BOTTOM]);
    assert!(effects(&state, 1).is_empty());
    assert_eq!(
        state.players[1].spellbook.as_slice(),
        [card("Shield Maidens")]
    );
    assert!(state.sites[13].unwrap().ward);
    assert_eq!(state.sites[13].unwrap().controller, 1);
    act(&mut state, 0, BOTTOM);
    assert_eq!(state.players[0].hand.as_slice(), &[spells[0]]);
    assert_eq!(state.players[0].spellbook.as_slice(), [spells[1]]);
    assert!(!state.has_pending_response());
}

#[test]
fn a_muse_removed_by_a_higher_priority_cast_trigger_never_chooses_a_river() {
    let mut state = realm("Avatar of Air");
    let muse = summon_token_at(&mut state, "Fenvale Muse", 0, 7, Region::Surface).unwrap();
    let sturmgeist = summon_token_at(&mut state, "Sturmgeist", 1, 6, Region::Surface).unwrap();
    let victim = summon_token_at(&mut state, "Bosk Troll", 1, 8, Region::Surface).unwrap();
    state.sites[12] = Some(Site::played(card("Winter River"), 1, 12));
    state.players[0].spellbook.push(card("Research"));
    state.players[0].hand.push(card("Zap!"));
    let hits = act(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: muse,
            target_sq: Some(8),
            target_unit: Some(victim),
        },
    );
    assert_eq!(state.units[state.unit_index(sturmgeist).unwrap()].sq, 7);
    assert!(state.unit_index(muse).is_none());
    assert!(hits.iter().all(|hit| hit.card != card("Winter River")));
    assert!(!effects(&state, 0).contains(&DECLINE));
    assert_eq!(state.players[0].spellbook.as_slice(), [card("Research")]);
    assert!(!state.has_pending_response());
}
