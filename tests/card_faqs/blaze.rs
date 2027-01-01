//! Official FAQs for Blaze.
use crate::support::*;
use sorcery_engine::movement::MovePath;

/// Player 0's Blazing minion on 5.
fn blazing(name: &str) -> (GameState, u16) {
    let mut state = realm();
    let walker = put(&mut state, name, 0, at(5, Surface));
    cast_magic(&mut state, "Blaze", Some(5), Some(walker));
    (state, walker)
}

fn walk(state: &mut GameState, unit_id: u16, squares: &[u8]) {
    let path = MovePath::from_steps(&squares.iter().map(|&sq| at(sq, Surface)).collect::<Vec<_>>()).unwrap();
    act(state, 0, Action::MoveByPath { unit_id, path, attack: None });
}

/// FAQ, Blaze: "resolve the move, then deal 2 damage at each departed location simultaneously, then resolve the attack."
#[test]
fn the_trail_burns_all_at_once_after_the_move_and_before_the_attack() {
    let (mut state, walker) = blazing("Bosk Troll");
    // Each Army is 2 damage from death, and leaves a Foot Soldier at each adjacent location, its own and the other Army's among them.
    let armies = [5, 6].map(|sq| put(&mut state, "Midland Army", 1, at(sq, Surface)));
    for army in armies { unit_mut(&mut state, army).damage = 6; }
    let target = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
    walk(&mut state, walker, &[6, 7]);
    assert_eq!(offers(&state, 1), armies.map(|unit_id| Action::OrderDeathrite { unit_id }), "both die before the attack");
    act(&mut state, 1, Action::OrderDeathrite { unit_id: armies[0] });
    assert_eq!((unit(&state, walker).sq, unit(&state, target).damage), (7, 0));
    for sq in [5, 6] {
        let soldiers: Vec<_> = state.units.iter().filter(|unit| unit.card == card("Foot Soldier") && unit.sq == sq).map(|unit| unit.damage).collect();
        assert_eq!(soldiers, [0, 0], "one from each Army came to {sq} after the fire");
    }
    act(&mut state, 0, Action::ChooseMoveAttack { attacker_id: walker, target: Some(AttackTarget::Unit(target)) });
    assert_eq!(unit(&state, target).damage, 3);
}

/// FAQ, Blaze: "Blaze will still only do 2 damage, since a unit is either along the trail, or not.
/// Each time the Blazing unit stops, it creates a separate trail of fire."
#[test]
fn a_location_left_twice_burns_once_for_each_stop() {
    let (mut state, walker) = blazing("Bosk Troll");
    let slugs = [5, 6].map(|sq| put(&mut state, "Ten-tonne Slug", 1, at(sq, Surface)));
    walk(&mut state, walker, &[6, 5, 10]);
    assert_eq!(slugs.map(|id| unit(&state, id).damage), [2, 2]);
    unit_mut(&mut state, walker).tapped = false;
    walk(&mut state, walker, &[5, 0]);
    assert_eq!(slugs.map(|id| unit(&state, id).damage), [4, 2]);
}

/// FAQ, Blaze: "No. Though it clearly departed its location, it never "stops" ... (Note that if the Blazing unit somehow
/// died while moving, then Blaze would in fact deal damage when the unit died.)"
#[test]
fn a_blazing_unit_burns_nothing_when_it_dies_unless_it_dies_moving() {
    let (mut state, walker) = blazing("Foot Soldier");
    let slug = put(&mut state, "Ten-tonne Slug", 1, at(5, Surface));
    let mut moving = state.clone();
    cast_magic(&mut state, "Zap!", Some(5), Some(walker));
    assert!(!alive(&state, walker));
    assert_eq!(unit(&state, slug).damage, 0);

    // Entering the enemy Briar Patch kills it.
    site(&mut moving, 6, 1, "Briar Patch");
    walk(&mut moving, walker, &[6, 7]);
    assert!(!alive(&moving, walker));
    assert_eq!(unit(&moving, slug).damage, 2);
}

/// FAQ, Blaze: "Is this magic damage?" "Yes. The source of the damage is the Blaze spell, not the unit."
#[test]
fn its_damage_is_magic_damage() {
    let (mut state, walker) = blazing("Bosk Troll");
    let mut foe = |name| put(&mut state, name, 1, at(5, Surface));
    let [bearer, mutation, slug] = ["Ten-tonne Slug", "Failed Mutation", "Ten-tonne Slug"].map(&mut foe);
    artifact(&mut state, "Amulet of Niniane", 1, at(5, Surface), Some(bearer));
    walk(&mut state, walker, &[6]);
    assert_eq!([bearer, mutation, slug].map(|id| unit(&state, id).damage), [0, 0, 2]);
}

/// FAQ, Blaze: "No, since the Megamoeba still occupies the sites and thus never departed."
#[test]
fn a_megamoeba_leaves_no_trail() {
    for (name, burn) in [("Megamoeba", 0), ("Bosk Troll", 2)] {
        let (mut state, walker) = blazing(name);
        let slugs = [5, 6].map(|sq| put(&mut state, "Ten-tonne Slug", 1, at(sq, Surface)));
        walk(&mut state, walker, &[6, 7]);
        assert_eq!(slugs.map(|id| unit(&state, id).damage), [burn; 2], "{name}");
        assert_eq!(unit(&state, walker).damage, 0);
    }
}
