use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(spell: &str) -> GameState {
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
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        let name = match sq {
            7 => "River of Flame",
            0 => "Active Volcano",
            _ => "Valley",
        };
        *slot = Some(Site::played(card(name), 0, sq as u8));
    }
    state.players[0].hand.push(card(spell));
    state
}

const CAST: Action = Action::CastSiteMagic {
    hand_idx: 0,
    sq: 7,
    region: Region::Underground,
    target_sq: None,
};
const EAST: Action = Action::ChooseDirection {
    direction: CardinalDirection::East,
};

fn fireball() -> (GameState, u16, u16, u16) {
    let mut state = realm("Fireball");
    let impact = summon_token_at(&mut state, "Cave Trolls", 1, 8, Region::Underground).unwrap();
    let splash = summon_token_at(&mut state, "Cave Trolls", 1, 9, Region::Underground).unwrap();
    let surface = summon_token_at(&mut state, "Bosk Troll", 1, 8, Region::Surface).unwrap();
    (state, impact, splash, surface)
}

#[test]
fn river_fireball_launches_from_the_paid_subsurface_origin() {
    let registry = StaticScriptRegistry::build();
    let (mut state, impact, splash, surface) = fireball();
    assert!(expand_actions_with(&state, 0, &registry).contains(&CAST));
    let wrong_target = Action::CastSiteMagic {
        hand_idx: 0,
        sq: 7,
        region: Region::Underground,
        target_sq: Some(8),
    };
    let mana = state.available_mana(0);
    assert!(
        apply_action_with::<false, _>(&mut state, 0, wrong_target, &registry, &mut vec![])
            .is_err()
    );
    assert_eq!(state.available_mana(0), mana);
    apply_action_with::<false, _>(&mut state, 0, CAST, &registry, &mut vec![]).unwrap();
    assert_eq!(state.available_mana(0), mana - 4);
    assert!(state.players[0].hand.is_empty());
    assert!(state.players[0].cemetery.is_empty());
    assert!(expand_actions_with(&state, 0, &registry).contains(&EAST));
    apply_action_with::<false, _>(&mut state, 0, EAST, &registry, &mut vec![]).unwrap();
    assert!(state.unit_index(impact).is_none());
    assert_eq!(state.units[state.unit_index(splash).unwrap()].damage, 2);
    assert_eq!(state.units[state.unit_index(surface).unwrap()].damage, 0);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Fireball")]);

    let mut wide_hand = realm("Fireball");
    wide_hand.players[0].hand.clear();
    wide_hand.players[0].hand.extend([card("Bone Spear"); 256]);
    wide_hand.players[0].hand.push(card("Fireball"));
    assert!(!expand_actions_with(&wide_hand, 0, &registry).contains(&CAST));
}

#[test]
fn river_poison_nova_uses_its_site_region_and_requires_the_registered_effect() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Poison Nova");
    let buried = summon_token_at(&mut state, "Cave Trolls", 1, 8, Region::Underground).unwrap();
    let surface = summon_token_at(&mut state, "Bosk Troll", 1, 8, Region::Surface).unwrap();
    let far = summon_token_at(&mut state, "Cave Trolls", 1, 9, Region::Underground).unwrap();
    assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&CAST));
    assert!(
        apply_action_with::<false, _>(&mut state, 0, CAST, &NoopRegistry, &mut vec![]).is_err()
    );
    assert!(expand_actions_with(&state, 0, &registry).contains(&CAST));
    apply_action_with::<false, _>(&mut state, 0, CAST, &registry, &mut vec![]).unwrap();
    assert!(state.unit_index(buried).is_none());
    assert_eq!(state.units[state.unit_index(surface).unwrap()].damage, 0);
    assert_eq!(state.units[state.unit_index(far).unwrap()].damage, 0);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Poison Nova")]);

    let mut unsupported = realm("Cone of Flame");
    assert!(!expand_actions_with(&unsupported, 0, &registry).contains(&CAST));
    assert!(
        apply_action_with::<false, _>(&mut unsupported, 0, CAST, &registry, &mut vec![])
            .is_err()
    );
    assert_eq!(
        unsupported.players[0].hand.as_slice(),
        &[card("Cone of Flame")]
    );
}

#[cfg(feature = "ecs-replay")]
#[test]
fn river_fireball_records_the_pending_paid_cast_and_matching_regional_impact() {
    use sorcery_engine::ecs::snapshot::attempt;
    let registry = StaticScriptRegistry::build();
    let [first, replay] = [(); 2].map(|()| {
        let (mut state, impact, _, _) = fireball();
        let waiting = attempt(&mut state, 0, 0, CAST, &registry);
        assert_eq!(waiting["result"]["variant"], "Advanced");
        assert_eq!(waiting["boundary"], "waiting");
        assert_eq!(waiting["snapshot"]["projectile"]["origin"]["sq"], 7);
        assert!(state.players[0].cemetery.is_empty());
        let end = attempt(&mut state, 1, 0, EAST, &registry);
        assert_eq!(end["result"]["variant"], "Advanced");
        assert_eq!(end["boundary"], "action");
        assert!(state.unit_index(impact).is_none());
        [waiting, end]
    });
    assert_eq!(first, replay);
}
