use sorcery_engine::grid::Loc;
use sorcery_engine::grid::Region;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Thresholds, card_by_name};
use sorcery_engine::engine::{Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format, CastSource, CastTarget};
use sorcery_engine::grid::bit;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("missing card {name}"))
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 8],
        spellbook: vec![card("Firebolts"); 8],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20u8 {
        let owner = if sq < 10 { 0 } else { 1 };
        state.sites[sq as usize] = Some(Site::played(card("Valley"), owner, sq));
    }
    for (player, sq) in [(0usize, 0u8), (1, 19)] {
        let idx = state.unit_index(state.players[player].avatar_unit_id).unwrap();
        state.units[idx].sq = sq;
    }
    state
}

fn offers(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, player: u8, action: Action) {
    let registry = StaticScriptRegistry::build();
    let legal = expand_actions_with(state, player, &registry);
    assert!(legal.contains(&action), "{action:?} not in {legal:?}");
    apply_action_with::<false, _>(state, player, action, &registry, &mut Vec::new()).unwrap();
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn play_site(state: &mut GameState, player: u8, name: &str, sq: u8) {
    state.sites[sq as usize] = None;
    state.players[player as usize].hand.push(card(name));
    // Identical cards are offered once, at their first hand index.
    let hand_idx = state.players[player as usize].hand.iter().position(|&c| c == card(name)).unwrap() as u8;
    let avatar_idx = state.unit_index(state.players[player as usize].avatar_unit_id).unwrap();
    state.units[avatar_idx].tapped = false;
    act(state, player, Action::AvatarPlaySite { hand_idx, sq });
}

fn pass_turn(state: &mut GameState) {
    act(state, state.active_player, Action::EndTurn);
    act(state, state.active_player, Action::DrawChoice { deck: DeckChoice::Spellbook });
}

// ---------------------------------------------------------------------------
// Sites with blank rules boxes provide only their mana, threshold and terrain.
// ---------------------------------------------------------------------------

fn plays_as_vanilla_site(name: &str, affinity: Thresholds, water: bool) {
    let mut state = realm();
    state.sites[5] = None;
    let before = state.thresholds_of(0);
    let mana = state.available_mana(0);
    play_site(&mut state, 0, name, 5);
    let site = state.sites[5].expect("played site");
    assert_eq!(site.card, card(name));
    assert_eq!(site.controller, 0);
    assert!(!state.has_pending_response(), "{name} has no Genesis choice");
    let after = state.thresholds_of(0);
    assert_eq!(
        Thresholds {
            air: after.air - before.air,
            earth: after.earth - before.earth,
            fire: after.fire - before.fire,
            water: after.water - before.water,
        },
        affinity,
        "{name} affinity"
    );
    assert_eq!(state.available_mana(0), mana + 1, "{name} provides one mana");
    let terrain = state.terrain_masks();
    assert_eq!(terrain.water & bit(5) != 0, water, "{name} water terrain");
    assert_eq!(terrain.land & bit(5) != 0, !water, "{name} land terrain");
    // The opponent gains nothing from it.
    assert_eq!(state.thresholds_of(1), realm().thresholds_of(1));
}

fn th(air: u8, earth: u8, fire: u8, water: u8) -> Thresholds {
    Thresholds { air, earth, fire, water }
}

#[test]
fn active_volcano_is_a_two_fire_land_site() {
    plays_as_vanilla_site("Active Volcano", th(0, 0, 2, 0), false);
}

#[test]
fn deep_sea_is_a_two_water_water_site() {
    plays_as_vanilla_site("Deep Sea", th(0, 0, 0, 2), true);
}

#[test]
fn fertile_earth_is_a_two_earth_land_site() {
    plays_as_vanilla_site("Fertile Earth", th(0, 2, 0, 0), false);
}

#[test]
fn lighthouse_is_an_air_and_water_water_site() {
    plays_as_vanilla_site("Lighthouse", th(1, 0, 0, 1), true);
}

#[test]
fn mountain_peaks_is_a_two_air_land_site() {
    plays_as_vanilla_site("Mountain Peaks", th(2, 0, 0, 0), false);
}

#[test]
fn ruins_is_an_air_and_fire_land_site() {
    plays_as_vanilla_site("Ruins", th(1, 0, 1, 0), false);
}

#[test]
fn steppe_is_an_earth_and_fire_land_site() {
    plays_as_vanilla_site("Steppe", th(0, 1, 1, 0), false);
}

#[test]
fn stream_is_a_one_water_water_site() {
    plays_as_vanilla_site("Stream", th(0, 0, 0, 1), true);
}

#[test]
fn wasteland_is_a_one_fire_land_site() {
    plays_as_vanilla_site("Wasteland", th(0, 0, 1, 0), false);
}

#[test]
fn windmill_is_an_air_and_earth_land_site() {
    plays_as_vanilla_site("Windmill", th(1, 1, 0, 0), false);
}

#[test]
fn aqueduct_is_both_an_earth_site_and_a_water_site() {
    plays_as_vanilla_site("Aqueduct", th(0, 1, 0, 1), true);
}

#[test]
fn oasis_is_a_fire_and_water_water_site() {
    plays_as_vanilla_site("Oasis", th(0, 0, 1, 1), true);
}

#[test]
fn spire_is_a_one_air_land_site() {
    plays_as_vanilla_site("Spire", th(1, 0, 0, 0), false);
}

#[test]
fn valley_is_a_one_earth_land_site() {
    plays_as_vanilla_site("Valley", th(0, 1, 0, 0), false);
}

// ---------------------------------------------------------------------------
// Ancient Thaw
// ---------------------------------------------------------------------------

fn thaw_realm() -> GameState {
    let mut state = realm();
    state.sites[1] = Some(Site::played(card("Stream"), 0, 1));
    state.players[0].collection = vec![
        card("Polar Bears"),
        card("Grey Wolves"),
        card("Brown Bears"),
        card("Bosk Troll"),
    ];
    state
}

fn cast_offers(state: &GameState) -> Vec<CardId> {
    offers(state, 0)
        .into_iter()
        .filter_map(|action| match action {
            Action::CastSpell { source: CastSource::Collection(card), .. } => Some(card),
            _ => None,
        })
        .collect()
}

#[test]
fn ancient_thaw_casts_an_alpha_beast_from_the_collection_disabled_until_the_next_turn() {
    let mut state = thaw_realm();
    play_site(&mut state, 0, "Ancient Thaw", 5);
    let cards = cast_offers(&state);
    // Only alpha Beasts in the collection: not the Arthurian Brown Bears and not the Troll.
    // Catalogue order stays stable even though the collection has the bears first.
    assert_eq!(cards, [card("Grey Wolves"), card("Polar Bears")]);
    let mut stale = state.clone();
    stale.players[0].collection.retain(|&id| id != card("Grey Wolves"));
    // AccessPrompt freezes the offer, but accepting it must recheck the live collection.
    assert_eq!(cast_offers(&stale), cards);
    let caster_id = stale.players[0].avatar_unit_id;
    let mana = stale.available_mana(0);
    let action = Action::CastSpell { source: CastSource::Collection(card("Grey Wolves")), caster_id, target: CastTarget::minion(Loc { sq: 5, region: Region::Surface }) };
    assert!(apply_action_with::<false, _>(&mut stale, 0, action, &StaticScriptRegistry::build(), &mut Vec::new()).is_err());
    assert_eq!(stale.available_mana(0), mana);
    assert_eq!(cast_offers(&stale), cards);
    assert!(offers(&state, 0).contains(&Action::DeclineCollectionCast));

    let mut declined = state.clone();
    act(&mut declined, 0, Action::DeclineCollectionCast);
    assert_eq!(declined.players[0].collection.len(), 4);
    assert!(declined.units.iter().all(|unit| unit.is_avatar));

    let caster_id = state.players[0].avatar_unit_id;
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::CastSpell { source: CastSource::Collection(card("Grey Wolves")), caster_id, target: CastTarget::minion(Loc { sq: 5, region: Region::Surface }) });
    assert_eq!(state.available_mana(0), mana - 2);
    assert!(!state.players[0].collection.contains(&card("Grey Wolves")));
    let wolves = state.units.iter().find(|unit| unit.card == card("Grey Wolves")).unwrap().id;
    assert_eq!(unit(&state, wolves).sq, 5);
    assert!(unit(&state, wolves).is_disabled());

    // Still disabled through the opponent's turn, released at the caster's next turn.
    pass_turn(&mut state);
    assert_eq!(state.active_player, 1);
    assert!(unit(&state, wolves).is_disabled());
    pass_turn(&mut state);
    assert_eq!(state.active_player, 0);
    assert!(!unit(&state, wolves).is_disabled());
}

#[test]
fn ancient_thaw_casts_alpha_polar_bears_with_its_alpha_cost_and_power() {
    let mut state = thaw_realm();
    play_site(&mut state, 0, "Ancient Thaw", 5);
    let caster_id = state.players[0].avatar_unit_id;
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::CastSpell { source: CastSource::Collection(card("Polar Bears")), caster_id, target: CastTarget::minion(Loc { sq: 5, region: Region::Surface }) });
    assert_eq!(state.available_mana(0), mana - 2);
    let bears = state.units.iter().find(|unit| unit.card == card("Polar Bears")).unwrap();
    assert_eq!(state.unit_power(bears), 2);
    assert!(bears.is_disabled());

    // The same destination does not grant the Alpha printing to a hand cast.
    let mut state = thaw_realm();
    state.sites[5] = Some(Site::played(card("Ancient Thaw"), 0, 5));
    state.players[0].hand.push(card("Polar Bears"));
    let hand_idx = state.players[0].hand.len() as u8 - 1;
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::CastMinion { hand_idx, sq: 5, region: sorcery_engine::grid::Region::Surface });
    assert_eq!(state.available_mana(0), mana - 3);
    let bears = state.units.iter().find(|unit| unit.card == card("Polar Bears")).unwrap();
    assert_eq!(state.unit_power(bears), 3);
    assert!(!bears.is_disabled());
}

#[test]
fn ancient_thaw_offers_nothing_without_an_alpha_beast_in_the_collection() {
    let mut state = realm();
    state.players[0].collection = vec![card("Brown Bears"), card("Bosk Troll")];
    play_site(&mut state, 0, "Ancient Thaw", 5);
    assert!(!state.has_pending_response());
    assert!(cast_offers(&state).is_empty());
}
