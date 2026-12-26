use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{HookKind, NoopRegistry, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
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
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    for (player, sq) in [(0, 2), (1, 19)] {
        let slot = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[slot].sq = sq;
    }
    state
}

fn apply(state: &mut GameState, player: u8, action: Action) -> Result<Vec<TraceHit>, &'static str> {
    let mut trace = vec![];
    apply_action_with::<true, _>(state, player, action, &NoopRegistry, &mut trace)?;
    Ok(trace)
}

fn act(state: &mut GameState, action: Action) -> Vec<TraceHit> {
    let player = state.action_player();
    assert!(
        expand_actions_with(state, player, &NoopRegistry).contains(&action),
        "{action:?}"
    );
    apply(state, player, action).unwrap_or_else(|error| panic!("{action:?}: {error}"))
}

fn choose(region: Option<Region>) -> Action {
    Action::ChooseSiteGenesisToken {
        source_sq: 7,
        region,
    }
}

fn play_site(state: &mut GameState, name: &str) {
    state.sites[7] = None;
    state.players[0].hand = vec![card(name)];
    let trace = act(state, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    assert!(
        trace
            .iter()
            .any(|hit| hit.card == card(name) && hit.hook_kind == HookKind::Genesis)
    );
}

#[test]
fn villages_and_graves_offer_the_exact_printed_token_or_decline() {
    for (site, name) in [
        ("Common Village", "Foot Soldier"),
        ("Humble Village", "Foot Soldier"),
        ("Rustic Village", "Foot Soldier"),
        ("Simple Village", "Foot Soldier"),
        ("Open Grave", "Skeleton"),
        ("Open Mausoleum", "Skeleton"),
    ] {
        let mut state = realm();
        play_site(&mut state, site);
        let mana = state.available_mana(0);
        let paid = choose(Some(Region::Surface));
        let decline = choose(None);
        assert_eq!(
            expand_actions_with(&state, 0, &NoopRegistry),
            [paid, decline]
        );
        assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
        assert_eq!(
            observe_for_policy(&state, 0.try_into().unwrap(), &NoopRegistry).visible_choices,
            [paid, decline]
        );
        assert!(apply(&mut state, 1, paid).is_err());
        assert!(apply(&mut state, 0, choose(Some(Region::Underground))).is_err());
        assert_eq!(state.available_mana(0), mana);

        let mut declined = state.clone();
        act(&mut declined, decline);
        assert_eq!(declined.available_mana(0), mana);
        assert_eq!(declined.units.len(), 2);
        assert!(!declined.has_pending_response());

        let mut replaced = state.clone();
        replaced.sites[7] = Some(Site::played(card(site), 0, 7));
        assert!(apply(&mut replaced, 0, paid).is_err());
        assert_eq!(replaced.available_mana(0), mana);

        act(&mut state, paid);
        let token = state.units.iter().find(|unit| !unit.is_avatar).unwrap();
        assert_eq!(
            (token.card, token.sq, token.region, token.controller),
            (card(name), 7, Region::Surface, 0)
        );
        assert!(token.card.def().is_token);
        assert_eq!(state.available_mana(0), mana - 1);
        assert!(!state.has_pending_response());
        assert!(apply(&mut state, 0, paid).is_err());
    }
}

#[test]
fn croaking_swamp_and_forge_offer_both_physical_site_locations() {
    let mut swamp = realm();
    play_site(&mut swamp, "Croaking Swamp");
    let surface = choose(Some(Region::Surface));
    let underwater = choose(Some(Region::Underwater));
    assert_eq!(
        expand_actions_with(&swamp, 0, &NoopRegistry),
        [surface, underwater, choose(None)]
    );
    for (action, region) in [(surface, Region::Surface), (underwater, Region::Underwater)] {
        let mut branch = swamp.clone();
        let mana = branch.available_mana(0);
        act(&mut branch, action);
        let frog = branch.units.iter().find(|unit| !unit.is_avatar).unwrap();
        assert_eq!((frog.card, frog.sq, frog.region), (card("Frog"), 7, region));
        assert_eq!(branch.available_mana(0), mana - 1);
    }

    let mut forge = realm();
    play_site(&mut forge, "Forge");
    let underground = choose(Some(Region::Underground));
    assert_eq!(
        expand_actions_with(&forge, 0, &NoopRegistry),
        [surface, underground, choose(None)]
    );
    for (action, region) in [
        (surface, Region::Surface),
        (underground, Region::Underground),
    ] {
        let mut branch = forge.clone();
        let mana = branch.available_mana(0);
        act(&mut branch, action);
        let lance = branch.artifacts.first().unwrap();
        assert_eq!(
            (lance.card, lance.sq, lance.region, lance.carried_by),
            (card("Lance"), 7, region, None)
        );
        assert!(lance.card.def().is_token);
        assert_eq!(branch.available_mana(0), mana - 1);
    }
}

#[test]
fn paid_token_is_a_direct_summon_with_additional_mock_court_cost_and_entry_replacement() {
    let mut state = realm();
    state.sites[8] = Some(Site::played(card("Mock Court"), 0, 8));
    play_site(&mut state, "Common Village");
    let mana = state.available_mana(0);
    let paid = choose(Some(Region::Surface));
    let mut short_of_court = state.clone();
    assert!(short_of_court.pay_mana(0, (mana - 1) as u8));
    act(&mut short_of_court, paid);
    assert_eq!(short_of_court.units.len(), 2);
    assert_eq!(short_of_court.available_mana(0), 0);
    assert!(!short_of_court.has_pending_response());

    let mut blocked = state.clone();
    summon_token_at(
        &mut blocked,
        "Order of the White Wing",
        1,
        6,
        Region::Surface,
    )
    .unwrap();
    act(&mut blocked, paid);
    assert_eq!(blocked.units.len(), 3);
    assert_eq!(blocked.available_mana(0), mana - 1);
    assert!(!blocked.has_pending_response());

    let trace = act(&mut state, paid);
    assert_eq!(state.units.len(), 3);
    assert_eq!(state.available_mana(0), mana - 2);
    assert!(!trace.iter().any(|hit| hit.card == card("Foot Soldier") && hit.hook_kind == HookKind::SpellCast));
}

#[test]
fn terraform_triggers_a_nonactive_players_village_without_offering_mana_payment() {
    let mut state = realm();
    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
    state.players[1].atlas.push(card("Common Village"));
    state.players[0].hand = vec![card("Terraform")];
    let caster_id = state.players[0].avatar_unit_id;
    let trace = act(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    assert_eq!(state.sites[7].unwrap().card, card("Common Village"));
    assert!(trace.iter().any(|hit| hit.card == card("Common Village")
        && hit.controller == 1
        && hit.hook_kind == HookKind::Genesis));
    assert_eq!(state.units.len(), 2);
    assert!(!state.has_pending_response());
}
