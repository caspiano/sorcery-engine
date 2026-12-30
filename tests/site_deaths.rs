use sorcery_engine::session::Player;
use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::engine::SiteTarget;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{
    EffectCtx, HookFn, ScriptRegistry, deal_damage_to_unit_id, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format, draw_spellbook,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn realm() -> GameState {
    realm_on()
}

fn realm_on() -> GameState {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Druid").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 1;
    state.players[0].hand.push(card_by_name("Valley").unwrap());
    state.sites[2] = Some(Site::played(card_by_name("Valley").unwrap(), 0, 2));
    state
}
fn tawny(state: &GameState) -> usize {
    state
        .units
        .iter()
        .filter(|unit| unit.card.def().name == "Tawny")
        .count()
}
fn noop(_: &mut GameState, _: &EffectCtx) {}

// Codex, Rubble and Flooded. Sinkhole replaces the site, then resolves
// the continuous effect of the submerged survivor on the new site.
#[test]
fn a_submerged_source_keeps_new_rubble_flooded_through_site_destruction() {
    let mut state = realm_on();
    state.sites[2] = Some(Site::played(card_by_name("Sinkhole").unwrap(), 0, 2));
    state.sites[3] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 3));
    let naiads = summon_token_at(&mut state, "Tide Naiads", 1, 3, Region::Underwater).unwrap();
    let kelpie = summon_token_at(&mut state, "Coral-Reef Kelpie", 1, 3, Region::Underwater).unwrap();
    state.apply(Player::P0, Action::ActivateSite { sq: 2, target: SiteTarget::Site(3) }).unwrap();
    assert!(state.sites[3].unwrap().is_rubble);
    assert_ne!(state.terrain_masks().water & (1 << 3), 0);
    for id in [naiads, kelpie] {
        assert_eq!(state.units[state.unit_index(id).unwrap()].region, Region::Underwater);
    }
    assert!(!state.has_pending_response());
}

#[test]
fn sinkhole_holds_the_copied_site_cost_through_deathrite_ordering() {
    struct SinkholeDeaths {
        deck_out: bool,
    }

    fn draw(state: &mut GameState, ctx: &EffectCtx) {
        draw_spellbook(state, ctx.controller, 1);
    }

    impl ScriptRegistry for SinkholeDeaths {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Coral-Reef Kelpie").then_some(if self.deck_out { draw } else { noop })
        }
    }

    let card = |name| card_by_name(name).unwrap();
    for deck_out in [false, true] {
        let registry = SinkholeDeaths { deck_out };
        let [first, replay] = [(); 2].map(|()| {
            let mut state = realm_on();
            state.sites[2] = Some(Site {
                copy_card: Some(card("Mirror Realm")),
                ..Site::played(card("Sinkhole"), 0, 2)
            });
            state.sites[3] = Some(Site {
                face_down: Some(card("Icicle Dome")),
                flooded_at: Some(1),
                ..Site::played(card("Spire"), 1, 3)
            });
            // Use ordinary submerged minions. Tide Naiads would keep the
            // new Rubble flooded and prevent the deaths under test.
            let kelpies = [0, 1].map(|_| {
                summon_token_at(&mut state, "Coral-Reef Kelpie", 1, 3, Region::Underwater).unwrap()
            });
            let activate = Action::ActivateSite { sq: 2, target: SiteTarget::Site(3) };
            assert!(expand_actions_with(&state, 0, &registry).contains(&activate));
            let respond = |state: &mut GameState, player, action| {
                apply_action_with::<true, _>(state, player, action, &registry, &mut Vec::new())
            };
            respond(&mut state, 0, activate).unwrap();
            assert!(state.sites[2].unwrap().is_rubble && state.sites[3].unwrap().is_rubble);
            assert_eq!(state.players[1].cemetery.as_slice(), &[card("Icicle Dome")]);
            assert_eq!(
                expand_actions_with(&state, 1, &registry),
                kelpies.map(|unit_id| Action::OrderDeathrite { unit_id })
            );
            assert!(state.players[0].cemetery.is_empty());
            #[cfg(feature = "serde")]
            let waiting = {
                use sorcery_engine::ecs::snapshot::{capture, capture_death_parity};

                let snapshot = capture(&state);
                let caller = &snapshot["death_flow"]["frames"]["driver"]["stack"][0];
                assert_eq!(caller["payload"]["variant"], "SiteEffect");
                capture_death_parity(&state)
            };

            let order = Action::OrderDeathrite { unit_id: kelpies[1] };
            let before = format!("{state:?}");
            assert!(respond(&mut state, 0, order).is_err());
            assert_eq!(format!("{state:?}"), before);
            respond(&mut state, 1, order).unwrap();
            assert_eq!(
                state.players[0].cemetery.as_slice(),
                &[card("Mirror Realm")]
            );
            assert_eq!(
                state.players[1].cemetery.as_slice(),
                &["Icicle Dome", "Coral-Reef Kelpie", "Coral-Reef Kelpie"].map(card)
            );
            assert_eq!(state.phase == Phase::Over, deck_out);
            assert!(!state.has_pending_response());
            #[cfg(feature = "serde")]
            return (
                waiting,
                sorcery_engine::ecs::snapshot::capture_death_parity(&state),
            );
            #[cfg(not(feature = "serde"))]
            (state.phase, state.winner)
        });
        assert_eq!(first, replay);
    }
}

#[test]
fn druid_tawny_waits_for_simultaneous_deathrites_after_site_genesis() {
    struct GenesisDeaths;
    fn genesis(state: &mut GameState, _: &EffectCtx) {
        let victims: Vec<_> = state
            .units
            .iter()
            .filter(|unit| matches!(unit.card.def().name, "Field Laborers" | "Bosk Troll"))
            .map(|unit| unit.id)
            .collect();
        for id in victims {
            deal_damage_to_unit_id(state, id, 30);
        }
    }
    impl ScriptRegistry for GenesisDeaths {
        fn genesis(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Valley").then_some(genesis)
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            matches!(card.def().name, "Field Laborers" | "Bosk Troll").then_some(noop)
        }
    }
    let mut state = realm();
    let first = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        &GenesisDeaths,
        &mut trace,
    )
    .unwrap();
    assert_eq!(tawny(&state), 0);
    assert!(state.players[0].cemetery.is_empty());
    assert!(state.unit_index(first).is_some() && state.unit_index(second).is_some());
    assert!(
        expand_actions_with(&state, 0, &GenesisDeaths)
            .contains(&Action::OrderDeathrite { unit_id: second })
    );
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::OrderDeathrite { unit_id: second },
        &GenesisDeaths,
        &mut trace,
    )
    .unwrap();
    assert!(state.unit_index(first).is_none() && state.unit_index(second).is_none());
    assert_eq!(state.players[0].cemetery.len(), 2);
    assert_eq!(tawny(&state), 1);
    assert!(!state.has_pending_response());
}

#[test]
fn druid_tawny_waits_for_nested_deathrites_from_site_genesis() {
    struct Nested;
    fn genesis(state: &mut GameState, _: &EffectCtx) {
        let parent = state
            .units
            .iter()
            .find(|unit| unit.card.def().name == "Field Laborers")
            .unwrap()
            .id;
        deal_damage_to_unit_id(state, parent, 30);
    }
    fn deathrite(state: &mut GameState, _: &EffectCtx) {
        let victims: Vec<_> = state
            .units
            .iter()
            .filter(|unit| matches!(unit.card.def().name, "Apprentice Wizard" | "Bosk Troll"))
            .map(|unit| unit.id)
            .collect();
        for id in victims {
            deal_damage_to_unit_id(state, id, 30);
        }
    }
    impl ScriptRegistry for Nested {
        fn genesis(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Valley").then_some(genesis)
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(deathrite),
                "Apprentice Wizard" | "Bosk Troll" => Some(noop),
                _ => None,
            }
        }
    }
    let mut state = realm();
    let parent = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Apprentice Wizard", 0, 2, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        &Nested,
        &mut trace,
    )
    .unwrap();
    assert_eq!(tawny(&state), 0);
    assert!(state.players[0].cemetery.is_empty());
    assert!(
        [parent, first, second]
            .iter()
            .all(|id| state.unit_index(*id).is_some())
    );
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::OrderDeathrite { unit_id: second },
        &Nested,
        &mut trace,
    )
    .unwrap();
    assert!(
        [parent, first, second]
            .iter()
            .all(|id| state.unit_index(*id).is_none())
    );
    assert_eq!(state.players[0].cemetery.len(), 3);
    assert_eq!(tawny(&state), 1);
    assert!(!state.has_pending_response());
}

#[test]
fn druid_site_follow_up_clears_if_deathrite_draw_causes_deck_out() {
    use sorcery_engine::state::Artifact;
    struct DrawDeaths;
    fn genesis(state: &mut GameState, _: &EffectCtx) {
        let victims: Vec<_> = state
            .units
            .iter()
            .filter(|unit| matches!(unit.card.def().name, "Field Laborers" | "Bosk Troll"))
            .map(|unit| unit.id)
            .collect();
        for id in victims {
            deal_damage_to_unit_id(state, id, 30);
        }
    }
    fn draw_two(state: &mut GameState, ctx: &EffectCtx) {
        sorcery_engine::engine::draw_spellbook(state, ctx.controller, 2);
    }
    impl ScriptRegistry for DrawDeaths {
        fn genesis(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Valley").then_some(genesis)
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(draw_two),
                "Bosk Troll" => Some(noop),
                _ => None,
            }
        }
    }
    let mut state = realm();
    let first = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let a = summon_token_at(&mut state, "Hellhounds", 0, 2, Region::Surface).unwrap();
    summon_token_at(&mut state, "Hellhounds", 0, 2, Region::Surface).unwrap();
    state.players[0]
        .spellbook
        .push(card_by_name("Bone Spear").unwrap());
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Chains of Prometheus").unwrap(),
        owner: 0,
        controller: 0,
        sq: 2,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 0,
    });
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        &DrawDeaths,
        &mut trace,
    )
    .unwrap();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::OrderDeathrite { unit_id: first },
        &DrawDeaths,
        &mut trace,
    )
    .unwrap();
    assert!(
        expand_actions_with(&state, 0, &DrawDeaths)
            .contains(&Action::ChooseUnit { unit_id: a })
    );
    assert_eq!(tawny(&state), 0);
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::ChooseUnit { unit_id: a },
        &DrawDeaths,
        &mut trace,
    )
    .unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert!(state.decked_out);
    assert_eq!(tawny(&state), 0);
    assert!(!state.has_pending_response());
}

#[test]
fn site_follow_up_waits_for_the_primary_wave_continuation() {
    use sorcery_engine::grid::{CardinalDirection, bit};
    struct WaveDeaths;
    fn genesis(state: &mut GameState, ctx: &EffectCtx) {
        let caster_id = state.players[ctx.controller as usize].avatar_unit_id;
        let action = Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Line { origin: 0, direction: CardinalDirection::East }),
        };
        apply_action_with::<false, _>(state, ctx.controller, action, &WaveDeaths, &mut Vec::new())
            .unwrap();
    }
    impl ScriptRegistry for WaveDeaths {
        fn genesis(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Valley").then_some(genesis)
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Root Spider").then_some(noop)
        }
    }
    let mut state = realm();
    state.sites[0] = Some(Site::played(card_by_name("Pond").unwrap(), 0, 0));
    state.sites[1] = Some(Site::played(card_by_name("Valley").unwrap(), 0, 1));
    state.sites[4] = Some(Site::played(card_by_name("Valley").unwrap(), 0, 4));
    state.players[0]
        .hand
        .push(card_by_name("Wave of Eviction").unwrap());
    let opposing_avatar = state.players[1].avatar_unit_id;
    let index = state.unit_index(opposing_avatar).unwrap();
    state.units[index].sq = 0;
    let first = summon_token_at(&mut state, "Root Spider", 0, 1, Region::Underground).unwrap();
    let second = summon_token_at(&mut state, "Root Spider", 0, 1, Region::Underground).unwrap();
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        &WaveDeaths,
        &mut trace,
    )
    .unwrap();
    assert_eq!(tawny(&state), 0);
    assert_eq!(state.avatar_of(1).unwrap().sq, 1);
    assert_eq!(state.terrain_masks().water & bit(2), 0);
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::OrderDeathrite { unit_id: second },
        &WaveDeaths,
        &mut trace,
    )
    .unwrap();
    assert!(state.unit_index(first).is_none() && state.unit_index(second).is_none());
    assert_eq!(state.avatar_of(1).unwrap().sq, 4);
    assert_ne!(state.terrain_masks().water & bit(2), 0);
    assert_eq!(tawny(&state), 1);
    assert!(!state.has_pending_response());
}

#[test]
fn vesuvius_holds_the_physical_sacrifice_through_prevention_and_deathrite_ordering() {
    use sorcery_engine::engine::DamagePrevention;

    struct WatchCost;
    impl ScriptRegistry for WatchCost {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Tide Naiads").then_some(check_cost)
        }
    }
    fn check_cost(state: &mut GameState, _: &EffectCtx) {
        assert!(state.players[0].cemetery.is_empty());
    }

    let card = |name| card_by_name(name).unwrap();
    let mut state = realm();
    state.sites[2] = Some(Site {
        copy_card: Some(card("Mirror Realm")),
        ward: true,
        ..Site::played(card("Vesuvius"), 0, 2)
    });
    state.sites[3] = Some(Site::played(card("Active Volcano"), 0, 3));
    state.sites[7] = Some(Site::played(card("Pond"), 1, 7));
    let turtles = summon_token_at(&mut state, "Tufted Turtles", 1, 3, Region::Surface).unwrap();
    let slot = state.unit_index(turtles).unwrap();
    state.units[slot].ward = true;
    let naiads = [0, 1].map(|_| summon_token_at(&mut state, "Tide Naiads", 1, 7, Region::Surface).unwrap());
    let respond = |state: &mut GameState, player, action| {
        apply_action_with::<true, _>(state, player, action, &WatchCost, &mut Vec::new())
    };
    respond(&mut state, 0, Action::ActivateSite { sq: 2, target: SiteTarget::None }).unwrap();
    assert!(state.sites[2].unwrap().is_rubble);
    let ward = Action::ChooseDamagePrevention { unit_id: turtles, effect: DamagePrevention::Ward };
    assert!(expand_actions_with(&state, 1, &WatchCost).contains(&ward));
    assert!(state.players[0].cemetery.is_empty());
    assert!(respond(&mut state, 0, ward).is_err());
    respond(&mut state, 1, ward).unwrap();
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(expand_actions_with(&state, 1, &WatchCost), naiads.map(|unit_id| Action::OrderDeathrite { unit_id }));
    respond(&mut state, 1, Action::OrderDeathrite { unit_id: naiads[1] }).unwrap();
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Mirror Realm")]);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Tide Naiads"); 2]);
    assert!(!state.has_pending_response());
}
