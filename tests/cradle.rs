use sorcery_engine::engine::TopCast;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckSpec, apply_action_without_hooks, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region, bit};
use sorcery_engine::state::{Aura, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> (GameState, u16, u16) {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in [6, 7, 8, 11, 12, 13] {
        let site = if sq == 6 { "Mountain Peaks" } else { "Pond" };
        state.sites[sq as usize] = Some(Site::played(card(site), 0, sq));
    }
    let caster = state.players[0].avatar_unit_id;
    let idx = state.unit_index(caster).unwrap();
    state.units[idx].sq = 7;
    state.units[idx].region = Region::Surface;
    let bearer = summon_token_at(&mut state, "Field Laborers", 0, 8, Region::Surface).unwrap();
    let cradle = state.next_id;
    state.players[0].hand.push(card("Cradle of Etherrum"));
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: bearer,
        },
    )
    .unwrap();
    (state, caster, cradle)
}

fn cast(cradle: u16, caster_id: u16, sq: u8) -> Action {
    Action::CastSpell {
        source: CastSource::SpellbookTop(TopCast::AtArtifact { artifact_id: cradle }),
        caster_id,
        target: CastTarget::minion(Loc {
            sq,
            region: Region::Surface,
        }),
    }
}

#[test]
fn cradle_looks_privately_at_the_current_top_even_during_start() {
    let (mut state, caster, cradle) = realm();
    let dragon = card("East-West Dragon");
    let spell = card("Zap!");
    state.players[0].spellbook.extend([dragon, spell]);
    state.phase = Phase::Start;
    let own = observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry);
    let opponent = observe_for_policy(&state, 1u8.try_into().unwrap(), &NoopRegistry);
    assert_eq!(own.known_spellbook.unwrap().top, Some(spell));
    assert!(opponent.known_spellbook.is_none());

    state.phase = Phase::Main;
    let action = cast(cradle, caster, 8);
    assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&action));
    let mana = state.available_mana(0);
    assert!(apply_action_without_hooks(&mut state, 0, action).is_err());
    assert_eq!(state.available_mana(0), mana);
    assert_eq!(state.players[0].spellbook.as_slice(), &[dragon, spell]);

    let mut other_top = state.clone();
    other_top.players[0].spellbook[1] = dragon;
    assert_eq!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &NoopRegistry),
        observe_for_policy(&other_top, 1u8.try_into().unwrap(), &NoopRegistry),
    );
    state.active_player = 1;
    assert!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry)
            .known_spellbook
            .is_none()
    );
}

#[test]
fn cradle_binds_the_dragon_to_its_location_and_pays_the_normal_caster_quote_less_one() {
    let (mut state, caster, cradle) = realm();
    let dragon = card("East-West Dragon");
    let next = card("Zap!");
    state.players[0].spellbook.extend([next, dragon]);
    state.players[0].hand.push(dragon);
    let action = cast(cradle, caster, 8);
    let wrong_site = cast(cradle, caster, 7);
    let occupant = state
        .artifacts
        .iter()
        .find(|a| a.id == cradle)
        .unwrap()
        .carried_by
        .unwrap();
    let noncaster = cast(cradle, occupant, 8);
    let offers = expand_actions_with(&state, 0, &NoopRegistry);
    assert!(offers.contains(&action));
    assert!(!offers.contains(&wrong_site) && !offers.contains(&noncaster));
    assert!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry)
            .visible_choices
            .contains(&action)
    );
    let mana = state.available_mana(0);
    assert_eq!(mana, 4);

    let mut no_threshold = state.clone();
    no_threshold.sites[6] = Some(Site::played(card("Pond"), 0, 6));
    assert!(!expand_actions_with(&no_threshold, 0, &NoopRegistry).contains(&action));
    assert!(apply_action_without_hooks(&mut no_threshold, 0, action).is_err());
    assert_eq!(
        no_threshold.players[0].spellbook.as_slice(),
        &[next, dragon]
    );

    let mut enemy_site = state.clone();
    enemy_site.sites[8].as_mut().unwrap().controller = 1;
    assert!(!expand_actions_with(&enemy_site, 0, &NoopRegistry).contains(&action));
    assert!(apply_action_without_hooks(&mut enemy_site, 0, action).is_err());
    let mut start = state.clone();
    start.phase = Phase::Start;
    assert!(!expand_actions_with(&start, 0, &NoopRegistry).contains(&action));
    assert!(apply_action_without_hooks(&mut start, 0, action).is_err());
    for choice in [wrong_site, noncaster] {
        assert!(apply_action_without_hooks(&mut state, 0, choice).is_err());
        assert_eq!(state.available_mana(0), mana);
        assert_eq!(state.players[0].spellbook.as_slice(), &[next, dragon]);
    }
    assert!(apply_action_without_hooks(&mut state, 1, action).is_err());
    apply_action_without_hooks(&mut state, 0, action).unwrap();
    assert_eq!(state.available_mana(0), 0);
    assert_eq!(state.players[0].spellbook.as_slice(), &[next]);
    assert_eq!(state.players[0].hand.as_slice(), &[dragon]);
    assert!(
        state
            .units
            .iter()
            .any(|u| u.card == dragon && u.sq == 8 && u.owner == 0)
    );
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry)
            .known_spellbook
            .unwrap()
            .top,
        Some(next)
    );
    assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&action));
}

#[test]
fn cradle_respects_artifact_silence_and_holds_the_dragon_through_a_cast_reaction() {
    let (mut state, caster, cradle) = realm();
    let dragon = card("East-West Dragon");
    let next = card("Zap!");
    state.players[0].spellbook.extend([next, dragon]);
    let action = cast(cradle, caster, 8);
    let mut acid_rain = state.clone();
    let id = acid_rain.alloc_id();
    acid_rain.auras.push(Aura {
        id,
        card: card("Acid Rain"),
        owner: 1,
        controller: 1,
        sq_mask: bit(8),
        entered_turn: 1,
        entered_at: 0,
        border: None,
        mesmerism: None,
        animation: None,
        copied_from: None,
    });
    assert!(
        observe_for_policy(&acid_rain, 0u8.try_into().unwrap(), &NoopRegistry)
            .known_spellbook
            .is_none()
    );
    assert!(!expand_actions_with(&acid_rain, 0, &NoopRegistry).contains(&action));
    assert!(apply_action_without_hooks(&mut acid_rain, 0, action).is_err());

    state.players[0].hand.push(card("Ring of Morrigan"));
    state.sites[16] = Some(Site::played(card("Pond"), 0, 16));
    state.sites[17] = Some(Site::played(card("Pond"), 0, 17));
    state.sites[18] = Some(Site::played(card("Pond"), 0, 18));
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: caster,
        },
    )
    .unwrap();
    let victim = summon_token_at(&mut state, "Field Laborers", 1, 6, Region::Surface).unwrap();
    apply_action_without_hooks(&mut state, 0, action).unwrap();
    assert_eq!(state.players[0].spellbook.as_slice(), &[next]);
    assert!(state.units.iter().all(|u| u.card != dragon));
    let ring = Action::ChooseTarget {
        target_id: Some(victim),
    };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&ring));
    apply_action_without_hooks(&mut state, 0, ring).unwrap();
    assert_eq!(state.players[0].spellbook.as_slice(), &[next]);
    assert_eq!(
        state
            .units
            .iter()
            .filter(|u| u.card == dragon && u.sq == 8)
            .count(),
        1
    );
}
