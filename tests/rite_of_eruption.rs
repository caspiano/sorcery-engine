use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format};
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
        if sq != 19 {
            let site_name = match sq {
                0 | 1 => "Forge",
                2 | 3 => "Gnome Hollows",
                _ => "Valley",
            };
            state.sites[usize::from(sq)] = Some(Site::played(card(site_name), 0, sq));
        }
    }
    state.gain_mana(0, 10);
    state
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
fn rite_of_eruption_conjures_to_a_single_site_including_edges_and_rejects_void() {
    let registry = StaticScriptRegistry::build();
    let mut state = setup_board();
    state.players[0].hand.push(card("Rite of Eruption"));
    let hand_idx = state.players[0].hand.len() - 1;

    let actions = expand_actions_with(&state, 0, &registry);
    // Square 4 is top-right corner (not a valid 2x2 anchor, but has a site).
    assert!(actions.contains(&Action::CastAura {
        hand_idx: hand_idx as u8,
        anchor_sq: 4,
    }));
    // Square 19 has no site.
    assert!(!actions.contains(&Action::CastAura {
        hand_idx: hand_idx as u8,
        anchor_sq: 19,
    }));

    act(
        &mut state,
        0,
        Action::CastAura {
            hand_idx: hand_idx as u8,
            anchor_sq: 4,
        },
        &registry,
    );
    assert_eq!(state.auras.len(), 1);
    assert_eq!(state.auras[0].sq_mask, 1u32 << 4);
}

#[test]
fn rite_of_eruption_deals_5_3_1_at_start_of_turn_then_destroys_everything_in_square() {
    let registry = StaticScriptRegistry::build();
    let mut state = setup_board();
    // Center at square 6:
    // - square 6: center (5 dmg + destroy everything)
    // - orthogonal sites: 1, 5, 7, 11 (3 dmg)
    // - diagonal sites: 0, 2, 10, 12 (1 dmg)
    // - distant site: 18 (0 dmg)
    let center_minion = summon_token_at(&mut state, "Ancient Dragon", 1, 6, Region::Surface).unwrap();
    let ortho_minion = summon_token_at(&mut state, "Ancient Dragon", 1, 7, Region::Surface).unwrap();
    let diag_minion = summon_token_at(&mut state, "Ancient Dragon", 1, 12, Region::Surface).unwrap();
    let far_minion = summon_token_at(&mut state, "Ancient Dragon", 1, 18, Region::Surface).unwrap();

    // Place an artifact at square 6 and an Avatar at square 6 (Avatar should survive destruction).
    let stone_id = state.alloc_id();
    state.artifacts.push(Artifact {
        id: stone_id,
        card: card("Philosopher's Stone"),
        owner: 1,
        controller: 1,
        sq: 6,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 0,
    });
    let p0_avatar = state.players[0].avatar_unit_id;
    let p0_idx = state.unit_index(p0_avatar).unwrap();
    state.units[p0_idx].sq = 6;
    state.units[p0_idx].region = Region::Surface;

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

    // End player 0's turn -> player 1's turn (Rite of Eruption should NOT trigger on P1's turn).
    act(&mut state, 0, Action::EndTurn, &registry);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook }, &registry);
    assert_eq!(state.auras.len(), 1);
    assert_eq!(state.units[state.unit_index(ortho_minion).unwrap()].damage, 0);

    // End player 1's turn -> player 0's turn start triggers Rite of Eruption.
    let trace = act(&mut state, 1, Action::EndTurn, &registry);
    assert!(trace.iter().any(|hit| {
        hit.card == card("Rite of Eruption") && hit.hook_kind == HookKind::StartOfTurn
    }));

    // Center site becomes rubble, center site card and Rite of Eruption go to P0 cemetery.
    assert!(state.sites[6].unwrap().is_rubble);
    assert!(state.auras.is_empty());
    assert!(state.players[0].cemetery.contains(&card("Rite of Eruption")));
    assert!(state.players[0].cemetery.contains(&card("Valley")));

    // Center minion (Hill Giant, 4 def) took 5 damage and was destroyed; artifact at 6 destroyed.
    assert!(state.unit_index(center_minion).is_none());
    assert!(state.artifacts.is_empty());
    assert!(state.players[1].cemetery.contains(&card("Philosopher's Stone")));

    // Avatar at 6 took 5 damage to life, NOT destroyed.
    assert!(state.unit_index(p0_avatar).is_some());
    assert_eq!(state.units[state.unit_index(p0_avatar).unwrap()].life, 15);

    // Orthogonal (7) took 3 damage, diagonal (12) took 1 damage, far (18) took 0 damage.
    assert_eq!(state.units[state.unit_index(ortho_minion).unwrap()].damage, 3);
    assert_eq!(state.units[state.unit_index(diag_minion).unwrap()].damage, 1);
    assert_eq!(state.units[state.unit_index(far_minion).unwrap()].damage, 0);
}

#[test]
fn rite_of_eruption_damages_units_at_rubble_in_each_ring() {
    let registry = StaticScriptRegistry::build();
    let mut state = setup_board();
    for sq in [6, 7, 12] {
        let mut rubble = Site::played(card("Rubble"), 1, sq);
        rubble.is_rubble = true;
        state.sites[usize::from(sq)] = Some(rubble);
    }
    let avatar = state.unit_index(state.players[0].avatar_unit_id).unwrap();
    state.units[avatar].sq = 6;
    let life = state.units[avatar].life;
    let orthogonal = summon_token_at(&mut state, "Ancient Dragon", 1, 7, Region::Surface).unwrap();
    let diagonal = summon_token_at(&mut state, "Ancient Dragon", 1, 12, Region::Surface).unwrap();
    state.players[0].hand = vec![card("Rite of Eruption")];
    act(&mut state, 0, Action::CastAura { hand_idx: 0, anchor_sq: 6 }, &registry);
    act(&mut state, 0, Action::EndTurn, &registry);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook }, &registry);
    act(&mut state, 1, Action::EndTurn, &registry);
    assert_eq!(state.units[avatar].life, life - 5);
    assert_eq!(state.units[state.unit_index(orthogonal).unwrap()].damage, 3);
    assert_eq!(state.units[state.unit_index(diagonal).unwrap()].damage, 1);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Rite of Eruption")]);
    assert!(state.players[1].cemetery.is_empty());
}
