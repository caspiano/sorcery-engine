use sorcery_engine::session::Player;
use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::cards::card_by_name;
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format, DamageOrigin};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn realm() -> GameState {
    realm_with_driver()
}

fn realm_with_driver() -> GameState {
    let deck = || DeckSpec { collection: vec![], avatar: card_by_name("Avatar of Fire").unwrap(), spellbook: vec![], atlas: vec![] };
    let mut state = create_game_in_format(
        [deck(), deck()], 1, 0, GameFormat::Constructed,     );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() { *site = Some(Site::played(card_by_name("Active Volcano").unwrap(), 0, sq as u8)); }
    state.players[0].hand.push(card_by_name("Firebolts").unwrap());
    let enemy = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[enemy].sq = 19;
    state
}
fn act(state: &mut GameState, action: Action) {
    apply_action_with::<false, _>(state, 0, action, &StaticScriptRegistry::build(), &mut vec![]).unwrap();
}

fn projectile_attempt(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &impl sorcery_engine::effects::ScriptRegistry,
    history: &mut Vec<String>,
) {
    #[cfg(feature = "serde")]
    {
        let step = history.len() + 1;
        let record = sorcery_engine::ecs::snapshot::attempt_for_parity(state, step, player, action, registry);
        assert_eq!(record["result"]["variant"], "Advanced", "{action:?}: {}", record["result"]);
        history.push(record.to_string());
    }
    #[cfg(not(feature = "serde"))]
    {
        let mut trace = Vec::new();
        apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
        let offers = [0, 1].map(|seat| sorcery_engine::actions::expand_actions_with(state, seat, registry));
        history.push(format!("{trace:?} {offers:?}"));
    }
}

fn barrage_realm() -> GameState {
    barrage_realm_with_driver()
}

fn barrage_realm_with_driver() -> GameState {
    let mut state = realm_with_driver();
    state.players[0].hand[0] = card_by_name("Arcane Barrage").unwrap();
    for sq in 0..3 {
        state.sites[sq] = Some(Site::played(card_by_name("Spire").unwrap(), 0, sq as u8));
    }
    state
}

fn place_bells(state: &mut GameState, sq: u8, region: Region) {
    let id = state.alloc_id();
    state.artifacts.push(sorcery_engine::state::Artifact {
        id, card: card_by_name("Maddening Bells").unwrap(), owner: 1, controller: 1,
        sq, region, carried_by: None, tapped: false, facing: 0,
    });
}

#[test]
fn maddening_bells_tax_each_nearby_caster_and_ignore_the_target_location() {
    use sorcery_engine::actions::expand_actions_with;

    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let spell = card_by_name("Zap!").unwrap();
    let target = summon_token_at(&mut state, "Bosk Troll", 1, 17, Region::Surface).unwrap();
    let wizard = summon_token_at(&mut state, "Apprentice Wizard", 0, 16, Region::Surface).unwrap();
    state.players[0].hand[0] = spell;
    for site in state.sites.iter_mut().flatten() {
        site.controller = 1;
    }
    state.sites[2] = Some(Site::played(card_by_name("Spire").unwrap(), 0, 2));
    for (sq, region) in [(3, Region::Surface), (7, Region::Surface), (2, Region::Underground)] {
        place_bells(&mut state, sq, region);
    }
    let cast = |caster_id| Action::CastMagic {
        hand_idx: 0, caster_id, target_sq: Some(17), target_unit: Some(target),
    };
    let registry = StaticScriptRegistry::build();
    let options = expand_actions_with(&state, 0, &registry);
    assert!(options.contains(&cast(wizard)));
    assert!(!options.contains(&cast(avatar)));
    assert!(apply_action_with::<false, _>(&mut state, 0, cast(avatar), &registry, &mut Vec::new()).is_err());
    assert_eq!(state.players[0].hand.as_slice(), [spell]);
    assert_eq!(state.available_mana(0), 1);
    state.gain_mana(0, 4);
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast(avatar)));
    act(&mut state, cast(avatar));
    assert_eq!(state.available_mana(0), 0);
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 1);
}

#[test]
fn maddening_bells_apply_to_movement_spells_and_leave_x_separate_from_mana_paid() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = barrage_realm();
    let caster_id = state.players[0].avatar_unit_id;
    let registry = StaticScriptRegistry::build();
    place_bells(&mut state, 3, Region::Surface);
    let mana = state.available_mana(0);
    let cast = |x| Action::CastMagicWithX { hand_idx: 0, caster_id, x };
    let legal = expand_actions_with(&state, 0, &registry);
    assert!(legal.contains(&cast(mana - 2)));
    assert!(!legal.contains(&cast(mana - 1)));
    let mut zero = state.clone();
    act(&mut zero, cast(0));
    assert_eq!(zero.available_mana(0), mana - 2);
    assert!(!zero.has_pending_response());

    state.players[0].hand[0] = card_by_name("Windblast").unwrap();
    let windblast = Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id,
        target: CastTarget::Movement(MovementTarget::Direction(East)),
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&windblast));
    act(&mut state, windblast);
    assert_eq!(state.available_mana(0), mana - 4);
}

#[test]
fn underground_maddening_bells_tax_river_of_flame_even_if_it_casts_at_the_surface() {
    use sorcery_engine::actions::expand_actions_with;

    let mut state = realm();
    state.sites[10] = Some(Site::played(card_by_name("River of Flame").unwrap(), 0, 10));
    state.sites[11] = Some(Site::played(card_by_name("Stream").unwrap(), 0, 11));
    place_bells(&mut state, 15, Region::Underground);
    place_bells(&mut state, 11, Region::Underwater);
    let mana = state.available_mana(0);
    let printed = u16::from(state.players[0].hand[0].def().cost.unwrap());
    let cast = |region| Action::CastSiteMagic { hand_idx: 0, sq: 10, region, target_sq: None };
    for submerged in [false, true] {
        let mut board = state.clone();
        let subsurface = if submerged {
            board.flood_site(10, 0);
            Region::Underwater
        } else {
            Region::Underground
        };
        for region in [Region::Surface, subsurface] {
            let mut branch = board.clone();
            assert!(expand_actions_with(&branch, 0, &StaticScriptRegistry::build()).contains(&cast(region)));
            act(&mut branch, cast(region));
            assert_eq!(branch.available_mana(0), mana - printed - 2);
        }
    }
}

#[test]
fn maddening_bells_tax_implicit_avatar_casts_far_from_the_destination() {
    use sorcery_engine::actions::expand_actions_with;

    let mut state = realm();
    let valley = card_by_name("Valley").unwrap();
    state.sites[0] = Some(Site::played(valley, 0, 0));
    state.sites[1] = Some(Site::played(valley, 0, 1));
    place_bells(&mut state, 3, Region::Surface);
    let mana = state.available_mana(0);
    let registry = StaticScriptRegistry::build();
    let casts = [
        ("Field Laborers", Action::CastMinion { hand_idx: 0, sq: 18, region: Region::Surface }),
        ("Sword and Shield", Action::CastArtifact { hand_idx: 0, sq: 18, region: Region::Surface }),
    ];
    for (name, cast) in casts {
        let mut branch = state.clone();
        let spell = card_by_name(name).unwrap();
        branch.players[0].hand[0] = spell;
        assert!(expand_actions_with(&branch, 0, &registry).contains(&cast));
        act(&mut branch, cast);
        assert_eq!(branch.available_mana(0), mana - u16::from(spell.def().cost.unwrap()) - 2);
    }
}

#[test]
fn arcane_barrage_declares_x_and_pays_court_surcharge_without_shooting_extra() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = barrage_realm();
    let spell = state.players[0].hand[0];
    let caster_id = state.players[0].avatar_unit_id;
    state.sites[10] = Some(Site::played(card_by_name("Court of Equity").unwrap(), 1, 10));
    let mana = state.available_mana(0);
    let registry = StaticScriptRegistry::build();
    let cast = |x| Action::CastMagicWithX { hand_idx: 0, caster_id, x };
    let legal = expand_actions_with(&state, 0, &registry);
    assert!(legal.contains(&cast(0)));
    assert!(legal.contains(&cast(mana - 1)));
    assert!(!legal.contains(&cast(mana)));
    let legacy = Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None };
    assert!(!legal.contains(&legacy));
    for invalid in [legacy, cast(mana), cast(u16::MAX)] {
        assert!(apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut Vec::new()).is_err());
        assert_eq!(state.available_mana(0), mana);
        assert_eq!(state.players[0].hand.as_slice(), [spell]);
    }
    let mut zero = state.clone();
    act(&mut zero, cast(0));
    assert_eq!(zero.available_mana(0), mana - 1);
    assert!(!zero.has_pending_response());
    assert!(zero.players[0].cemetery.contains(&spell));

    let target = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    act(&mut state, cast(1));
    assert_eq!(state.available_mana(0), mana - 2);
    act(&mut state, Action::ChooseDirection { direction: East });
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 1);
    assert!(state.players[0].cemetery.contains(&spell));
}

#[test]
fn arcane_barrage_resolves_ward_death_and_ironclad_in_one_direction() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::effects::HookKind;
    use sorcery_engine::engine::DamagePrevention::{Reduction, Ward};
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = barrage_realm();
    let caster_id = state.players[0].avatar_unit_id;
    let enemy = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[enemy].sq = 4;
    state.units[enemy].card = card_by_name("Ironclad").unwrap();
    state.units[enemy].ward = true;
    let blocker = summon_token_at(&mut state, "Foot Soldier", 1, 3, Region::Surface).unwrap();
    let index = state.unit_index(blocker).unwrap();
    state.units[index].ward = true;
    act(&mut state, Action::CastMagicWithX { hand_idx: 0, caster_id, x: 5 });
    let mut trace = Vec::new();
    let registry = StaticScriptRegistry::build();
    apply_action_with::<true, _>(&mut state, 0, Action::ChooseDirection { direction: East }, &registry, &mut trace).unwrap();
    let unit_id = state.players[1].avatar_unit_id;
    let choices = [Ward, Reduction].map(|effect| Action::ChooseDamagePrevention { unit_id, effect });
    for _ in 0..3 {
        assert_eq!(expand_actions_with(&state, 1, &registry), choices);
        apply_action_with::<true, _>(&mut state, 1, choices[1], &registry, &mut trace).unwrap();
    }
    let hits: Vec<_> = trace
        .iter()
        .filter(|&hit| matches!(hit.hook_kind, HookKind::ProjectileHit { .. }))
        .map(|hit| hit.card.def().name)
        .collect();
    assert_eq!(
        hits,
        [
            "Foot Soldier",
            "Foot Soldier",
            "Ironclad",
            "Ironclad",
            "Ironclad"
        ]
    );
    assert!(state.unit_index(blocker).is_none());
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
    assert!(state.avatar_of(1).unwrap().ward);
    assert!(!state.has_pending_response());
}

#[test]
fn arcane_barrage_shots_heal_between_impacts_on_seirawan_hydra() {
    use sorcery_engine::effects::deal_damage_from;
    use sorcery_engine::engine::check_state_based;
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = barrage_realm();
    let caster_id = state.players[0].avatar_unit_id;
    let hydra = summon_token_at(&mut state, "Seirawan Hydra", 1, 3, Region::Surface).unwrap();
    act(&mut state, Action::CastMagicWithX { hand_idx: 0, caster_id, x: 6 });
    act(&mut state, Action::ChooseDirection { direction: East });
    let index = state.unit_index(hydra).expect("the Hydra heals between shots");
    assert_eq!(state.units[index].damage, 0);

    let source = card_by_name("Bosk Troll").unwrap();
    deal_damage_from(&mut state, source, [(hydra, 3), (hydra, 3)]);
    check_state_based(&mut state);
    assert!(state.unit_index(hydra).is_none());
}

#[test]
fn arcane_barrage_accepts_x_above_a_byte() {
    barrage_above_a_byte();
}

fn barrage_above_a_byte() {
    use sorcery_engine::grid::CardinalDirection::North;

    let mut state = barrage_realm_with_driver();
    let caster_id = state.players[0].avatar_unit_id;
    state.gain_mana(0, 255);
    state.gain_mana(0, 50);
    let mana = state.available_mana(0);
    act(&mut state, Action::CastMagicWithX { hand_idx: 0, caster_id, x: 300 });
    assert_eq!(state.available_mana(0), mana - 300);
    act(&mut state, Action::ChooseDirection { direction: North });
    assert!(!state.has_pending_response());
}

#[test]
fn ranged_hits_one_unit_at_the_first_impact_without_retaliation() {
    ranged_hits_one_unit();
}

fn ranged_hits_one_unit() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = realm_with_driver();
    let archer = summon_token_at(&mut state, "Kite Archer", 0, 2, Region::Surface).unwrap();
    let ally = summon_token_at(&mut state, "Bosk Troll", 0, 3, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    let farther = summon_token_at(&mut state, "Bosk Troll", 1, 4, Region::Surface).unwrap();
    let shoot = Action::ShootRanged { unit_id: archer, direction: East };
    let registry = StaticScriptRegistry::build();
    assert!(!expand_actions_with(&state, 0, &registry).contains(&shoot));
    assert!(apply_action_with::<false, _>(&mut state, 0, shoot, &registry, &mut vec![]).is_err());
    state.turn += 1;
    assert!(expand_actions_with(&state, 0, &registry).contains(&shoot));
    act(&mut state, shoot);
    let hit = |unit_id| Action::ChooseProjectileHit { unit_id };
    assert_eq!(expand_actions_with(&state, 0, &registry), [hit(ally), hit(enemy)]);
    act(&mut state, hit(enemy));
    let archer = &state.units[state.unit_index(archer).unwrap()];
    assert!(archer.tapped);
    assert_eq!(archer.damage, 0);
    assert_eq!(state.units[state.unit_index(enemy).unwrap()].damage, 2);
    assert_eq!(state.units[state.unit_index(ally).unwrap()].damage, 0);
    assert_eq!(state.units[state.unit_index(farther).unwrap()].damage, 0);
    assert!(!state.players[0].cemetery.contains(&archer.card));
    act(&mut state, Action::ChooseStep { dest: None });
    assert!(!state.has_pending_response());
}

#[test]
fn bow_and_hills_extend_ranged_without_stacking_the_base_ranges() {
    use sorcery_engine::grid::CardinalDirection::East;
    use sorcery_engine::state::Artifact;

    let mut state = realm();
    let archer = summon_token_at(&mut state, "Kite Archer", 0, 5, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Bosk Troll", 1, 9, Region::Surface).unwrap();
    state.turn += 1;
    let bow = state.alloc_id();
    state.artifacts.push(Artifact {
        id: bow, card: card_by_name("Fail-not Bow").unwrap(), owner: 0, controller: 0,
        sq: 5, region: Region::Surface, carried_by: Some(archer), tapped: false, facing: 0,
    });
    let shoot = Action::ShootRanged { unit_id: archer, direction: East };
    let mut without_hills = state.clone();
    act(&mut without_hills, shoot);
    assert_eq!(without_hills.units[without_hills.unit_index(enemy).unwrap()].damage, 0);

    state.sites[5] = Some(Site::played(card_by_name("Vantage Hills").unwrap(), 1, 5));
    let mut silenced_site = state.clone();
    silenced_site.sites[5].as_mut().unwrap().silenced = true;
    act(&mut silenced_site, shoot);
    assert_eq!(silenced_site.units[silenced_site.unit_index(enemy).unwrap()].damage, 0);
    act(&mut state, shoot);
    assert_eq!(state.units[state.unit_index(enemy).unwrap()].damage, 2);
}

#[test]
fn truesight_crossbow_grants_ranged_and_a_strike_against_stealth_breaks_ward() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::effects::HookKind;
    use sorcery_engine::grid::CardinalDirection::East;
    use sorcery_engine::state::Artifact;

    let mut state = realm();
    let shooter = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let shooter_index = state.unit_index(shooter).unwrap();
    let target = state.unit_index(enemy).unwrap();
    state.units[shooter_index].silenced = true;
    state.units[target].stealth = true;
    state.units[target].ward = true;
    state.turn += 1;
    let shoot = Action::ShootRanged { unit_id: shooter, direction: East };
    let registry = StaticScriptRegistry::build();
    assert!(!expand_actions_with(&state, 0, &registry).contains(&shoot));
    let crossbow = state.alloc_id();
    state.artifacts.push(Artifact {
        id: crossbow, card: card_by_name("Truesight Crossbow").unwrap(), owner: 0, controller: 0,
        sq: 2, region: Region::Surface, carried_by: Some(shooter), tapped: false, facing: 0,
    });
    assert!(expand_actions_with(&state, 0, &registry).contains(&shoot));
    let mut trace = Vec::new();
    apply_action_with::<true, _>(&mut state, 0, shoot, &registry, &mut trace).unwrap();
    assert_eq!(state.units[target].damage, 0);
    assert!(!state.units[target].ward);
    let source = state.units[shooter_index].card;
    assert!(trace.iter().any(|event| event.hook_kind == (HookKind::ProjectileHit { source })));
}

#[test]
fn ranged_strike_breaks_a_lance_even_when_ward_prevents_the_hit() {
    use sorcery_engine::grid::CardinalDirection::East;
    use sorcery_engine::state::Artifact;

    let mut state = realm();
    let lance = card_by_name("Lance").unwrap();
    let shooter = summon_token_at(&mut state, "Blue Knight", 0, 2, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Atlas Wanderers", 1, 3, Region::Surface).unwrap();
    state.turn += 1;
    let crossbow = state.alloc_id();
    state.artifacts.push(Artifact {
        id: crossbow, card: card_by_name("Truesight Crossbow").unwrap(), owner: 0, controller: 0,
        sq: 2, region: Region::Surface, carried_by: Some(shooter), tapped: false, facing: 0,
    });
    let shoot = Action::ShootRanged { unit_id: shooter, direction: East };
    let mut warded = state.clone();
    let index = warded.unit_index(target).unwrap();
    warded.units[index].ward = true;
    act(&mut warded, shoot);
    assert!(!warded.units[index].ward);
    assert_eq!(warded.units[index].damage, 0);
    assert!(!warded.artifacts.iter().any(|artifact| artifact.card == lance));
    act(&mut state, shoot);
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 4);
    assert!(!state.artifacts.iter().any(|artifact| artifact.card == lance));
}

#[test]
fn arbalest_counts_distinct_traits_on_the_unit_hit() {
    use sorcery_engine::cards::Keywords;
    use sorcery_engine::grid::CardinalDirection::East;
    use sorcery_engine::state::Artifact;

    let mut state = realm();
    let shooter = summon_token_at(&mut state, "Kite Archer", 0, 2, Region::Surface).unwrap();
    let frog = summon_token_at(&mut state, "Frog (Blue)", 1, 3, Region::Surface).unwrap();
    let index = state.unit_index(frog).unwrap();
    state.units[index].power_mod = 12;
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER | Keywords::BURROWING | Keywords::VOIDWALK;
    state.persecutor_brands = vec![frog];
    state.turn += 1;
    for (name, player, sq, bearer) in [
        ("Peacemaker Arbalest", 0, 2, shooter),
        ("Treasure", 1, 3, frog),
        ("Treasure", 1, 3, frog),
    ] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id, card: card_by_name(name).unwrap(), owner: player, controller: player, sq,
            region: Region::Surface, carried_by: Some(bearer), tapped: false, facing: 0,
        });
    }
    act(&mut state, Action::ShootRanged { unit_id: shooter, direction: East });
    assert_eq!(state.units[state.unit_index(frog).unwrap()].damage, 9);
}

#[test]
fn lava_salamander_prevents_fire_magic_without_spending_ward() {
    use sorcery_engine::engine::DamagePrevention;
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    let salamander = summon_token_at(&mut state, "Lava Salamander", 1, 3, Region::Surface).unwrap();
    let striker = summon_token_at(&mut state, "Ignis Rex", 0, 4, Region::Surface).unwrap();
    let index = state.unit_index(salamander).unwrap();
    state.units[index].ward = true;
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, Action::ChooseDirection { direction: East });
    for _ in 0..3 {
        apply_action_with::<false, _>(
            &mut state,
            1,
            Action::ChooseDamagePrevention { unit_id: salamander, effect: DamagePrevention::Immunity },
            &StaticScriptRegistry::build(),
            &mut vec![],
        ).unwrap();
    }
    assert!(state.units[index].ward);
    assert_eq!(state.units[index].damage, 0);

    sorcery_engine::engine::strike_unit(&mut state, striker, salamander);
    assert!(!state.units[index].ward);
    assert_eq!(state.units[index].damage, 0);
}

#[test]
fn firebolts_asks_direction_after_cast() {
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    let _enemy = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    assert!(state.has_pending_response());
    assert!(!state.players[0].cemetery.contains(&card_by_name("Firebolts").unwrap()));
}

fn ice_shards_realm() -> GameState {
    ice_shards_realm_with_driver()
}

fn ice_shards_realm_with_driver() -> GameState {
    let mut state = realm_with_driver();
    state.players[0].hand[0] = card_by_name("Ice Shards").unwrap();
    state.sites[2] = Some(Site::played(card_by_name("Stream").unwrap(), 0, 2));
    state
}

#[test]
fn ice_lance_counts_empty_locations_and_does_not_damage_after_the_third() {
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = ice_shards_realm();
    let lance = card_by_name("Ice Lance").unwrap();
    state.players[0].hand[0] = lance;
    let caster_id = state.players[0].avatar_unit_id;
    let index = state.unit_index(caster_id).unwrap();
    state.units[index].sq = 5;
    let origin_ally = summon_token_at(&mut state, "Bosk Troll", 0, 5, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
    let third = summon_token_at(&mut state, "Bosk Troll", 1, 7, Region::Surface).unwrap();
    let fourth = summon_token_at(&mut state, "Bosk Troll", 1, 8, Region::Surface).unwrap();

    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, Action::ChooseDirection { direction: East });
    let offers = state.actions(Player::P0);
    let forged = Action::ChooseDamage { origin: DamageOrigin::Unit(caster_id), deal: true };
    assert!(state.apply(Player::P0, forged).is_err());
    assert_eq!(state.actions(Player::P0), offers);
    let mut skip = state.clone();
    act(&mut skip, Action::ChooseDamage { origin: DamageOrigin::Projectile, deal: false });
    act(&mut skip, Action::ChooseDamage { origin: DamageOrigin::Projectile, deal: true });
    assert_eq!(skip.units[skip.unit_index(second).unwrap()].damage, 0);
    assert_eq!(skip.units[skip.unit_index(third).unwrap()].damage, 1);
    assert!(!skip.has_pending_response());

    act(&mut state, Action::ChooseDamage { origin: DamageOrigin::Projectile, deal: true });
    act(&mut state, Action::ChooseDamage { origin: DamageOrigin::Projectile, deal: true });
    for (id, damage) in [(origin_ally, 0), (second, 2), (third, 1), (fourth, 0)] {
        assert_eq!(state.units[state.unit_index(id).unwrap()].damage, damage);
    }
    assert!(state.players[0].cemetery.contains(&lance));
    assert!(!state.has_pending_response());
}

#[test]
fn ice_lance_resolves_a_deathrite_before_the_next_damage_choice() {
    let [first, replay] = [ice_lance_settles_before_the_next_damage_choice(), ice_lance_settles_before_the_next_damage_choice()];
    assert_eq!(first, replay);
}

fn ice_lance_settles_before_the_next_damage_choice() -> Vec<String> {
    use sorcery_engine::cards::CardId;
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, deal_damage_simultaneously};
    use sorcery_engine::grid::CardinalDirection::East;

    fn ward_next_unit(state: &mut GameState, _: &EffectCtx) {
        state.units.iter_mut().find(|unit| unit.sq == 6).unwrap().ward = true;
        let wizards: Vec<_> = state.units.iter()
            .filter(|unit| unit.card.def().name == "Apprentice Wizard")
            .map(|unit| unit.id).collect();
        deal_damage_simultaneously(state, &wizards, 5);
    }
    fn noop(_: &mut GameState, _: &EffectCtx) {}
    struct Registry;
    impl ScriptRegistry for Registry {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Foot Soldier" => Some(ward_next_unit),
                "Apprentice Wizard" => Some(noop),
                _ => None,
            }
        }
    }

    let mut state = ice_shards_realm_with_driver();
    let lance = card_by_name("Ice Lance").unwrap();
    state.players[0].hand[0] = lance;
    let caster_id = state.players[0].avatar_unit_id;
    let index = state.unit_index(caster_id).unwrap();
    state.units[index].sq = 5;
    let first = summon_token_at(&mut state, "Foot Soldier", 1, 5, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
    let third = summon_token_at(&mut state, "Bosk Troll", 1, 7, Region::Surface).unwrap();
    let wizards = [10, 11].map(|sq| summon_token_at(&mut state, "Apprentice Wizard", 1, sq, Region::Surface).unwrap());
    let mut history = Vec::new();
    let mut act = |state: &mut GameState, player, action| {
        projectile_attempt(state, player, action, &Registry, &mut history);
    };
    act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, 0, Action::ChooseDirection { direction: East });
    let damage = Action::ChooseDamage { origin: DamageOrigin::Projectile, deal: true };
    #[cfg(feature = "serde")]
    let before = sorcery_engine::ecs::snapshot::capture(&state);
    act(&mut state, 0, damage);
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.pending_projectile_source(), Some(lance));
    #[cfg(feature = "serde")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let stack = snapshot["death_flow"]["frames"]["driver"]["stack"].as_array().unwrap();
        assert_eq!(stack[0]["id"], before["projectile"]["frame"]["decision"]["owner"]);
        assert_eq!(stack[0]["payload"]["fields"]["piercing"]["next_damage"], 1);
        assert_eq!(stack.last().unwrap()["payload"]["variant"], "Wave");
    }
    act(&mut state, 1, Action::OrderDeathrite { unit_id: wizards[1] });
    assert!(state.unit_index(first).is_none());
    assert!(state.units[state.unit_index(second).unwrap()].ward);
    assert!(!state.players[0].cemetery.contains(&lance));
    #[cfg(feature = "serde")]
    {
        let after = sorcery_engine::ecs::snapshot::capture(&state);
        assert_eq!(after["projectile"]["frame"]["decision"]["owner"], before["projectile"]["frame"]["decision"]["owner"]);
        assert_ne!(after["projectile"]["frame"]["decision"]["id"], before["projectile"]["frame"]["decision"]["id"]);
    }
    act(&mut state, 0, damage);
    let target = &state.units[state.unit_index(second).unwrap()];
    assert_eq!(target.damage, 0);
    assert!(!target.ward);
    act(&mut state, 0, damage);
    assert_eq!(state.units[state.unit_index(third).unwrap()].damage, 1);
    assert_eq!(state.players[0].cemetery.iter().filter(|&&card| card == lance).count(), 1);
    assert!(!state.has_pending_response());
    history
}

#[test]
fn heat_ray_selects_one_hit_per_location_and_stops_at_a_region_boundary() {
    heat_ray_piercing_choices();
}

fn heat_ray_piercing_choices() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = realm_with_driver();
    let ray = card_by_name("Heat Ray").unwrap();
    state.players[0].hand[0] = ray;
    state.sites[5] = Some(Site::played(card_by_name("River of Flame").unwrap(), 0, 5));
    state.sites[8] = None;
    let phoenix = summon_token_at(&mut state, "Askelon Phoenix", 1, 5, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Bosk Troll", 0, 6, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
    let behind = summon_token_at(&mut state, "Bosk Troll", 1, 7, Region::Surface).unwrap();
    let across = summon_token_at(&mut state, "Bosk Troll", 1, 9, Region::Surface).unwrap();
    let cast = Action::CastSiteMagic { hand_idx: 0, sq: 5, region: Region::Surface, target_sq: None };
    let registry = StaticScriptRegistry::build();
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast));
    act(&mut state, cast);
    act(&mut state, Action::ChooseDirection { direction: East });
    let hit = |unit_id| Action::ChooseProjectileHit { unit_id };
    assert_eq!(expand_actions_with(&state, 0, &registry), [hit(first), hit(second)]);
    assert!(!state.players[0].cemetery.contains(&ray));
    assert_eq!(state.unit_attack(&state.units[state.unit_index(phoenix).unwrap()]), 4);
    act(&mut state, hit(second));
    for (id, damage) in [(first, 0), (second, 2), (behind, 2), (across, 0), (phoenix, 0)] {
        assert_eq!(state.units[state.unit_index(id).unwrap()].damage, damage);
    }
    assert_eq!(state.unit_attack(&state.units[state.unit_index(phoenix).unwrap()]), 5);
    assert!(state.players[0].cemetery.contains(&ray));
    assert!(!state.has_pending_response());
}

#[test]
fn heat_ray_damage_to_two_avatars_on_deaths_door_is_simultaneous() {
    heat_ray_simultaneous_avatar_damage();
}

fn heat_ray_simultaneous_avatar_damage() {
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = realm_with_driver();
    state.players[0].hand[0] = card_by_name("Heat Ray").unwrap();
    state.sites[5] = Some(Site::played(card_by_name("River of Flame").unwrap(), 0, 5));
    for player in 0..2 {
        let index = state.unit_index(state.players[player].avatar_unit_id).unwrap();
        let avatar = &mut state.realm.units[index];
        avatar.sq = 6 + player as u8;
        avatar.deaths_door = true;
        avatar.door_turn = state.turn - 1;
        avatar.life = 0;
    }
    act(&mut state, Action::CastSiteMagic { hand_idx: 0, sq: 5, region: Region::Surface, target_sq: None });
    act(&mut state, Action::ChooseDirection { direction: East });
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, None);
    assert!(!state.has_pending_response());
}

#[test]
fn ice_shards_can_change_direction_and_melts_before_the_third_step() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::effects::HookKind;
    use sorcery_engine::grid::CardinalDirection::{East, North};

    let mut state = ice_shards_realm();
    let ice_shards = state.players[0].hand[0];
    let caster_id = state.players[0].avatar_unit_id;
    let index = state.unit_index(caster_id).unwrap();
    state.units[index].sq = 6;
    let ally = summon_token_at(&mut state, "Bosk Troll", 0, 6, Region::Surface).unwrap();
    let at_two = summon_token_at(&mut state, "Foot Soldier", 1, 8, Region::Surface).unwrap();
    let at_three = summon_token_at(&mut state, "Bosk Troll", 1, 9, Region::Surface).unwrap();
    let north = summon_token_at(&mut state, "Bosk Troll", 1, 11, Region::Surface).unwrap();

    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    assert!(state.has_pending_response());
    assert!(!state.players[0].cemetery.contains(&ice_shards));

    let registry = StaticScriptRegistry::build();
    let mut trace = Vec::new();
    let mut shoot = |state: &mut GameState, direction| {
        apply_action_with::<true, _>(
            state, 0, Action::ChooseDirection { direction }, &registry, &mut trace,
        ).unwrap();
    };
    shoot(&mut state, East);
    assert!(state.unit_index(at_two).is_none());
    let second = Action::ChooseDirection { direction: North };
    assert!(expand_actions_with(&state, 0, &registry).contains(&second));
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    shoot(&mut state, North);
    assert_eq!(state.units[state.unit_index(north).unwrap()].damage, 1);
    assert!(!state.players[0].cemetery.contains(&ice_shards));

    shoot(&mut state, East);
    assert_eq!(state.units[state.unit_index(at_three).unwrap()].damage, 0);
    assert_eq!(state.units[state.unit_index(ally).unwrap()].damage, 0);
    assert!(state.players[0].cemetery.contains(&ice_shards));
    assert!(!state.has_pending_response());
    assert_eq!(trace.iter().filter(|hit| hit.hook_kind == (HookKind::ProjectileHit { source: ice_shards })).count(), 2);
}

#[test]
fn ice_shards_chooses_a_hit_before_asking_for_the_next_direction() {
    ice_shards_hit_before_direction();
}

fn ice_shards_hit_before_direction() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = ice_shards_realm_with_driver();
    let caster_id = state.players[0].avatar_unit_id;
    let first = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 0, 3, Region::Surface).unwrap();
    let farther = summon_token_at(&mut state, "Bosk Troll", 1, 4, Region::Surface).unwrap();
    let registry = StaticScriptRegistry::build();
    let shoot = Action::ChooseDirection { direction: East };
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, shoot);
    let hit = |unit_id| Action::ChooseProjectileHit { unit_id };
    let choices = expand_actions_with(&state, 0, &registry);
    assert_eq!(choices, [hit(first), hit(second)]);
    for invalid in [shoot, hit(farther), hit(caster_id)] {
        let before = format!("{state:?}");
        assert!(apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut vec![]).is_err());
        assert_eq!(format!("{state:?}"), before);
    }
    act(&mut state, hit(first));
    assert_eq!(state.units[state.unit_index(first).unwrap()].damage, 1);
    assert_eq!(state.units[state.unit_index(second).unwrap()].damage, 0);
    assert!(expand_actions_with(&state, 0, &registry).contains(&shoot));
}

#[test]
fn phoenix_replaces_each_firebolt_before_ward_damage_prevention() {
    use sorcery_engine::grid::CardinalDirection;

    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    let phoenix = summon_token_at(&mut state, "Askelon Phoenix", 1, 3, Region::Surface).unwrap();
    let index = state.unit_index(phoenix).unwrap();
    state.units[index].ward = true;
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, Action::ChooseDirection { direction: CardinalDirection::East });
    assert_eq!(state.units[index].damage, 0);
    assert_eq!(state.unit_attack(&state.units[index]), 7);
    assert!(state.units[index].ward);
    act(&mut state, Action::EndTurn);
    assert_eq!(state.unit_attack(&state.units[index]), 4);
}

#[test]
fn river_of_flame_casts_firebolts_from_its_declared_region() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::grid::CardinalDirection;

    let mut state = realm();
    state.sites[7] = Some(Site::played(card_by_name("River of Flame").unwrap(), 0, 7));
    let surface = summon_token_at(&mut state, "Bosk Troll", 1, 8, Region::Surface).unwrap();
    let blocker = summon_token_at(&mut state, "Sewer Rats", 1, 8, Region::Underground).unwrap();
    let behind = summon_token_at(&mut state, "Cave Trolls", 1, 9, Region::Underground).unwrap();
    let cast = Action::CastSiteMagic {
        hand_idx: 0,
        sq: 7,
        region: Region::Underground,
        target_sq: None,
    };
    let registry = StaticScriptRegistry::build();
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast));
    act(&mut state, cast);
    let firebolts = card_by_name("Firebolts").unwrap();
    assert!(!state.players[0].cemetery.contains(&firebolts));
    act(&mut state, Action::ChooseDirection { direction: CardinalDirection::East });
    assert!(state.unit_index(blocker).is_none());
    assert_eq!(state.units[state.unit_index(behind).unwrap()].damage, 2);
    assert_eq!(state.units[state.unit_index(surface).unwrap()].damage, 0);
    assert!(!state.has_pending_response());
    assert!(state.players[0].cemetery.contains(&firebolts));
}

#[test]
fn shots_hit_nearest_unit_then_the_next_friendly_unit() {
    use sorcery_engine::grid::CardinalDirection;
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    let first = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let behind = summon_token_at(&mut state, "Bosk Troll", 0, 4, Region::Surface).unwrap();
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, Action::ChooseDirection { direction: CardinalDirection::East });
    assert!(state.unit_index(first).is_none());
    assert_eq!(state.units[state.unit_index(behind).unwrap()].damage, 1);
    assert!(!state.has_pending_response());
    assert!(state.players[0].cemetery.contains(&card_by_name("Firebolts").unwrap()));
}

#[test]
fn ties_allow_a_new_choice_for_each_bolt() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::grid::CardinalDirection;
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    let a = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    let b = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, Action::ChooseDirection { direction: CardinalDirection::East });
    assert!(expand_actions_with(&state, 0, &StaticScriptRegistry::build()).contains(&Action::ChooseProjectileHit { unit_id: a }));
    act(&mut state, Action::ChooseProjectileHit { unit_id: a });
    act(&mut state, Action::ChooseProjectileHit { unit_id: b });
    act(&mut state, Action::ChooseProjectileHit { unit_id: a });
    assert_eq!(state.units[state.unit_index(a).unwrap()].damage, 2);
    assert_eq!(state.units[state.unit_index(b).unwrap()].damage, 1);
    assert!(!state.has_pending_response());
}

#[test]
fn stealth_region_boundary_and_ward_affect_each_shot() {
    use sorcery_engine::grid::CardinalDirection;
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    let hidden = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    let index = state.unit_index(hidden).unwrap();
    state.units[index].stealth = true;
    let visible = summon_token_at(&mut state, "Bosk Troll", 1, 4, Region::Surface).unwrap();
    let index = state.unit_index(visible).unwrap();
    state.units[index].ward = true;
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, Action::ChooseDirection { direction: CardinalDirection::East });
    assert_eq!(state.units[state.unit_index(hidden).unwrap()].damage, 0);
    assert_eq!(state.units[state.unit_index(visible).unwrap()].damage, 2);
    assert!(!state.units[state.unit_index(visible).unwrap()].ward);
}

#[test]
fn next_bolt_waits_for_nested_deathrite_order() {
    let [first, replay] = [firebolts_forks_after_nested_deathrites(), firebolts_forks_after_nested_deathrites()];
    assert_eq!(first, replay);
}

fn firebolts_forks_after_nested_deathrites() -> Vec<String> {
    use sorcery_engine::cards::CardId;
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, deal_damage_simultaneously};
    use sorcery_engine::grid::CardinalDirection;
    fn kill_wizards(state: &mut GameState, _: &EffectCtx) {
        let ids: Vec<_> = state.units.iter().filter(|u| u.card.def().name == "Apprentice Wizard").map(|u| u.id).collect();
        deal_damage_simultaneously(state, &ids, 5);
    }
    fn draw_card(state: &mut GameState, ctx: &EffectCtx) {
        sorcery_engine::engine::draw_spellbook(state, ctx.controller, 1);
    }
    struct Registry;
    impl ScriptRegistry for Registry {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name { "Field Laborers" => Some(kill_wizards), "Apprentice Wizard" => Some(draw_card), _ => None }
        }
    }
    let mut state = realm_with_driver();
    state.players[1].spellbook.extend([card_by_name("Zap!").unwrap(); 2]);
    let caster_id = state.players[0].avatar_unit_id;
    let first = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let behind = [0, 1].map(|owner| {
        summon_token_at(&mut state, "Bosk Troll", owner, 4, Region::Surface).unwrap()
    });
    let a = summon_token_at(&mut state, "Apprentice Wizard", 1, 10, Region::Surface).unwrap();
    let _b = summon_token_at(&mut state, "Apprentice Wizard", 1, 11, Region::Surface).unwrap();
    let mut history = Vec::new();
    let mut act = |state: &mut GameState, player, action| {
        projectile_attempt(state, player, action, &Registry, &mut history);
    };
    act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    #[cfg(feature = "serde")]
    let cast = sorcery_engine::ecs::snapshot::capture(&state);
    act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::East });
    assert!(state.unit_index(first).is_some());
    assert_eq!(behind.map(|id| state.units[state.unit_index(id).unwrap()].damage), [0, 0]);
    assert_eq!(state.action_player(), 1);
    let spell = card_by_name("Firebolts").unwrap();
    assert!(!state.players[0].cemetery.contains(&spell));
    assert_eq!(state.pending_projectile_source(), Some(spell));
    #[cfg(feature = "serde")]
    {
        let suspended = sorcery_engine::ecs::snapshot::capture(&state);
        assert!(suspended["projectile"].is_null());
        let death = &suspended["death_flow"]["frames"]["driver"];
        let stack = death["stack"].as_array().unwrap();
        assert_eq!(stack[0]["id"], cast["projectile"]["frame"]["decision"]["owner"]);
        assert_eq!(stack[0]["payload"]["variant"], "Projectile");
        assert_eq!(stack[0]["payload"]["fields"]["remaining"], 1);
        assert_eq!(stack[0]["slot"]["fields"], stack[1]["id"]);
        assert_eq!(stack[1]["payload"]["variant"], "Settlement");
        assert_eq!(death["decision"]["owner"], stack.last().unwrap()["id"]);
    }
    let suspended = format!("{state:?}");
    assert!(apply_action_with::<true, _>(
        &mut state, 0, Action::ChooseProjectileHit { unit_id: behind[0] }, &Registry, &mut Vec::new(),
    ).is_err());
    assert_eq!(format!("{state:?}"), suspended);
    let mut terminal = state.clone();
    terminal.players[1].spellbook.clear();
    act(&mut terminal, 1, Action::OrderDeathrite { unit_id: a });
    assert_eq!(terminal.phase, Phase::Over);
    assert_eq!(terminal.winner, Some(0));
    assert!(!terminal.has_pending_response());
    assert_eq!(terminal.pending_projectile_source(), None);
    assert_eq!(terminal.players[0].cemetery.as_slice(), &[spell], "Frames");
    assert_eq!(behind.map(|id| terminal.units[terminal.unit_index(id).unwrap()].damage), [0, 0]);
    assert_eq!(format!("{state:?}"), suspended);
    act(&mut state, 1, Action::OrderDeathrite { unit_id: a });
    #[cfg(feature = "serde")]
    {
        let resumed = sorcery_engine::ecs::snapshot::capture(&state);
        let before = &cast["projectile"]["frame"]["decision"];
        let after = &resumed["projectile"]["frame"]["decision"];
        assert_eq!(after["owner"], before["owner"]);
        assert_ne!(after["id"], before["id"]);
    }
    let pending = format!("{state:?}");
    let mut reference = None;
    for (index, unit_id) in behind.into_iter().enumerate() {
        let mut clone = state.clone();
        act(&mut clone, 0, Action::ChooseProjectileHit { unit_id });
        let mut expected = [0, 0];
        expected[index] = 1;
        assert_eq!(behind.map(|id| clone.units[clone.unit_index(id).unwrap()].damage), expected);
        assert_eq!(clone.players[0].cemetery.iter().filter(|&&card| card == spell).count(), 1);
        assert!(!clone.has_pending_response());
        if index == 0 {
            reference = Some(format!("{clone:?}"));
        }
    }
    assert_eq!(format!("{state:?}"), pending);
    act(&mut state, 0, Action::ChooseProjectileHit { unit_id: behind[0] });
    assert_eq!(Some(format!("{state:?}")), reference);
    history
}

#[test]
fn projectile_does_not_cross_void_from_surface_and_hits_enemies_at_origin() {
    use sorcery_engine::grid::CardinalDirection;
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    let friendly = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Bosk Troll", 1, 2, Region::Surface).unwrap();
    let behind = summon_token_at(&mut state, "Bosk Troll", 1, 4, Region::Surface).unwrap();
    state.sites[3] = None;
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    act(&mut state, Action::ChooseDirection { direction: CardinalDirection::East });
    assert!(state.unit_index(enemy).is_none());
    assert_eq!(state.units[state.unit_index(friendly).unwrap()].damage, 0);
    assert_eq!(state.units[state.unit_index(behind).unwrap()].damage, 0);
}
