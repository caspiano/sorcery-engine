use sorcery_engine::engine::PreventionKind;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{
    observation::{Observation, observe_for_policy},
};
use sorcery_engine::effects::{HookKind, TraceHit, aura_mask_2x2, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{Aura, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(player: &str) -> GameState {
    let decks = std::array::from_fn(|seat| DeckSpec {
        avatar: card(if seat == 0 { player } else { "Avatar of Earth" }),
        atlas: Vec::new(),
        spellbook: Vec::new(),
        collection: Vec::new(),
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = if sq <= 2 { "Active Volcano" } else { "Valley" };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    state
}

fn act(
    state: &mut GameState,
    player: u8,
    action: Action,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    apply_action_with::<true, _>(state, player, action, &StaticScriptRegistry::build(), trace)
}

fn play(state: &mut GameState, name: &str, sq: u8, trace: &mut Vec<TraceHit>) {
    state.sites[sq as usize] = None;
    state.players[0].hand.push(card(name));
    let hand_idx = state.players[0].hand.len() - 1;
    act(state, 0, Action::AvatarPlaySite { hand_idx, sq }, trace).unwrap();
}

fn spring(sq: u8, target_unit: Option<u16>) -> Action {
    Action::SpringTrap {
        sq,
        target_sq: None,
        target_unit,
    }
}

fn view(state: &GameState, player: u8) -> Observation {
    observe_for_policy(
        state,
        player.try_into().unwrap(),
        &StaticScriptRegistry::build(),
    )
}

fn shot(direction: CardinalDirection, region: Region) -> Action {
    Action::ChooseTrapProjectile { direction, region }
}

#[test]
fn volcanic_eruption_uses_three_distinct_directions_across_both_regions() {
    use CardinalDirection::{East, North, West};

    let mut state = realm("Avatar of Earth");
    let mut trace = Vec::new();
    play(&mut state, "Volcanic Eruption", 6, &mut trace);
    let ally = summon_token_at(&mut state, "Bosk Troll", 0, 6, Region::Surface).unwrap();
    let east = summon_token_at(&mut state, "Bosk Troll", 1, 7, Region::Surface).unwrap();
    let west = summon_token_at(&mut state, "Bosk Troll", 1, 5, Region::Surface).unwrap();
    let below = summon_token_at(&mut state, "Cave Trolls", 1, 5, Region::Underground).unwrap();
    let north = [0, 1].map(|owner| {
        summon_token_at(&mut state, "Bosk Troll", owner, 11, Region::Surface).unwrap()
    });
    let mana = state.available_mana(0);
    act(&mut state, 0, spring(6, None), &mut trace).unwrap();
    assert_eq!(state.available_mana(0), mana - 2);
    assert_eq!(state.sites[6].unwrap().card, card("Volcanic Eruption"));
    let offers = view(&state, 0);
    assert_eq!(offers.visible_choices.len(), 8);
    assert!(view(&state, 1).visible_choices.is_empty());
    let forecasts = &offers.projectile.unwrap().trap_impacts;
    assert!(forecasts.contains(&(shot(East, Region::Surface), vec![east])));
    assert!(forecasts.contains(&(shot(West, Region::Underground), vec![below])));
    act(&mut state, 0, shot(East, Region::Surface), &mut trace).unwrap();
    let before = view(&state, 0);
    assert_eq!(before.visible_choices.len(), 6);
    assert!(act(&mut state, 0, shot(East, Region::Underground), &mut trace).is_err());
    assert!(act(&mut state, 0, shot(North, Region::Void), &mut trace).is_err());
    assert_eq!(view(&state, 0), before);
    act(&mut state, 0, shot(West, Region::Underground), &mut trace).unwrap();
    assert_eq!(view(&state, 0).visible_choices.len(), 4);
    act(&mut state, 0, shot(North, Region::Surface), &mut trace).unwrap();
    let ties = north.map(|unit_id| Action::ChooseProjectileHit { unit_id });
    assert_eq!(view(&state, 0).visible_choices, ties);
    act(&mut state, 0, ties[1], &mut trace).unwrap();
    assert!(!state.has_pending_response());
    let damage = |id| state.units[state.unit_index(id).unwrap()].damage;
    assert_eq!(
        [ally, east, west, below, north[0], north[1]].map(damage),
        [0, 1, 0, 1, 0, 1]
    );
    assert!(state.players[0].cemetery.is_empty());
}

#[test]
fn volcanic_eruption_waits_for_deathrites_and_preserves_the_revealed_trap_on_deckout() {
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, deal_damage_simultaneously};

    struct Registry;
    impl ScriptRegistry for Registry {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(|state, _| {
                    let victims: Vec<_> = state
                        .units
                        .iter()
                        .filter(|unit| unit.card.def().name == "Apprentice Wizard")
                        .map(|unit| unit.id)
                        .collect();
                    deal_damage_simultaneously(state, &victims, 5);
                }),
                "Apprentice Wizard" => Some(|state, ctx: &EffectCtx| {
                    sorcery_engine::engine::draw_spellbook(state, ctx.controller, 1);
                }),
                _ => None,
            }
        }
    }
    let mut state = realm("Avatar of Earth");
    let mut trace = Vec::new();
    play(&mut state, "Volcanic Eruption", 6, &mut trace);
    let first = summon_token_at(&mut state, "Field Laborers", 1, 7, Region::Surface).unwrap();
    let index = state.unit_index(first).unwrap();
    state.units[index].damage = 1;
    let victims = [13, 14].map(|sq| {
        summon_token_at(&mut state, "Apprentice Wizard", 1, sq, Region::Surface).unwrap()
    });
    let eruption = card("Volcanic Eruption");
    state.players[1].spellbook.extend([card("Zap!"); 2]);
    let act = |state: &mut GameState, player, action| {
        apply_action_with::<true, _>(state, player, action, &Registry, &mut Vec::new())
    };
    act(&mut state, 0, spring(6, None)).unwrap();
    act(
        &mut state,
        0,
        shot(CardinalDirection::East, Region::Surface),
    )
    .unwrap();
    let offers = victims.map(|unit_id| Action::OrderDeathrite { unit_id });
    assert_eq!(expand_actions_with(&state, 1, &Registry), offers);
    assert_eq!(state.pending_projectile_source(), Some(eruption));
    assert!(
        act(
            &mut state,
            0,
            shot(CardinalDirection::West, Region::Underground)
        )
        .is_err()
    );

    let mut terminal = state.clone();
    terminal.players[1].spellbook.clear();
    act(&mut terminal, 1, offers[0]).unwrap();
    assert_eq!(terminal.winner, Some(0));
    assert!(!terminal.has_pending_response());
    assert_eq!(terminal.sites[6].unwrap().card, eruption);
    assert!(!terminal.players[0].cemetery.contains(&eruption));

    act(&mut state, 1, offers[1]).unwrap();
    let options = expand_actions_with(&state, 0, &Registry);
    assert_eq!(options.len(), 6);
    assert!(!options.contains(&shot(CardinalDirection::East, Region::Underground)));
    act(
        &mut state,
        0,
        shot(CardinalDirection::West, Region::Underground),
    )
    .unwrap();
    act(
        &mut state,
        0,
        shot(CardinalDirection::North, Region::Surface),
    )
    .unwrap();
    assert!(!state.has_pending_response());
    assert_eq!(state.sites[6].unwrap().card, eruption);
    assert!(!state.players[0].cemetery.contains(&eruption));
}

#[test]
fn sentinel_faces_its_original_location_until_damage_prevention_finishes() {
    use sorcery_engine::engine::DamagePrevention;
    let mut state = realm("Avatar of Earth");
    let avatar = state.unit_index(state.players[0].avatar_unit_id).unwrap();
    state.units[avatar].sq = 7;
    state.players[0].hand.push(card("Sentinel Trap"));
    let mut trace = Vec::new();
    act(
        &mut state,
        0,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
        &mut trace,
    )
    .unwrap();
    let turtle = summon_token_at(&mut state, "Tufted Turtles", 1, 12, Region::Surface).unwrap();
    let index = state.unit_index(turtle).unwrap();
    state.units[index].ward = true;
    let east = summon_token_at(&mut state, "Foot Soldier", 1, 8, Region::Surface).unwrap();
    let turn = state.turn;
    act(&mut state, 0, Action::EndTurn, &mut trace).unwrap();
    assert_eq!(state.artifacts[0].facing, 0);
    assert_eq!(state.turn, turn);
    let options = [DamagePrevention::Spend(PreventionKind::Printed), DamagePrevention::Ward].map(|effect| {
        Action::ChooseDamagePrevention {
            unit_id: turtle,
            effect,
        }
    });
    assert_eq!(view(&state, 1).visible_choices, options);
    act(&mut state, 1, options[0], &mut trace).unwrap();
    assert_eq!(state.artifacts[0].facing, 1);
    assert!(state.units[index].ward);
    assert_eq!(state.units[state.unit_index(east).unwrap()].damage, 0);
    assert_eq!(state.turn, turn + 1);
}

#[test]
fn trap_proxy_is_public_and_its_identity_is_private_until_spring() {
    let make = |name| {
        let mut state = realm("Avatar of Earth");
        let mut trace = Vec::new();
        play(&mut state, name, 6, &mut trace);
        assert!(trace.iter().all(|hit| hit.card != card(name)));
        state
    };
    let mut spike = make("Spike Trap");
    let landslide = make("Landslide");
    let valley = {
        let mut state = realm("Avatar of Earth");
        play(&mut state, "Valley", 6, &mut Vec::new());
        state
    };

    let public = view(&spike, 1);
    assert_eq!(public, view(&landslide, 1));
    let site = public.sites[6].unwrap();
    assert_eq!(site.card, card("Valley"));
    assert!(site.face_down);
    assert_eq!(site.known_trap, None);
    assert!(!view(&valley, 1).sites[6].unwrap().face_down);
    assert_eq!(spike.source_mana(0), valley.source_mana(0));
    assert_eq!(spike.thresholds_of(0), valley.thresholds_of(0));
    assert_eq!(
        view(&spike, 0).sites[6].unwrap().known_trap,
        Some(card("Spike Trap"))
    );

    let giant = summon_token_at(&mut spike, "Mountain Giant", 1, 5, Region::Surface).unwrap();
    let spring = spring(6, Some(giant));
    let before = spike.available_mana(0);
    let original = spike.sites[6].as_mut().unwrap();
    original.tapped = true;
    original.ward = true;
    let timestamp = original.entered_at;
    let mut trace = Vec::new();
    assert!(!view(&spike, 1).visible_choices.contains(&spring));
    assert!(act(&mut spike, 1, spring, &mut trace).is_err());
    assert!(view(&spike, 0).visible_choices.contains(&spring));
    act(&mut spike, 0, spring, &mut trace).unwrap();
    assert_eq!(spike.units[spike.unit_index(giant).unwrap()].damage, 3);
    let revealed = spike.sites[6].unwrap();
    assert_eq!(revealed.entered_at, timestamp);
    assert!(revealed.tapped && revealed.ward && !revealed.is_rubble);
    assert_eq!(revealed.physical_card(), card("Spike Trap"));
    assert_eq!(spike.available_mana(0), before - 1);
    let site = view(&spike, 1).sites[6].unwrap();
    assert_eq!(site.card, card("Spike Trap"));
    assert!(!site.face_down);
    assert_eq!(site.known_trap, None);
    assert_eq!(trace.len(), 1);
    assert_eq!(trace[0].hook_kind, HookKind::Activate);
    assert!(act(&mut spike, 0, spring, &mut trace).is_err());
    assert_eq!(spike.available_mana(0), before - 1);
}

#[test]
fn pathfinder_reveals_the_trap_and_plays_it_face_down_with_a_draft_proxy() {
    let mut state = realm("Pathfinder");
    let sq = state.avatar_of(0).unwrap().sq;
    state.sites[sq as usize] = None;
    state.players[0].atlas.push(card("Icicle Dome"));
    let mut trace = Vec::new();
    act(
        &mut state,
        0,
        Action::AvatarPlayAtlasSite { sq },
        &mut trace,
    )
    .unwrap();
    let public = view(&state, 1);
    let site = public.sites[sq as usize].unwrap();
    assert_eq!(site.card, card("Spire"));
    assert!(site.face_down);
    assert_eq!(site.known_trap, Some(card("Icicle Dome")));
    assert_eq!(state.thresholds_of(0).air, 1);
    assert_eq!(state.thresholds_of(0).water, 0);
    assert!(
        trace.iter().any(
            |hit| hit.card == card("Icicle Dome") && hit.hook_kind == HookKind::AtlasReveal
        )
    );
    assert!(
        !trace
            .iter()
            .any(|hit| hit.card == card("Icicle Dome") && hit.hook_kind == HookKind::Genesis)
    );
}

#[test]
fn current_controller_can_spring_and_sulfur_uses_the_sites_actual_regions() {
    let mut state = realm("Avatar of Earth");
    let mut trace = Vec::new();
    play(&mut state, "Sulfur Vents", 6, &mut trace);
    state.sites[6].as_mut().unwrap().controller = 1;
    state.sites[7] = Some(Site::played(card("Stream"), 1, 7));
    let underground =
        summon_token_at(&mut state, "Entombed", 0, 5, Region::Underground).unwrap();
    let underwater =
        summon_token_at(&mut state, "Tide Naiads", 0, 7, Region::Underwater).unwrap();
    let overlap = summon_token_at(&mut state, "Mountain Giant", 0, 2, Region::Surface).unwrap();

    state.players[1].spellbook.push(card("Bone Spear"));
    act(&mut state, 0, Action::EndTurn, &mut trace).unwrap();
    act(
        &mut state,
        1,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
        &mut trace,
    )
    .unwrap();
    let activate = spring(6, None);
    assert!(view(&state, 1).visible_choices.contains(&activate));
    assert!(act(&mut state, 0, activate, &mut trace).is_err());
    let mana = state.available_mana(1);
    act(&mut state, 1, activate, &mut trace).unwrap();
    assert_eq!(state.available_mana(1), mana - 1);
    assert_eq!(state.sites[6].unwrap().owner, 0);
    assert_eq!(state.sites[6].unwrap().controller, 1);
    assert_eq!(
        state.units[state.unit_index(underground).unwrap()].damage,
        1
    );
    assert_eq!(state.units[state.unit_index(underwater).unwrap()].damage, 0);
    assert_eq!(state.units[state.unit_index(overlap).unwrap()].damage, 1);
}

#[test]
fn supervolcano_resolves_if_the_reveal_itself_silences_it() {
    let mut state = realm("Avatar of Earth");
    let mut trace = Vec::new();
    play(&mut state, "Supervolcano", 6, &mut trace);
    let aura_id = state.alloc_id();
    state.auras.push(Aura {
        id: aura_id,
        card: card("Atlantean Fate"),
        owner: 1,
        controller: 1,
        sq_mask: aura_mask_2x2(6, false),
        animation: None,
        copied_from: None,
        mesmerism: None,
        entered_turn: 1,
        entered_at: 1,
        border: None,
    });
    let target = summon_token_at(&mut state, "Foot Soldier", 1, 14, Region::Surface).unwrap();
    let fire = state.thresholds_of(0).fire;
    assert!(fire >= 3);
    assert!(!state.site_is_silenced(6));
    let activate = spring(6, None);
    let mut already_silenced = state.clone();
    already_silenced.sites[6].as_mut().unwrap().silenced = true;
    assert!(act(&mut already_silenced, 0, activate, &mut trace).is_err());
    assert_eq!(
        already_silenced.sites[6].unwrap().physical_card(),
        card("Supervolcano")
    );
    assert!(already_silenced.sites[6].unwrap().face_down.is_some());

    let offered = expand_actions_with(&state, 0, &StaticScriptRegistry::build());
    assert!(offered.contains(&activate));
    let mana = state.available_mana(0);
    act(&mut state, 0, activate, &mut trace).unwrap();
    assert!(state.site_is_silenced(6));
    assert_eq!(state.sites[6].unwrap().card, card("Supervolcano"));
    assert_eq!(state.thresholds_of(0).fire, fire - 1);
    assert_eq!(state.available_mana(0), mana - 7);
    assert!(state.unit_index(target).is_none());
}

#[test]
fn icicle_dome_requires_a_visible_disabled_or_immobile_adjacent_minion() {
    let mut state = realm("Avatar of Earth");
    let mut trace = Vec::new();
    play(&mut state, "Icicle Dome", 6, &mut trace);
    let registry = StaticScriptRegistry::build();
    let no_target = spring(6, None);
    assert!(!expand_actions_with(&state, 0, &registry).contains(&no_target));
    assert!(act(&mut state, 0, no_target, &mut trace).is_err());

    summon_token_at(&mut state, "Saint of Redemption", 1, 1, Region::Surface).unwrap();
    let immobile = summon_token_at(&mut state, "Pudge Butcher", 1, 5, Region::Surface).unwrap();
    let disabled = summon_token_at(&mut state, "Foot Soldier", 1, 7, Region::Surface).unwrap();
    let mobile = summon_token_at(&mut state, "Foot Soldier", 1, 7, Region::Surface).unwrap();
    let hidden = summon_token_at(&mut state, "Pudge Butcher", 1, 7, Region::Surface).unwrap();
    let diagonal =
        summon_token_at(&mut state, "Pudge Butcher", 1, 12, Region::Surface).unwrap();
    let disabled_index = state.unit_index(disabled).unwrap();
    state.units[disabled_index].disabled = true;
    let hidden_index = state.unit_index(hidden).unwrap();
    state.units[hidden_index].stealth = true;
    let immobile_index = state.unit_index(immobile).unwrap();
    state.units[immobile_index].ward = true;

    let offered = expand_actions_with(&state, 0, &registry);
    let mana = state.available_mana(0);
    for id in [mobile, hidden, diagonal, state.players[0].avatar_unit_id] {
        let action = spring(6, Some(id));
        assert!(!offered.contains(&action));
        assert!(act(&mut state, 0, action, &mut trace).is_err());
        assert!(state.sites[6].unwrap().face_down.is_some());
        assert_eq!(state.available_mana(0), mana);
    }
    let destroy = spring(6, Some(immobile));
    assert!(offered.contains(&destroy));
    assert!(offered.contains(&spring(6, Some(disabled))));
    let mut disabled_branch = state.clone();
    act(
        &mut disabled_branch,
        0,
        spring(6, Some(disabled)),
        &mut trace,
    )
    .unwrap();
    assert!(disabled_branch.unit_index(disabled).is_none());

    act(&mut state, 0, destroy, &mut trace).unwrap();
    let saved = &state.units[state.unit_index(immobile).unwrap()];
    assert!(!saved.ward);
    assert_eq!(saved.damage, 0);
    assert_eq!(state.available_mana(0), mana - 1);
}

#[test]
fn combusting_busts_targets_one_adjacent_location_and_can_blast_its_own_subsurface() {
    use sorcery_engine::grid::Loc;

    let mut state = realm("Avatar of Earth");
    let mut trace = Vec::new();
    play(&mut state, "Combusting Busts", 6, &mut trace);
    state.sites[7] = Some(Site::played(card("Stream"), 1, 7));
    state.sites[11] = None;
    let above = summon_token_at(&mut state, "Cave Trolls", 1, 6, Region::Surface).unwrap();
    let burrowed =
        summon_token_at(&mut state, "Cave Trolls", 1, 6, Region::Underground).unwrap();
    let warded = summon_token_at(&mut state, "Cave Trolls", 0, 6, Region::Underground).unwrap();
    let warded_index = state.unit_index(warded).unwrap();
    state.units[warded_index].ward = true;
    let location = |sq, region| Action::SpringTrapAt {
        sq: 6,
        target: Loc { sq, region },
    };
    let offered = view(&state, 0).visible_choices;
    assert!(offered.contains(&location(7, Region::Surface)));
    assert!(offered.contains(&location(5, Region::Underground)));
    let mana = state.available_mana(0);
    for illegal in [
        location(6, Region::Surface),
        location(7, Region::Underwater),
        location(11, Region::Void),
        location(12, Region::Surface),
        spring(6, None),
    ] {
        assert!(!offered.contains(&illegal));
        assert!(act(&mut state, 0, illegal, &mut trace).is_err());
        assert_eq!(state.available_mana(0), mana);
        assert!(state.sites[6].unwrap().face_down.is_some());
    }
    let blast = location(6, Region::Underground);
    assert!(offered.contains(&blast));
    act(&mut state, 0, blast, &mut trace).unwrap();
    assert!(state.unit_index(burrowed).is_none());
    assert_eq!(state.units[state.unit_index(above).unwrap()].damage, 0);
    assert!(!state.units[state.unit_index(warded).unwrap()].ward);
    assert_eq!(state.available_mana(0), mana - 4);
}

#[test]
fn deep_snow_taps_both_levels_through_ward_and_spends_only_the_next_untap() {
    let mut state = realm("Avatar of Earth");
    let mut trace = Vec::new();
    play(&mut state, "Deep Snow", 6, &mut trace);
    let mut lake = Site::played(card("Stream"), 1, 7);
    lake.ward = true;
    state.sites[7] = Some(lake);
    state.sites[11] = None;
    let surface = summon_token_at(&mut state, "Foot Soldier", 1, 7, Region::Surface).unwrap();
    let below = summon_token_at(&mut state, "Tide Naiads", 1, 7, Region::Underwater).unwrap();
    let unaffected =
        summon_token_at(&mut state, "Foot Soldier", 1, 8, Region::Surface).unwrap();
    let avatar = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[avatar].sq = 7;
    state.players[0].spellbook.push(card("Bone Spear"));
    state.players[1].spellbook.push(card("Bone Spear"));

    let pick = |target_sq| Action::SpringTrap {
        sq: 6,
        target_sq: Some(target_sq),
        target_unit: None,
    };
    assert!(view(&state, 0).visible_choices.contains(&pick(6)));
    assert!(!view(&state, 0).visible_choices.contains(&pick(11)));
    let mana = state.available_mana(0);
    act(&mut state, 0, pick(7), &mut trace).unwrap();
    assert_eq!(state.available_mana(0), mana - 1);
    assert!(state.sites[7].unwrap().ward);
    for id in [surface, below] {
        let unit = &state.units[state.unit_index(id).unwrap()];
        assert!(unit.tapped && unit.skip_untap);
    }
    assert!(!state.units[state.unit_index(unaffected).unwrap()].tapped);
    assert!(!state.avatar_of(1).unwrap().tapped);

    let draw = Action::DrawChoice {
        deck: DeckChoice::Spellbook,
    };
    act(&mut state, 0, Action::EndTurn, &mut trace).unwrap();
    for id in [surface, below] {
        let unit = &state.units[state.unit_index(id).unwrap()];
        assert!(unit.tapped && !unit.skip_untap);
    }
    for player in [1, 0] {
        act(&mut state, player, draw, &mut trace).unwrap();
        act(&mut state, player, Action::EndTurn, &mut trace).unwrap();
    }
    for id in [surface, below] {
        assert!(!state.units[state.unit_index(id).unwrap()].tapped);
    }
}

// Disarming and resetting are effect operations. Neither spends mana,
// resolves an ability nor creates a new site occurrence.
#[test]
fn disarm_and_reset_round_trip_every_trap_without_springing_it() {
    use sorcery_engine::effects::{disarm_trap, reset_trap};
    let mut state = realm("Sorcerer");
    let mana = state.available_mana(0);
    let mut traps = 0;
    for def in sorcery_engine::generated_cards::CARDS.iter() {
        if def.card_type != sorcery_engine::cards::CardType::Site { continue; }
        let mut site = Site::played(card(def.name), 0, 6);
        site.entered_at = 101;
        site.ward = true;
        state.sites[6] = Some(site);
        assert!(!reset_trap(&mut state, 6));
        let Some(hidden) = site.face_down else {
            assert!(disarm_trap(&mut state, 6).is_none());
            continue;
        };
        traps += 1;
        for _ in 0..2 {
            assert_eq!(disarm_trap(&mut state, 6), Some(hidden));
            let revealed = state.sites[6].unwrap();
            assert_eq!((revealed.card, revealed.face_down), (hidden, None));
            assert!(disarm_trap(&mut state, 6).is_none());
            assert!(reset_trap(&mut state, 6));
            let reset = state.sites[6].unwrap();
            assert_eq!((reset.card, reset.face_down), (site.card, Some(hidden)));
            assert_eq!((reset.owner, reset.controller, reset.entered_at), (0, 0, 101));
            assert!(reset.ward);
            assert!(view(&state, 1).sites[6].as_ref().unwrap().face_down);
            assert_eq!(view(&state, 1).sites[6].as_ref().unwrap().known_trap, Some(hidden));
            assert!(!state.has_pending_response());
            assert_eq!(state.available_mana(0), mana);
        }
    }
    assert!(traps >= 11);
    assert_eq!(disarm_trap(&mut state, u8::MAX), None);
    assert!(!reset_trap(&mut state, u8::MAX));
}
