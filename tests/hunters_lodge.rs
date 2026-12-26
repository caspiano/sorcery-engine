use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::effects::{HookKind, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

#[test]
fn hunters_lodge_removes_enemy_stealth_once_across_the_realm() {
    let card = |name| card_by_name(name).unwrap();
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let owner = u8::from(sq >= 15);
        let name = if matches!(sq, 15 | 16) {
            "Spire"
        } else {
            "Valley"
        };
        *site = Some(Site::played(card(name), owner, sq as u8));
    }
    let enemy = summon_token_at(&mut state, "Moss Troll", 1, 19, Region::Surface).unwrap();
    let buried = summon_token_at(&mut state, "Cave Trolls", 1, 17, Region::Underground).unwrap();
    let ally = summon_token_at(&mut state, "Moss Troll", 0, 6, Region::Surface).unwrap();
    let slot = state.unit_index(buried).unwrap();
    state.units[slot].stealth = true;
    let slot = state.unit_index(enemy).unwrap();
    state.units[slot].ward = true;

    let registry = StaticScriptRegistry::build();
    let stealth = |state: &GameState, id| state.units[state.unit_index(id).unwrap()].stealth;
    let act = |state: &mut GameState, action| {
        let player = state.action_player();
        assert!(expand_actions_with(state, player, &registry).contains(&action));
        let mut trace = Vec::new();
        apply_action_with::<true, _>(state, player, action, &registry, &mut trace).unwrap();
        trace
    };

    let lodge = card("Hunter's Lodge");
    state.sites[7] = None;
    state.players[0].hand = vec![lodge];
    let trace = act(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    assert!(
        trace
            .iter()
            .any(|hit| hit.card == lodge && hit.hook_kind == HookKind::Genesis)
    );
    assert!(!stealth(&state, enemy));
    assert!(!stealth(&state, buried));
    assert!(stealth(&state, ally));

    assert!(state.units[state.unit_index(enemy).unwrap()].ward);
    let mut tracked = state.clone();
    summon_token_at(&mut tracked, "Master Tracker", 0, 7, Region::Surface).unwrap();
    for (mut branch, gains_stealth) in [(state, true), (tracked, false)] {
        branch.active_player = 1;
        branch.players[1].hand = vec![card("Vanishment")];
        branch.players[1].spellbook.push(card("Zap!"));
        let caster_id = branch.players[1].avatar_unit_id;
        act(
            &mut branch,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
        );
        assert_eq!(branch.sites[7].unwrap().card, lodge);
        assert_eq!(stealth(&branch, enemy), gains_stealth);
        assert_eq!(stealth(&branch, buried), gains_stealth);
        assert!(branch.units[branch.unit_index(enemy).unwrap()].ward);
    }
}
