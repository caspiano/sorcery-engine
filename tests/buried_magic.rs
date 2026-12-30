use sorcery_engine::session::Player;
use sorcery_engine::{
    actions::expand_actions_without_hooks,
    cards::{CardId, card_by_name},
    ecs::observation::observe_for_policy,
    effects::NoopRegistry,
    engine::{
        Action, CastSource, CastTarget, DeckChoice, DeckSpec, apply_action_without_hooks, create_game_with_first,
    },
    grid::{Loc, Region},
    state::{GameState, Phase, Site},
};
fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}
fn realm() -> GameState {
    let deck = DeckSpec {
        avatar: card("Deathspeaker"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut s = create_game_with_first([deck.clone(), deck], 42, 0);
    s.phase = Phase::Main;
    s.turn = 5;
    for sq in 0..20 {
        s.sites[sq] = Some(Site::played(card("Spire"), (sq >= 10) as u8, sq as u8));
    }
    s.players[0].spellbook.push(card("Zap!"));
    s
}
fn summon(s: &mut GameState) {
    s.players[0].hand = vec![card("Skeleton Mage")];
    apply_action_without_hooks(
        s,
        0,
        Action::CastMinion {
            hand_idx: 0,
            sq: 2,
            region: Region::Surface,
        },
    )
    .unwrap();
}
fn blink(s: &GameState, owner: u8) -> Action {
    expand_actions_without_hooks(s,0).into_iter().find(|a|matches!(a,Action::CastBuriedMagic{owner:p,card:id,..} if *p==owner && *id==card("Blink"))).expect("Blink available")
}
fn finish(s: &mut GameState) {
    let step = expand_actions_without_hooks(s, 0)
        .into_iter()
        .find(|a| matches!(a, Action::Teleport { .. }))
        .unwrap();
    apply_action_without_hooks(s, 0, step).unwrap();
    apply_action_without_hooks(
        s,
        0,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
}
#[test]
fn ordinary_magic_is_paid_once_and_banished_after_resolution_to_its_owner() {
    for owner in [0, 1] {
        let mut s = realm();
        s.sites[15] = Some(Site::played(card("Bureau of Occult Control"), 1, 15));
        s.players[owner as usize]
            .cemetery
            .extend(["Windblast", "Apprentice Wizard", "Blink", "Blink"].map(card));
        summon(&mut s);
        let spell = blink(&s, owner);
        let mana = s.available_mana(0);
        let before = format!("{s:?}");
        assert!(expand_actions_without_hooks(&s, 1).is_empty());
        assert!(
            observe_for_policy(&s, 0.try_into().unwrap(), &NoopRegistry)
                .visible_choices
                .contains(&spell)
        );
        assert!(apply_action_without_hooks(&mut s, 1, spell).is_err());
        assert_eq!(before, format!("{s:?}"));
        assert!(expand_actions_without_hooks(&s, 0).iter().all(|a| matches!(
            a,
            Action::DeclineBuriedMagic
                | Action::CastBuriedMagic {
                    cemetery_idx: 2 | 3,
                    ..
                }
        )));
        let mut declined = s.clone();
        apply_action_without_hooks(&mut declined, 0, Action::DeclineBuriedMagic).unwrap();
        assert_eq!(declined.available_mana(0), mana);
        assert_eq!(declined.players[owner as usize].cemetery.len(), 4);
        assert!(apply_action_without_hooks(&mut declined, 0, spell).is_err());
        let mut stale = s.clone();
        stale.players[owner as usize].cemetery.clear();
        let before = format!("{stale:?}");
        assert!(apply_action_without_hooks(&mut stale, 0, spell).is_err());
        assert_eq!(before, format!("{stale:?}"));
        apply_action_without_hooks(&mut s, 0, spell).unwrap();
        assert_eq!(s.available_mana(0), mana - 4);
        assert!(s.players[owner as usize].banished.is_empty());
        let mut terminal = s.clone();
        terminal.players[0].spellbook.clear();
        finish(&mut terminal);
        assert_eq!(terminal.phase, Phase::Over);
        assert_eq!(
            terminal.players[owner as usize].banished.as_slice(),
            [card("Blink")]
        );
        finish(&mut s);
        assert_eq!(
            s.players[owner as usize].banished.as_slice(),
            [card("Blink")]
        );
        assert_eq!(s.players[owner as usize].cemetery.len(), 3);
        assert!(apply_action_without_hooks(&mut s, 0, spell).is_err());
        assert_eq!(s.available_mana(0), mana - 4);
    }
}
#[test]
fn deathspeaker_keeps_the_temporary_caster_until_the_nested_spell_finishes() {
    let mut s = realm();
    s.players[1]
        .cemetery
        .extend(["Skeleton Mage", "Blink"].map(card));
    let cast = Action::CastSpell {
        source: CastSource::BanishForCopy { owner: 1, index: 0 },
        caster_id: s.players[0].avatar_unit_id,
        target: CastTarget::minion(Loc {
            sq: 2,
            region: Region::Surface,
        }),
    };
    apply_action_without_hooks(&mut s, 0, cast).unwrap();
    let spell = blink(&s, 1);
    apply_action_without_hooks(&mut s, 0, spell).unwrap();
    assert!(s.units.iter().any(|u| u.card == card("Skeleton Mage")));
    finish(&mut s);
    assert!(!s.units.iter().any(|u| u.card == card("Skeleton Mage")));
    assert!(s.players[1].banished.contains(&card("Blink")));
}
#[test]
fn no_prompt_when_only_wrong_rarity_or_unpayable_magic_exists() {
    let mut s = realm();
    s.players[1]
        .cemetery
        .extend(["Windblast", "Firebolts"].map(card));
    summon(&mut s);
    assert!(!s.has_pending_response());
}

#[test]
fn a_cemetery_spell_cannot_be_cast_without_mana_for_both_costs() {
    let mut s = realm();
    s.players[0].cemetery.push(card("Blink"));
    for sq in 12..16 {
        s.sites[sq] = Some(Site::played(card("Bureau of Occult Control"), 1, sq as u8));
    }
    summon(&mut s);
    assert_eq!(s.available_mana(0), 8);
    assert!(!s.has_pending_response());
    assert_eq!(s.players[0].cemetery.as_slice(), [card("Blink")]);
}

#[test]
fn a_protected_spell_is_unavailable_even_to_a_mage_with_either_cemetery_permission() {
    let mut s = realm();
    s.players[1].cemetery.push(card("Blink"));
    for sq in [16, 17, 18] {
        s.sites[sq] = Some(Site::played(card("Valley"), 1, sq as u8));
    }
    s.sites[19] = Some(Site::played(card("Wormelow Tump"), 1, 19));
    let mut swapped = s.clone();
    swapped.sites[15] = Some(Site::played(card("Mismanaged Mortuary"), 1, 15));
    summon(&mut swapped);
    let spell = blink(&swapped, 1);
    summon(&mut s);
    assert!(!s.has_pending_response());
    assert!(s.apply(Player::P0, spell).is_err());
    assert_eq!(s.players[1].cemetery.as_slice(), [card("Blink")]);
    apply_action_without_hooks(&mut swapped, 0, spell).unwrap();
    finish(&mut swapped);
    assert_eq!(swapped.players[1].banished, [card("Blink")]);
}
