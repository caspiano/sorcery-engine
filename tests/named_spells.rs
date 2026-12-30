use sorcery_engine::session::Player;
use sorcery_engine::{
    actions::expand_actions_without_hooks,
    cards::{CardId, card_by_name},
    ecs::observation::observe_for_policy,
    effects::NoopRegistry,
    engine::{Action, DeckChoice, DeckSpec, apply_action_without_hooks, create_game_with_first},
    grid::Region,
    state::{Phase, Site},
};

#[test]
fn names_are_public_and_each_ban_expires_on_its_controllers_next_turn() {
    let card = |n| card_by_name(n).unwrap();
    let deck = DeckSpec {
        avatar: card("Avatar of Air"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut s = create_game_with_first([deck.clone(), deck], 42, 0);
    s.phase = Phase::Main;
    s.turn = 3;
    for sq in 0..20 {
        let player = (sq >= 10) as u8;
        s.sites[sq] = Some(Site::played(card("Spire"), player, sq as u8));
    }
    let cast = |sq| Action::CastMinion {
        hand_idx: 0,
        sq,
        region: Region::Surface,
    };
    let name = |id| Action::ChooseCard { card: Some(id) };
    let wizard = card("Apprentice Wizard");
    for p in 0..2 {
        s.players[p].hand = vec![card("Hyter Sprites"), wizard];
        s.players[p].spellbook.extend([card("Zap!"), card("Zap!")]);
    }
    for (p, sq) in [(0, 2), (1, 17)] {
        apply_action_without_hooks(&mut s, p, cast(sq)).unwrap();
        let offers = expand_actions_without_hooks(&s, p);
        assert!(offers.contains(&name(wizard)));
        for id in [card("Spire"), card("Foot Soldier"), CardId(u16::MAX)] {
            assert!(!offers.contains(&name(id)));
            assert!(apply_action_without_hooks(&mut s, p, name(id)).is_err());
        }
        assert!(apply_action_without_hooks(&mut s, 1 - p, name(wizard)).is_err());
        apply_action_without_hooks(&mut s, p, name(wizard)).unwrap();
        let view = observe_for_policy(&s, (1 - p).try_into().unwrap(), &NoopRegistry);
        assert!(view.prohibited_spells.contains(&(Player::try_from(p).unwrap(), wizard)));
        assert!(!expand_actions_without_hooks(&s, p).contains(&cast(sq)));
        assert!(apply_action_without_hooks(&mut s, p, cast(sq)).is_err());
        apply_action_without_hooks(&mut s, p, Action::EndTurn).unwrap();
        apply_action_without_hooks(
            &mut s,
            1 - p,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        )
        .unwrap();
    }
    assert!(!expand_actions_without_hooks(&s, 0).contains(&cast(2)));
    apply_action_without_hooks(&mut s, 0, Action::EndTurn).unwrap();
    apply_action_without_hooks(
        &mut s,
        1,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    assert!(expand_actions_without_hooks(&s, 1).contains(&cast(17)));
    apply_action_without_hooks(&mut s, 1, cast(17)).unwrap();
}
