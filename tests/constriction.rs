use sorcery_engine::{
    actions::expand_actions_without_hooks,
    cards::card_by_name,
    effects::{move_unit_to, summon_token_at, untap_unit},
    engine::{Action, DeckSpec, apply_action_without_hooks, check_state_based, create_game_with_first},
    grid::{Loc, Region},
    state::{Phase, Site},
};
#[test]
fn constrict_replaces_only_the_next_actual_untap_and_only_while_bound() {
    for step in [false, true] {
        let card = |name| card_by_name(name).unwrap();
        let deck = DeckSpec {
            avatar: card("Sorcerer"),
            atlas: vec![],
            spellbook: vec![],
            collection: vec![],
        };
        let mut s = create_game_with_first([deck.clone(), deck], 42, 0);
        s.turn = 4;
        s.phase = Phase::Main;
        for sq in 0..20 {
            s.sites[sq] = Some(Site::played(card("Spire"), 0, sq as u8));
        }
        let region = Region::Surface;
        let source_id = summon_token_at(&mut s, "Tringh Constrictor", 0, 6, region).unwrap();
        let sq = if step { 7 } else { 6 };
        let target_id = summon_token_at(&mut s, "Foot Soldier", 1, sq, region).unwrap();
        let i = s.unit_index(source_id).unwrap();
        s.units[i].entered_turn = 1;
        s.units[i].stealth = true;
        let act = Action::Constrict {
            source_id,
            target_id,
            at: Loc { sq, region },
        };
        assert!(expand_actions_without_hooks(&s, 0).contains(&act));
        assert!(apply_action_without_hooks(&mut s, 1, act).is_err());
        assert!(s.units[i].stealth);
        let mut warded = s.clone();
        let j = warded.unit_index(target_id).unwrap();
        warded.units[j].ward = true;
        let mut allied = warded.clone();
        allied.units[j].controller = 0;
        allied.units[j].owner = 0;
        apply_action_without_hooks(&mut allied, 0, act).unwrap();
        assert_eq!(allied.units[j].carried_by, Some(source_id));
        assert!(allied.units[j].is_disabled());

        apply_action_without_hooks(&mut warded, 0, act).unwrap();
        assert!(!warded.units[j].ward);
        assert_eq!(warded.units[j].carried_by, None);
        assert!(!warded.units[i].stealth);

        apply_action_without_hooks(&mut s, 0, act).unwrap();
        assert!(!s.units[i].stealth, "constrict is a special ability");
        let j = s.unit_index(target_id).unwrap();
        assert!(s.units[j].is_disabled());
        assert_eq!(s.units[j].carried_by, Some(source_id));
        let mut freed = s.clone();
        move_unit_to(&mut freed, target_id, 10, region);
        check_state_based(&mut freed);
        untap_unit(&mut freed, source_id);
        assert!(!freed.units[freed.unit_index(source_id).unwrap()].tapped);
        assert!(!freed.units[freed.unit_index(target_id).unwrap()].is_disabled());
        s.units[i].skip_untap = true;
        untap_unit(&mut s, source_id);
        check_state_based(&mut s);
        assert!(s.unit_index(target_id).is_some());
        untap_unit(&mut s, source_id);
        check_state_based(&mut s);
        assert!(s.unit_index(target_id).is_none());
        assert!(s.units[s.unit_index(source_id).unwrap()].tapped);
        untap_unit(&mut s, source_id);
        assert!(!s.units[s.unit_index(source_id).unwrap()].tapped);
    }
}
