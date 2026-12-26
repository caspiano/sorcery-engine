use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::effects::{HookKind, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

#[test]
fn broceliande_resolves_its_three_tribes_in_order_at_and_below_the_surface() {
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
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }

    let put = |state: &mut GameState, name, owner, sq, region| {
        summon_token_at(state, name, owner, sq, region).unwrap()
    };
    let faerie = put(&mut state, "Sling Pixies", 1, 8, Region::Surface);
    let buried_faerie = put(&mut state, "Bluecap Knockers", 1, 7, Region::Underground);
    let distant_faerie = put(&mut state, "Sling Pixies", 1, 19, Region::Surface);
    let mortal = put(&mut state, "Foot Soldier", 1, 6, Region::Surface);
    let both = put(&mut state, "Foot Soldier", 0, 7, Region::Surface);
    let ally_beast = put(&mut state, "Wild Boars", 0, 6, Region::Surface);
    let nearby_enemy = put(&mut state, "Wild Boars", 1, 8, Region::Surface);
    let buried_enemy = put(&mut state, "Pit Vipers", 1, 7, Region::Underground);
    let distant_beast = put(&mut state, "Wild Boars", 1, 19, Region::Surface);
    put(&mut state, "Hunting Party", 0, 9, Region::Surface);
    for id in [faerie, buried_faerie, distant_faerie] {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].tapped = true;
    }

    let registry = StaticScriptRegistry::build();
    let act = |state: &mut GameState, action| {
        assert!(
            expand_actions_with(state, 0, &registry).contains(&action),
            "{action:?}"
        );
        let mut trace = Vec::new();
        apply_action_with::<true, _>(state, 0, action, &registry, &mut trace).unwrap();
        trace
    };
    state.players[0].hand = vec![card("Fourberie Knot")];
    act(
        &mut state,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: both,
        },
    );

    let forest = card("Brocéliande");
    state.sites[7] = None;
    state.players[0].hand = vec![forest];
    let trace = act(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    assert!(
        trace
            .iter()
            .any(|hit| hit.card == forest && hit.hook_kind == HookKind::Genesis)
    );
    let unit = |id| -> &Unit { &state.units[state.unit_index(id).unwrap()] };
    assert!(!unit(faerie).tapped);
    assert!(!unit(buried_faerie).tapped);
    assert!(unit(distant_faerie).tapped);
    assert!(unit(mortal).tapped && unit(both).tapped);
    assert!(unit(ally_beast).stealth && unit(buried_enemy).stealth);
    assert!(!unit(nearby_enemy).stealth && !unit(distant_beast).stealth);
}
