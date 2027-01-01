//! Official FAQs for Karkemish Chimera.
use crate::support::*;

/// A Chimera on square 7 attacks the first `count` of Foot Soldiers A, B and C there. A Bosk Troll, unit D, is there too.
fn attacked(count: usize) -> (GameState, [u16; 3], u16) {
    let mut state = realm();
    let attacker_id = put(&mut state, "Karkemish Chimera", 0, at(7, Surface));
    let soldiers = [(); 3].map(|()| put(&mut state, "Foot Soldier", 1, at(7, Surface)));
    let troll = put(&mut state, "Bosk Troll", 1, at(7, Surface));
    act(&mut state, 0, Action::AttackUnit { attacker_id, target_id: soldiers[0] });
    for &id in &soldiers[1..count] {
        act(&mut state, 0, Action::ChooseMoveAttack { attacker_id, target: Some(AttackTarget::Unit(id)) });
    }
    if count < 3 { act(&mut state, 0, Action::ChooseMoveAttack { attacker_id, target: None }); }
    (state, soldiers, troll)
}

fn defended_by(state: &GameState, id: u16) -> Action {
    Action::Defend { units: 1 << state.unit_index(id).unwrap() }
}

/// FAQ, Karkemish Chimera: "Units A, B, and C are being attacked; can unit D defend the attack and protect A, B, and C, or
/// just one of them?" "Just one; you must choose unit A, B, or C to be defended."
#[test]
fn a_defender_protects_only_one_of_the_attacked_units() {
    for protected in 0..3 {
        let (mut state, soldiers, troll) = attacked(3);
        for _ in 0..protected { act(&mut state, 1, Action::Defend { units: 0 }); }
        let defend = defended_by(&state, troll);
        act(&mut state, 1, defend);
        act(&mut state, 1, Action::StayInFight { stay: false });
        assert!(offers(&state, 1).is_empty(), "the Troll can't defend another one");
        for slot in (0..3).filter(|&slot| slot != protected) {
            act(&mut state, 0, Action::AllocateDamage { target_id: soldiers[slot], amount: 1 });
        }
        assert!(!state.has_pending_response());
        assert_eq!(soldiers.map(|id| alive(&state, id)), [0, 1, 2].map(|slot| slot == protected));
        assert_eq!((unit(&state, soldiers[protected]).damage, alive(&state, troll)), (0, false), "the Troll takes the other 4");
    }
}

/// FAQ, Karkemish Chimera: "Can unit A defend the attack against B, so that B takes no damage?" "No, since A is already
/// being attacked, they cannot take the Defend reaction."
#[test]
fn an_attacked_unit_cannot_defend_another() {
    let (mut state, _, troll) = attacked(3);
    for _ in 0..3 {
        assert_eq!(offers(&state, 1), [Action::Defend { units: 0 }, defended_by(&state, troll)], "only the Troll can");
        act(&mut state, 1, Action::Defend { units: 0 });
    }
    let (state, [_, b, c], _) = attacked(1);
    for id in [b, c] { assert!(offers(&state, 1).contains(&defended_by(&state, id)), "they can when only A is attacked"); }
}
