use sorcery_engine::engine::TopCast;
use sorcery_engine::engine::Activation;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckChoice, DeckSpec, apply_action_without_hooks,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(avatar: &str) -> GameState {
    let decks = std::array::from_fn(|player| DeckSpec {
        avatar: card(if player == 0 { avatar } else { "Sorcerer" }),
        atlas: vec![card("Valley"); 8],
        spellbook: vec![card("Zap!"); 8],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.sites[7] = None;
    for (player, sq) in [(0, 6), (1, 19)] {
        let slot = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[slot].sq = sq;
    }
    state
}

fn cast_at(sq: u8) -> Action {
    Action::CastMinion {
        hand_idx: 0,
        sq,
        region: Region::Surface,
    }
}

fn act(state: &mut GameState, action: Action) {
    let player = state.action_player();
    assert!(
        expand_actions_with(state, player, &NoopRegistry).contains(&action),
        "{action:?}"
    );
    apply_action_without_hooks(state, player, action).unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

fn offered(state: &GameState, action: Action) -> bool {
    expand_actions_with(state, state.action_player(), &NoopRegistry).contains(&action)
}

fn play_site(state: &mut GameState, name: &str) {
    state.players[0].hand = vec![card(name)];
    act(state, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
}

fn with_mana(state: &mut GameState, amount: u16) {
    assert!(state.pay_mana(0, (state.available_mana(0) - amount) as u8));
    assert_eq!(state.available_mana(0), amount);
}

fn summon_caelestis(state: &mut GameState, square: u8) -> u16 {
    let id = summon_token_at(state, "Caelestis", 0, square, Region::Surface).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = state.turn - 1;
    id
}

fn activate(source_id: u16) -> Action {
    Action::ActivateAbility {
        source_id,
        ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None },
    }
}

fn swap_sites(state: &mut GameState, source_sq: u8, target_sq: u8) {
    state.players[0].hand.insert(0, card("Atlas Wanderers"));
    act(state, cast_at(source_sq));
    act(
        state,
        Action::ChooseSiteGenesisTarget {
            source_sq,
            target_sq,
        },
    );
}

fn end_turn(state: &mut GameState) {
    act(state, Action::EndTurn);
    if state.phase == Phase::Start {
        act(
            state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
    }
}

#[test]
fn pond_grant_survives_silence_and_follows_the_site_occurrence_once() {
    let mut state = realm("Sorcerer");
    play_site(&mut state, "Pond");
    let beast = card("Lava Salamander");
    assert!(!state.thresholds_of(0).meets(beast.def().thresholds));
    state.players[0].hand = vec![beast, beast];

    let mut replacement = state.clone();
    replacement.sites[7] = Some(Site::played(card("Pond"), 0, 7));
    assert!(!offered(&replacement, cast_at(7)));
    assert_eq!(
        apply_action_without_hooks(&mut replacement, 0, cast_at(7)),
        Err("threshold not met")
    );

    state.sites[7].as_mut().unwrap().silenced = true;
    assert!(offered(&state, cast_at(7)));
    swap_sites(&mut state, 7, 8);
    with_mana(&mut state, 1);
    assert!(!offered(&state, cast_at(7)));
    assert_eq!(
        apply_action_without_hooks(&mut state, 0, cast_at(7)),
        Err("threshold not met")
    );
    act(&mut state, cast_at(8));
    assert_eq!(state.available_mana(0), 0);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == beast && unit.sq == 8)
    );
    assert!(!offered(&state, cast_at(8)));
}

#[test]
fn den_of_evil_matches_spell_traits_and_expiry_without_charging_for_direct_summons() {
    let mut state = realm("Corruptor");
    play_site(&mut state, "Den of Evil");
    let beast = card("Lava Salamander");
    state.players[0].hand = vec![beast, beast];
    assert!(!state.thresholds_of(0).meets(beast.def().thresholds));
    assert!(offered(&state, cast_at(7)));

    let mut uncorrupted = state.clone();
    let avatar = uncorrupted
        .unit_index(uncorrupted.players[0].avatar_unit_id)
        .unwrap();
    uncorrupted.units[avatar].card = card("Sorcerer");
    assert!(!offered(&uncorrupted, cast_at(7)));

    let mut expired = state.clone();
    end_turn(&mut expired);
    end_turn(&mut expired);
    assert!(!offered(&expired, cast_at(7)));

    summon_token_at(&mut state, "Lava Salamander", 0, 7, Region::Surface).unwrap();
    with_mana(&mut state, 1);
    act(&mut state, cast_at(7));
    assert_eq!(state.available_mana(0), 0);
    assert!(!offered(&state, cast_at(7)));
}

#[test]
fn caelestis_binds_the_activation_location_and_keeps_normal_threshold_and_placement() {
    let mut state = realm("Sorcerer");
    state.sites[7] = Some(Site::played(card("Valley"), 0, 7));
    let source = summon_caelestis(&mut state, 7);
    let source_index = state.unit_index(source).unwrap();
    state.units[source_index].entered_turn = state.turn;
    assert!(!offered(&state, activate(source)));
    assert!(apply_action_without_hooks(&mut state, 0, activate(source)).is_err());
    state.units[source_index].entered_turn -= 1;
    act(&mut state, activate(source));
    assert!(state.units[source_index].tapped);

    state.players[0].hand = vec![card("Ancient Dragon")];
    assert!(!offered(&state, cast_at(7)));
    assert_eq!(
        apply_action_without_hooks(&mut state, 0, cast_at(7)),
        Err("threshold not met")
    );
    for sq in 0..3 {
        state.sites[sq as usize] = Some(Site::played(card("Bonfire"), 0, sq));
    }
    state.sites[3] = Some(Site::played(card("Court of Equity"), 0, 3));
    swap_sites(&mut state, 7, 8);
    assert_eq!(state.units[state.unit_index(source).unwrap()].sq, 8);
    with_mana(&mut state, 0);
    assert!(!offered(&state, cast_at(8)));

    let mut enemy_site = state.clone();
    enemy_site.sites[7].as_mut().unwrap().controller = 1;
    assert!(!offered(&enemy_site, cast_at(7)));
    assert_eq!(
        apply_action_without_hooks(&mut enemy_site, 0, cast_at(7)),
        Err("illegal summoning location")
    );

    act(&mut state, cast_at(7));
    assert_eq!(state.available_mana(0), 0);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == card("Ancient Dragon") && unit.sq == 7)
    );
}

#[test]
fn cradle_cast_uses_the_pond_waiver_and_both_free_grants_on_one_declaration() {
    let mut state = realm("Sorcerer");
    play_site(&mut state, "Pond");
    let first = summon_caelestis(&mut state, 7);
    let second = summon_caelestis(&mut state, 7);
    state.players[0].hand = vec![card("Cradle of Etherrum")];
    let cradle = state.next_id;
    act(
        &mut state,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: first,
        },
    );
    state.players[0].hand = vec![card("Ring of Morrigan")];
    let caster_id = state.players[0].avatar_unit_id;
    act(
        &mut state,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: caster_id,
        },
    );
    act(&mut state, activate(first));
    act(&mut state, activate(second));
    let dragon = card("Xeraphine Konrul");
    assert!(!state.thresholds_of(0).meets(dragon.def().thresholds));
    state.players[0].spellbook = [card("Zap!"), dragon].into_iter().collect();
    with_mana(&mut state, 0);
    let cast = Action::CastSpell {
        source: CastSource::SpellbookTop(TopCast::AtArtifact { artifact_id: cradle }),
        caster_id,
        target: CastTarget::minion(Loc {
            sq: 7,
            region: Region::Surface,
        }),
    };
    #[cfg(feature = "ecs-replay")]
    assert_eq!(
        sorcery_engine::ecs::snapshot::capture(&state)["destination_cast_grants"]
            .as_array()
            .unwrap()
            .len(),
        3,
    );
    act(&mut state, cast);
    assert!(state.has_pending_response());
    assert!(state.units.iter().all(|unit| unit.card != dragon));
    #[cfg(feature = "ecs-replay")]
    assert!(
        sorcery_engine::ecs::snapshot::capture(&state)
            .get("destination_cast_grants")
            .is_none()
    );
    act(
        &mut state,
        Action::ChooseTarget { target_id: None },
    );
    assert_eq!(state.available_mana(0), 0);
    assert_eq!(state.players[0].spellbook.as_slice(), &[card("Zap!")]);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == dragon && unit.sq == 7)
    );

    state.players[0].hand = vec![card("Wyvern")];
    assert!(
        state
            .thresholds_of(0)
            .meets(card("Wyvern").def().thresholds)
    );
    assert!(!offered(&state, cast_at(7)));
    state.gain_mana(0, 5);
    assert!(!offered(&state, cast_at(7)));
}

#[test]
fn saint_of_redemption_prevents_den_of_evil_from_qualifying_a_spell_in_hand() {
    let mut state = realm("Sorcerer");
    play_site(&mut state, "Den of Evil");
    let demon = card("Barging Barghest");
    state.players[0].hand = vec![demon];
    assert!(!state.thresholds_of(0).meets(demon.def().thresholds));
    assert!(offered(&state, cast_at(7)));

    let saint = summon_token_at(&mut state, "Saint of Redemption", 1, 19, Region::Surface).unwrap();
    assert!(!offered(&state, cast_at(7)));
    assert_eq!(apply_action_without_hooks(&mut state, 0, cast_at(7)), Err("threshold not met"));
    assert_eq!(state.players[0].hand, [demon]);
    let slot = state.unit_index(saint).unwrap();
    state.units[slot].silenced = true;
    with_mana(&mut state, 2);
    act(&mut state, cast_at(7));
    assert_eq!(state.available_mana(0), 0);
}

#[test]
fn pond_and_caelestis_grants_cannot_be_reused_on_a_later_turn() {
    let mut s = realm("Sorcerer");
    play_site(&mut s, "Pond");
    let source = summon_caelestis(&mut s, 7);
    act(&mut s, activate(source));
    s.players[0].hand = vec![card("Lava Salamander")];
    assert!(offered(&s, cast_at(7)));
    end_turn(&mut s);
    end_turn(&mut s);
    assert!(!offered(&s, cast_at(7)));
    assert_eq!(apply_action_without_hooks(&mut s, 0, cast_at(7)), Err("threshold not met"));
    s.players[0].hand = vec![card("Foot Soldier")];
    with_mana(&mut s, 0);
    assert!(!offered(&s, cast_at(7)));
    assert!(apply_action_without_hooks(&mut s, 0, cast_at(7)).is_err());
}
