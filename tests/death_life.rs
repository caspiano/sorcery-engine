use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Elements, Keywords, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Avatar of Fire"),
        spellbook: vec![card("Firebolts"); 8],
        atlas: vec![card("Bonfire"); 8],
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
        *site = Some(Site::played(card("Bonfire"), 0, sq as u8));
    }
    state.sites[2] = Some(Site::played(card("Spire"), 0, 2));
    state.sites[9] = Some(Site::played(card("Spire"), 0, 9));
    state
}

fn act(state: &mut GameState, registry: &StaticScriptRegistry, action: Action) -> Vec<TraceHit> {
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, state.action_player(), action, registry, &mut trace)
        .unwrap_or_else(|reason| panic!("{action:?}: {reason}"));
    trace
}

fn cast_magic(
    state: &mut GameState,
    registry: &StaticScriptRegistry,
    name: &str,
    sq: u8,
    target_unit: Option<u16>,
) -> Vec<TraceHit> {
    state.players[0].hand = vec![card(name)];
    act(
        state,
        registry,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: state.players[0].avatar_unit_id,
            target_sq: Some(sq),
            target_unit,
        },
    )
}

fn set_life(state: &mut GameState, player: usize, life: i16) {
    let avatar = state
        .unit_index(state.players[player].avatar_unit_id)
        .unwrap();
    state.units[avatar].life = life;
    state.units[avatar].ward = true;
}

#[test]
fn skull_and_purgatory_order_distinct_events_for_actual_nearby_deaths() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[6] = None;
    state.players[0].hand = vec![card("Purgatory")];
    act(
        &mut state,
        &registry,
        Action::AvatarPlaySite { hand_idx: 0, sq: 6 },
    );
    set_life(&mut state, 0, 15);
    set_life(&mut state, 1, 15);
    let bearer = summon_token_at(&mut state, "Bosk Troll", 0, 6, Region::Surface).unwrap();
    state.players[0].hand = vec![card("Bleeding Skull"), card("Bleeding Skull")];
    act(
        &mut state,
        &registry,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: bearer,
        },
    );
    let artifact_id = state.artifacts[0].id;
    act(
        &mut state,
        &registry,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );

    let evil = summon_token_at(&mut state, "Skeleton", 1, 7, Region::Surface).unwrap();
    let skeleton = card("Skeleton").def();
    assert_eq!(skeleton.elements.0, Elements::AIR);
    assert!(skeleton.keywords.has(Keywords::EVIL));
    let other = summon_token_at(&mut state, "Foot Soldier", 0, 7, Region::Surface).unwrap();
    cast_magic(&mut state, &registry, "Minor Explosion", 7, None);
    let purgatory = Action::OrderSiteDeathTrigger {
        sq: 6,
        victim_id: evil,
    };
    let skull = |victim_id| Action::OrderArtifactDeathTrigger {
        artifact_id,
        victim_id,
    };
    let offers = expand_actions_with(&state, 0, &registry);
    assert_eq!(offers.len(), 3);
    assert!(offers.contains(&purgatory));
    assert!(offers.contains(&skull(evil)));
    assert!(offers.contains(&skull(other)));
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &registry).visible_choices,
        offers
    );
    assert!(
        apply_action_with::<true, _>(
            &mut state,
            0,
            Action::OrderSiteDeathTrigger {
                sq: 6,
                victim_id: other
            },
            &registry,
            &mut vec![]
        )
        .is_err()
    );
    assert_eq!(expand_actions_with(&state, 0, &registry), offers);
    assert_eq!(state.avatar_of(1).unwrap().life, 15);

    let mut trace = act(&mut state, &registry, purgatory);
    trace.extend(act(&mut state, &registry, skull(other)));
    assert_eq!(state.avatar_of(0).unwrap().life, 15);
    assert_eq!(state.avatar_of(1).unwrap().life, 12);
    assert!(state.avatar_of(1).unwrap().ward);
    let deaths: Vec<_> = trace
        .iter()
        .filter_map(|hit| {
            matches!(
                hit.hook_kind,
                HookKind::SiteDeathTrigger { .. } | HookKind::ArtifactDeathTrigger { .. }
            )
            .then_some(hit.card)
        })
        .collect();
    assert_eq!(
        deaths,
        [
            card("Purgatory"),
            card("Bleeding Skull"),
            card("Bleeding Skull")
        ]
    );
    assert!(state.unit_index(evil).is_none() && state.unit_index(other).is_none());
    assert!(state.players[0].cemetery.contains(&card("Minor Explosion")));
}

#[test]
fn purgatory_observes_its_subsurface_and_respects_the_key_bearer() {
    let registry = StaticScriptRegistry::build();
    for protected in [false, true] {
        let mut state = realm();
        state.sites[6] = Some(Site::played(card("Purgatory"), 0, 6));
        set_life(&mut state, 0, 15);
        let avatar = state.players[0].avatar_unit_id;
        if protected {
            state.players[0].hand = vec![card("Key to the City")];
            act(
                &mut state,
                &registry,
                Action::CastCarriedArtifact {
                    hand_idx: 0,
                    unit_id: avatar,
                },
            );
        }
        let below =
            summon_token_at(&mut state, "Orm Infestor", 0, 7, Region::Underground).unwrap();
        let slot = state.unit_index(below).unwrap();
        state.units[slot].damage = 20;
        let surface =
            summon_token_at(&mut state, "Foot Soldier", 0, 7, Region::Surface).unwrap();
        let trace = cast_magic(&mut state, &registry, "Zap!", 7, Some(surface));
        assert!(state.unit_index(below).is_none());
        assert_eq!(
            state.avatar_of(0).unwrap().life,
            if protected { 15 } else { 14 }
        );
        assert!(state.avatar_of(0).unwrap().ward);
        assert!(trace.iter().any(|hit| hit.hook_kind
            == HookKind::SiteDeathTrigger {
                sq: 6,
                victim_id: below
            }));
    }
}

#[test]
fn bladderblimp_counts_current_nearby_sites_for_each_player_on_death() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.players[0].hand = vec![card("Bladderblimp")];
    act(
        &mut state,
        &registry,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    let blimp = state
        .units
        .iter()
        .find(|unit| unit.card == card("Bladderblimp"))
        .unwrap()
        .id;
    set_life(&mut state, 0, 6);
    set_life(&mut state, 1, 4);
    for sq in [3, 8, 11] {
        state.sites[sq].as_mut().unwrap().controller = 1;
    }
    state.sites[13].as_mut().unwrap().is_rubble = true;
    state.sites[17].as_mut().unwrap().controller = 1;

    let trace = cast_magic(&mut state, &registry, "Arc Lightning", 7, Some(blimp));
    assert_eq!(state.avatar_of(0).unwrap().life, 1);
    assert_eq!(state.avatar_of(1).unwrap().life, 1);
    assert!(state.avatar_of(0).unwrap().ward && state.avatar_of(1).unwrap().ward);
    assert!(state.players[0].cemetery.contains(&card("Bladderblimp")));
    assert_eq!(
        trace
            .iter()
            .filter(
                |hit| hit.card == card("Bladderblimp") && hit.hook_kind == HookKind::Deathrite
            )
            .count(),
        1
    );
}
