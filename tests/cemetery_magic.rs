use sorcery_engine::session::Player;
use sorcery_engine::engine::PreventionKind;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{
    EffectCtx, HookFn, NoopRegistry, ScriptRegistry, SiteMovementHook, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        collection: vec![],
        avatar: card("Avatar of Earth"),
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
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Spire"), u8::from(sq >= 2), sq as u8));
    }
    state
}

fn from_hand(state: &GameState) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    }
}

fn from_cemetery(state: &GameState, cemetery_idx: usize) -> Action {
    Action::CastCemeteryMagic {
        cemetery_idx,
        caster_id: state.players[0].avatar_unit_id,
    }
}

fn apply(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &impl ScriptRegistry,
) -> Result<(), &'static str> {
    apply_action_with::<true, _>(state, player, action, registry, &mut Vec::new())
}

#[test]
fn murder_of_crows_keeps_its_cemetery_cast_pending_through_group_prevention() {
    use sorcery_engine::engine::DamagePrevention;
    let registry = NoopRegistry;
    let mut state = realm();
    let crows = card("Murder of Crows");
    state.players[0].cemetery.push(crows);
    state.gain_mana(0, 3);
    let turtle = summon_token_at(&mut state, "Tufted Turtles", 1, 1, Region::Surface).unwrap();
    let index = state.unit_index(turtle).unwrap();
    state.units[index].ward = true;
    let targets = [2, 3, 5, 6, 7, 8].map(|square| {
        summon_token_at(&mut state, "Foot Soldier", 1, square, Region::Surface).unwrap()
    });
    let action = from_cemetery(&state, 0);
    apply(&mut state, 0, action, &registry).unwrap();
    let options = [DamagePrevention::Spend(PreventionKind::Printed), DamagePrevention::Ward].map(|effect| {
        Action::ChooseDamagePrevention {
            unit_id: turtle,
            effect,
        }
    });
    assert_eq!(expand_actions_with(&state, 1, &registry), options);
    assert!(state.players[0].cemetery.is_empty() && state.players[0].banished.is_empty());
    assert!(targets.iter().all(|&id| state.unit_index(id).is_some()));
    apply(&mut state, 1, options[0], &registry).unwrap();
    assert!(state.units[state.unit_index(turtle).unwrap()].ward);
    assert!(targets.iter().all(|&id| state.unit_index(id).is_none()));
    assert_eq!(state.players[0].banished.as_slice(), &[crows]);
}

#[test]
fn murder_of_crows_uses_both_origins_and_hits_only_surface_enemy_minions() {
    let mut state = realm();
    let crows = card("Murder of Crows");
    state.sites[15] = Some(Site::played(card("Stream"), 1, 15));
    state.players[0].hand.push(crows);
    state.gain_mana(0, 4);
    let ally = summon_token_at(&mut state, "Foot Soldier", 0, 9, Region::Surface).unwrap();
    let warded = summon_token_at(&mut state, "Foot Soldier", 1, 10, Region::Surface).unwrap();
    let concealed =
        summon_token_at(&mut state, "Foot Soldier", 1, 11, Region::Surface).unwrap();
    let underground =
        summon_token_at(&mut state, "Cave Trolls", 1, 14, Region::Underground).unwrap();
    let underwater =
        summon_token_at(&mut state, "Salmon of Knowledge", 1, 15, Region::Underwater).unwrap();
    let slot = state.unit_index(warded).unwrap();
    state.units[slot].ward = true;
    let slot = state.unit_index(concealed).unwrap();
    state.units[slot].stealth = true;

    let cast = from_hand(&state);
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&cast));
    apply(&mut state, 0, cast, &NoopRegistry).unwrap();
    assert_eq!(state.players[0].cemetery.as_slice(), [crows]);
    assert!(state.players[0].banished.is_empty());
    assert!(!state.units[state.unit_index(warded).unwrap()].ward);
    assert!(state.unit_index(concealed).is_none());
    assert_eq!(state.available_mana(0), 3);

    let recast = from_cemetery(&state, 0);
    let offers = expand_actions_with(&state, 0, &NoopRegistry);
    assert!(offers.contains(&recast));
    apply(&mut state, 0, recast, &NoopRegistry).unwrap();
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.players[0].banished, [crows]);
    assert!(state.unit_index(warded).is_none());
    for protected in [ally, underground, underwater] {
        assert_eq!(state.units[state.unit_index(protected).unwrap()].damage, 0);
    }
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
    assert_eq!(state.available_mana(0), 0);
    assert!(apply(&mut state, 0, recast, &NoopRegistry).is_err());
    assert_eq!(state.players[0].banished, [crows]);
}

#[test]
fn cemetery_magic_checks_ownership_threshold_and_bureau_before_payment() {
    let mut state = realm();
    let crows = card("Murder of Crows");
    let unrelated = card("Firebolts");
    state.players[0].cemetery.extend([crows, unrelated, crows]);
    state.players[1].cemetery.extend([crows; 4]);
    state.sites[19] = Some(Site::played(card("Bureau of Occult Control"), 1, 19));
    state.gain_mana(0, 1);
    let recast = from_cemetery(&state, 2);
    let offers = expand_actions_with(&state, 0, &NoopRegistry);
    assert!(!offers.contains(&recast));
    let before = format!("{state:?}");
    assert_eq!(
        apply(&mut state, 0, recast, &NoopRegistry),
        Err("not enough mana for cemetery access")
    );
    assert_eq!(format!("{state:?}"), before);
    state.gain_mana(0, 2);

    let mut low_affinity = state.clone();
    low_affinity.sites[1] = Some(Site::played(card("Valley"), 0, 1));
    assert!(!expand_actions_with(&low_affinity, 0, &NoopRegistry).contains(&recast));
    assert_eq!(
        apply(&mut low_affinity, 0, recast, &NoopRegistry),
        Err("threshold not met")
    );

    let owner = 0u8.try_into().unwrap();
    let opponent = 1u8.try_into().unwrap();
    assert!(
        observe_for_policy(&state, owner, &NoopRegistry)
            .visible_choices
            .contains(&recast)
    );
    assert!(
        !observe_for_policy(&state, opponent, &NoopRegistry)
            .visible_choices
            .contains(&recast)
    );
    let mut private = state.clone();
    private.players[1].hand.push(card("Bone Spear"));
    state.players[1].hand.push(card("Awakened Mummies"));
    assert_eq!(
        observe_for_policy(&state, owner, &NoopRegistry),
        observe_for_policy(&private, owner, &NoopRegistry)
    );
    let wrong_card = from_cemetery(&state, 1);
    let foreign_index = from_cemetery(&state, 3);
    let wrong_caster = Action::CastCemeteryMagic {
        cemetery_idx: 2,
        caster_id: state.players[1].avatar_unit_id,
    };
    let before = format!("{state:?}");
    for action in [wrong_card, foreign_index, wrong_caster] {
        assert!(apply(&mut state, 0, action, &NoopRegistry).is_err());
    }
    assert_eq!(format!("{state:?}"), before);
    apply(&mut state, 0, recast, &NoopRegistry).unwrap();
    assert_eq!(state.players[0].cemetery.as_slice(), [crows, unrelated]);
    assert_eq!(state.players[0].banished, [crows]);
    assert_eq!(state.players[1].cemetery.as_slice(), [crows; 4]);
    assert_eq!(state.available_mana(0), 0);
}

struct InspectDeathrite;

impl ScriptRegistry for InspectDeathrite {
    fn deathrite(&self, source: CardId) -> Option<HookFn> {
        fn inspect(state: &mut GameState, ctx: &EffectCtx) {
            let crows = card("Murder of Crows");
            assert!(!state.players[0].cemetery.contains(&crows));
            assert!(!state.players[0].banished.contains(&crows));
            let avatar = state.players[usize::from(ctx.controller)].avatar_unit_id;
            let index = state.unit_index(avatar).unwrap();
            state.units[index].life -= 1;
        }
        (source == card("Foot Soldier")).then_some(inspect)
    }
}

#[test]
fn cemetery_magic_holds_its_card_through_simultaneous_deathrites() {
    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm();
        let crows = card("Murder of Crows");
        state.players[0].cemetery.push(crows);
        state.gain_mana(0, 1);
        let pair = [5, 6]
            .map(|sq| summon_token_at(&mut state, "Foot Soldier", 1, sq, Region::Surface).unwrap());
        let mut records = Vec::new();
        let mut record = |state: &mut GameState, player, action| {
            #[cfg(feature = "serde")]
            {
                let value = sorcery_engine::ecs::snapshot::attempt_for_parity(
                    state,
                    records.len() + 1,
                    player,
                    action,
                    &InspectDeathrite,
                );
                assert_eq!(value["result"]["variant"], "Advanced");
                records.push(value.to_string());
            }
            #[cfg(not(feature = "serde"))]
            {
                apply(state, player, action, &InspectDeathrite).unwrap();
                records.push(format!(
                    "{:?}",
                    expand_actions_with(state, player, &InspectDeathrite)
                ));
            }
        };
        let cast = from_cemetery(&state, 0);
        record(&mut state, 0, cast);
        assert_eq!(state.action_player(), 1);
        for id in pair {
            let unit = state.units[state.unit_index(id).unwrap()];
            assert_eq!(unit.damage, 1);
        }
        assert!(state.players[0].cemetery.is_empty());
        assert!(state.players[0].banished.is_empty());
        let offers = pair.map(|unit_id| Action::OrderDeathrite { unit_id });
        assert_eq!(expand_actions_with(&state, 1, &InspectDeathrite), offers);
        let before = format!("{state:?}");
        assert!(apply(&mut state, 0, offers[0], &InspectDeathrite).is_err());
        assert_eq!(format!("{state:?}"), before);
        record(&mut state, 1, offers[1]);
        assert!(!state.has_pending_response());
        assert_eq!(state.avatar_of(1).unwrap().life, 18);
        assert_eq!(state.players[0].banished, [crows]);
        assert_eq!(state.available_mana(0), 0);
        records
    });
    assert_eq!(first, replay);
}

#[test]
fn cemetery_magic_transfers_once_when_a_deathrite_decks_out() {
    struct EmptyDraw;
    impl ScriptRegistry for EmptyDraw {
        fn deathrite(&self, source: CardId) -> Option<HookFn> {
            fn draw(state: &mut GameState, ctx: &EffectCtx) {
                sorcery_engine::engine::draw_spellbook(state, ctx.controller, 1);
            }
            (source == card("Foot Soldier")).then_some(draw)
        }
    }

    let mut state = realm();
    let crows = card("Murder of Crows");
    state.players[0].cemetery.push(crows);
    state.gain_mana(0, 1);
    let pair = [5, 6]
        .map(|sq| summon_token_at(&mut state, "Foot Soldier", 1, sq, Region::Surface).unwrap());
    let cast = from_cemetery(&state, 0);
    apply(&mut state, 0, cast, &EmptyDraw).unwrap();
    assert!(state.players[0].banished.is_empty());
    let order = Action::OrderDeathrite { unit_id: pair[0] };
    apply(&mut state, 1, order, &EmptyDraw).unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(0));
    assert!(!state.has_pending_response());
    assert_eq!(state.players[0].banished, [crows]);
    assert!(apply(&mut state, 1, order, &EmptyDraw).is_err());
    assert_eq!(state.players[0].banished, [crows]);
}

fn step(unit_id: u16, sq: u8, region: Region) -> Action {
    Action::ChooseUnitStep {
        unit_id,
        dest: Loc { sq, region },
    }
}

#[test]
fn second_wind_offers_one_own_step_after_either_cast_and_finishes_once() {
    let mut state = realm();
    let second_wind = card("Second Wind");
    state.players[0].hand.push(second_wind);
    let flier = summon_token_at(&mut state, "Flaming Skull", 0, 6, Region::Surface).unwrap();
    let foe = summon_token_at(&mut state, "Foot Soldier", 1, 6, Region::Surface).unwrap();
    let statue = summon_token_at(&mut state, "Foot Soldier", 0, 8, Region::Surface).unwrap();
    let island = 7;
    state.sites[island] = Some(Site::played(card("Stream"), 1, island as u8));
    let diver = summon_token_at(
        &mut state,
        "Salmon of Knowledge",
        0,
        island as u8,
        Region::Surface,
    )
    .unwrap();
    let index = state.unit_index(statue).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::IMMOBILE;
    let index = state.unit_index(flier).unwrap();
    state.units[index].tapped = true;
    let cast = from_hand(&state);
    apply(&mut state, 0, cast, &NoopRegistry).unwrap();
    assert!(state.players[0].cemetery.is_empty());
    assert!(state.players[0].hand.is_empty());
    let diagonal = step(flier, 12, Region::Surface);
    let dive = step(diver, island as u8, Region::Underwater);
    let offers = expand_actions_with(&state, 0, &NoopRegistry);
    assert!(offers.contains(&diagonal));
    assert!(offers.contains(&dive));
    let observed = observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry);
    assert_eq!(observed.visible_choices, offers);
    assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
    let before = format!("{state:?}");
    for illegal in [
        step(foe, 7, Region::Surface),
        step(statue, 9, Region::Surface),
        step(flier, 18, Region::Surface),
    ] {
        assert!(!offers.contains(&illegal));
        assert!(apply(&mut state, 0, illegal, &NoopRegistry).is_err());
    }
    assert!(apply(&mut state, 1, diagonal, &NoopRegistry).is_err());
    assert_eq!(format!("{state:?}"), before);

    apply(&mut state, 0, diagonal, &NoopRegistry).unwrap();
    let flier = &state.units[state.unit_index(flier).unwrap()];
    assert_eq!(flier.sq, 12);
    assert!(flier.tapped);
    assert_eq!(state.players[0].cemetery.as_slice(), [second_wind]);
    assert_eq!(state.available_mana(0), 1);
    let recast = from_cemetery(&state, 0);
    apply(&mut state, 0, recast, &NoopRegistry).unwrap();
    assert!(state.players[0].cemetery.is_empty());
    assert!(state.players[0].banished.is_empty());
    apply(&mut state, 0, dive, &NoopRegistry).unwrap();
    assert_eq!(
        state.units[state.unit_index(diver).unwrap()].region,
        Region::Underwater
    );
    assert_eq!(state.players[0].banished, [second_wind]);
    assert_eq!(state.available_mana(0), 0);
    assert!(!state.has_pending_response());
    assert!(apply(&mut state, 0, dive, &NoopRegistry).is_err());
    assert_eq!(state.players[0].banished, [second_wind]);
}

struct AmbushDraw;

impl ScriptRegistry for AmbushDraw {
    fn deathrite(&self, source: CardId) -> Option<HookFn> {
        fn draw(state: &mut GameState, ctx: &EffectCtx) {
            assert!(state.players[0].banished.is_empty());
            sorcery_engine::engine::draw_spellbook(state, ctx.controller, 1);
        }
        (source == card("Foot Soldier")).then_some(draw)
    }

    fn site_movement(&self, source: CardId) -> Option<SiteMovementHook> {
        fn count_arrival(
            state: &mut GameState,
            site: Site,
            _: u16,
            _: Option<Loc>,
            to: Loc,
            _: bool,
        ) {
            if site.sq == 6 && to.sq == 6 {
                state.gain_mana(0, 1);
            }
        }
        (source == card("Spire")).then_some(count_arrival)
    }
}

#[test]
fn second_wind_keeps_the_spell_until_an_arrival_ambush_and_its_draw_finish() {
    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm();
        let second_wind = card("Second Wind");
        state.players[0].cemetery.push(second_wind);
        state.players[0].spellbook.push(card("Zap!"));
        let mover = summon_token_at(&mut state, "Foot Soldier", 0, 5, Region::Surface).unwrap();
        let mummy =
            summon_token_at(&mut state, "Awakened Mummies", 1, 6, Region::Underground).unwrap();
        let index = state.unit_index(mummy).unwrap();
        state.units[index].extra_keywords.0 |= Keywords::STRIKE_FIRST;
        let blockers = [8, 9]
            .map(|sq| summon_token_at(&mut state, "Hellhounds", 0, sq, Region::Surface).unwrap());
        let chains = state.alloc_id();
        state.artifacts.push(Artifact {
            id: chains,
            card: card("Chains of Prometheus"),
            owner: 0,
            controller: 0,
            sq: 0,
            region: Region::Surface,
            carried_by: None,
            tapped: false,
            facing: 0,
        });
        let mut records = Vec::new();
        let mut record = |state: &mut GameState, action| {
            #[cfg(feature = "serde")]
            {
                let value = sorcery_engine::ecs::snapshot::attempt_for_parity(
                    state,
                    records.len() + 1,
                    0,
                    action,
                    &AmbushDraw,
                );
                assert_eq!(value["result"]["variant"], "Advanced");
                records.push(value.to_string());
            }
            #[cfg(not(feature = "serde"))]
            {
                apply(state, 0, action, &AmbushDraw).unwrap();
                records.push(format!("{:?}", expand_actions_with(state, 0, &AmbushDraw)));
            }
        };

        let cast = from_cemetery(&state, 0);
        record(&mut state, cast);
        record(&mut state, step(mover, 6, Region::Surface));
        let taps = blockers.map(|unit_id| Action::ChooseUnit { unit_id });
        assert_eq!(expand_actions_with(&state, 0, &AmbushDraw), taps);
        assert!(state.players[0].banished.is_empty());
        assert_eq!(state.available_mana(0), 2);
        assert_eq!(state.players[0].hand.as_slice(), [card("Zap!")]);
        record(&mut state, taps[1]);
        assert!(!state.has_pending_response());
        assert_eq!(state.players[0].banished, [second_wind]);
        assert_eq!(state.available_mana(0), 2);
        assert!(state.unit_index(mover).is_none());
        assert_eq!(
            state.units[state.unit_index(mummy).unwrap()].region,
            Region::Surface
        );
        records
    });
    assert_eq!(first, replay);
}

#[test]
fn cemetery_cast_follows_swapped_pile_and_banishes_for_the_physical_owner() {
    let mut s = realm();
    s.gain_mana(0, 4);
    let crows = card("Murder of Crows");
    let other = card("Foot Soldier");
    s.players[0].cemetery.push(other);
    s.players[1].cemetery.push(crows);
    let action = from_cemetery(&s, 0);
    assert!(!s.actions(Player::P0).contains(&action));
    s.sites[18] = Some(Site::played(card("Mismanaged Mortuary"), 1, 18));
    assert!(s.actions(Player::P0).contains(&action));
    assert_eq!(sorcery_engine::engine::offered_spell(&s, 0, action), Some(crows));
    s.apply(Player::P0, action).unwrap();
    assert_eq!(s.players[0].cemetery.as_slice(), [other]);
    assert!(s.players[1].cemetery.is_empty());
    assert_eq!(s.players[1].banished, [crows]);
    assert!(s.players[0].banished.is_empty());
}
