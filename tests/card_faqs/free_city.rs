//! Official FAQs for Free City.
use crate::support::*;

const HERE: u8 = 6;

fn attack(region: Region, target_id: u16) -> Action {
    Action::SiteAttack { at: at(HERE, region), target_id }
}

/// FAQ, Free City: "Clearly burrowed units are 'here.' Airborne and Stealthed units are also 'here.' But, to attack Airborne
/// or Stealth, a unit needs some special ability (e.g. Airborne, Ranged, etc.)"
#[test]
fn it_attacks_burrowed_units_but_not_airborne_or_stealthed_ones() {
    let mut state = realm();
    site(&mut state, HERE, 0, "Free City");
    let plain = put(&mut state, "Bosk Troll", 1, at(HERE, Surface));
    let burrowed = put(&mut state, "Cave Trolls", 1, at(HERE, Underground));
    let airborne = put(&mut state, "Cloud Spirit", 1, at(HERE, Surface));
    let stealthed = put(&mut state, "Bosk Troll", 1, at(HERE, Surface));
    unit_mut(&mut state, stealthed).stealth = true;
    put(&mut state, "Bosk Troll", 1, at(7, Surface));
    let attacks = |state: &GameState| offers(state, 0).into_iter().filter(|action| matches!(action, Action::SiteAttack { .. })).collect::<Vec<_>>();
    assert_eq!(attacks(&state), [attack(Surface, plain), attack(Underground, burrowed)]);

    let mut exposed = state.clone();
    unit_mut(&mut exposed, airborne).silenced = true;
    unit_mut(&mut exposed, stealthed).stealth = false;
    let all = [attack(Surface, plain), attack(Underground, burrowed), attack(Surface, airborne), attack(Surface, stealthed)];
    assert_eq!(attacks(&exposed), all);

    act(&mut state, 0, attack(Underground, burrowed));
    assert!(!alive(&state, burrowed), "3 damage");
}

/// FAQ, Free City: "Can Free City attack the turn it enters play?" "Yes, because only minions are subject to summoning sickness."
#[test]
fn it_can_attack_on_the_turn_it_enters() {
    let mut state = realm();
    site(&mut state, 7, 0, "Rubble");
    let target_id = put(&mut state, "Bosk Troll", 1, at(7, Surface));
    hold(&mut state, 0, "Free City");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    let minion = cast_minion(&mut state, "Bosk Troll", at(7, Surface));
    let offered = offers(&state, 0);
    assert!(!offered.contains(&Action::AttackUnit { attacker_id: minion, target_id }), "the new minion can't attack yet");
    act(&mut state, 0, Action::SiteAttack { at: at(7, Surface), target_id });
    assert!(!alive(&state, target_id), "3 damage");
}

/// FAQ, Free City: "If an oversized unit occupies Free City while it attacks a different site, can Free City defend against
/// that attack?" "No, since the attack is not happening on Free City."
#[test]
fn it_defends_only_against_an_attack_on_its_own_square() {
    for (sq, defends) in [(7, false), (HERE, true)] {
        let mut state = realm();
        site(&mut state, HERE, 1, "Free City");
        site(&mut state, 7, 1, "Valley");
        // The Giant stands on both sites.
        let giant = put(&mut state, "Mountain Giant", 0, at(6, Surface));
        let life = unit(&state, avatar(&state, 1)).life;
        act(&mut state, 0, Action::AttackSite { attacker_id: giant, sq });
        assert_eq!(offers(&state, 1).contains(&Action::DefendWithSite), defends, "attack on {sq}");
        if defends {
            act(&mut state, 1, Action::DefendWithSite);
            act(&mut state, 1, Action::Defend { units: Picks::NONE });
        }
        assert_eq!(unit(&state, giant).damage, if defends { 3 } else { 0 });
        assert_eq!(unit(&state, avatar(&state, 1)).life, life - 8);
    }
}
