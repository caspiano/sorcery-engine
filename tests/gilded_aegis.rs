use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn setup_board() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 6],
        spellbook: vec![card("Bone Spear"); 6],
        collection: vec![],
    });
    let mut state = create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for sq in 0..20u8 {
        let site_name = match sq {
            0 | 1 => "Forge",
            2 | 3 => "Gnome Hollows",
            _ => "Valley",
        };
        state.sites[usize::from(sq)] = Some(Site::played(card(site_name), 0, sq));
    }
    state.gain_mana(0, 15);
    state
}

fn equip_aegis(state: &mut GameState, bearer: u16, owner: u8) {
    let idx = state.unit_index(bearer).unwrap();
    let unit = state.units[idx];
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card("Gilded Aegis"),
        owner,
        controller: owner,
        sq: unit.sq,
        region: unit.region,
        carried_by: Some(bearer),
        tapped: false,
        facing: 0,
    });
}

fn act(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &StaticScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "expected action to be legal: {action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

#[test]
fn gilded_aegis_heals_lethal_damage_and_banishes_itself() {
    let registry = StaticScriptRegistry::build();
    let mut state = setup_board();
    let minion = summon_token_at(&mut state, "Ancient Dragon", 0, 6, Region::Surface).unwrap();
    equip_aegis(&mut state, minion, 0);

    // Deal 7 damage (lethal to 6-defence Ancient Dragon) via Bone Spear or Lightning Bolt or Rite of Eruption.
    // Use Bone Spear? No, let's cast Fireball or Rite of Eruption, or apply lethal damage + check_state_based_with.
    let idx = state.unit_index(minion).unwrap();
    state.units[idx].damage = 6;
    let mut trace = Vec::new();
    sorcery_engine::engine::check_state_based_with::<true, _>(&mut state, &registry, &mut trace);

    assert!(trace.iter().any(|hit| {
        hit.card == card("Gilded Aegis") && hit.hook_kind == HookKind::DeathPrevented
    }));
    let unit = &state.units[state.unit_index(minion).unwrap()];
    assert_eq!(unit.damage, 0);
    assert!(state.artifacts.is_empty());
    assert!(state.players[0].banished.contains(&card("Gilded Aegis")));
    assert!(!state.players[0].cemetery.contains(&card("Gilded Aegis")));
}

#[test]
fn gilded_aegis_saves_bearer_from_simultaneous_destruction_in_rite_of_eruption() {
    let registry = StaticScriptRegistry::build();
    let mut state = setup_board();
    let minion = summon_token_at(&mut state, "Ancient Dragon", 1, 6, Region::Surface).unwrap();
    let m_idx = state.unit_index(minion).unwrap();
    state.units[m_idx].extra_keywords.0 |= sorcery_engine::cards::Keywords::VOIDWALK;
    equip_aegis(&mut state, minion, 1);

    state.players[0].hand.push(card("Rite of Eruption"));
    let hand_idx = state.players[0].hand.len() - 1;
    act(
        &mut state,
        0,
        Action::CastAura {
            hand_idx: hand_idx as u8,
            anchor_sq: 6,
        },
        &registry,
    );

    act(&mut state, 0, Action::EndTurn, &registry);
    act(
        &mut state,
        1,
        Action::DrawChoice {
            deck: sorcery_engine::engine::DeckChoice::Spellbook,
        },
        &registry,
    );
    act(&mut state, 1, Action::EndTurn, &registry);

    let idx = state.unit_index(minion).expect("bearer should survive");
    assert_eq!(state.units[idx].damage, 0);
    assert!(state.artifacts.is_empty());
    assert!(state.players[1].banished.contains(&card("Gilded Aegis")));
}

#[test]
fn forcefully_burrowed_minion_with_gilded_aegis_still_dies() {
    let registry = StaticScriptRegistry::build();
    let mut state = setup_board();
    // Ancient Dragon does not have Burrowing.
    let minion = summon_token_at(&mut state, "Ancient Dragon", 0, 6, Region::Underground).unwrap();
    equip_aegis(&mut state, minion, 0);

    let mut trace = Vec::new();
    sorcery_engine::engine::check_state_based_with::<true, _>(&mut state, &registry, &mut trace);

    assert!(trace.iter().any(|hit| {
        hit.card == card("Gilded Aegis") && hit.hook_kind == HookKind::DeathPrevented
    }));
    assert!(state.unit_index(minion).is_none());
    assert!(state.players[0].banished.contains(&card("Gilded Aegis")));
    assert!(state.players[0].cemetery.contains(&card("Ancient Dragon")));
}
