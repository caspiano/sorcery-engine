//! Official FAQs for Rowdy Boys.
use crate::support::*;
use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities};

/// FAQ, Rowdy Boys: "After effects concurrent with striking (e.g. after gaining life via Daperyll Vampire), but before any
/// Deathrite abilities resolve. It's in the same moment that Stealth would break due to striking."
#[test]
fn they_untap_before_the_deathrite_of_the_undead_they_kill() {
    // Corruptor's Mortals are Undead, so Sir Mordred is. His Deathrite waits for a target.
    let mut state = realm_for("Sorcerer", "Corruptor");
    let mordred = put(&mut state, "Sir Mordred", 1, at(7, Surface));
    let boys = put(&mut state, "Rowdy Boys", 0, at(7, Surface));
    let troll = put(&mut state, "Bosk Troll", 0, at(8, Surface));
    grant_abilities(&mut state, boys, card("Daperyll Vampire"), GrantDuration::ThisTurn);
    unit_mut(&mut state, boys).power_mod = 5;
    unit_mut(&mut state, boys).stealth = true;
    let me = avatar(&state, 0);
    unit_mut(&mut state, me).life = 5;
    act(&mut state, 0, Action::AttackUnit { attacker_id: boys, target_id: mordred });
    let kill = |id| Action::ChooseEntity { entity_id: Some(id) };
    assert!(offers(&state, 1).contains(&kill(boys)), "the Boys have lost Stealth");
    assert!(!unit(&state, boys).stealth && !unit(&state, boys).tapped);
    assert_eq!(unit(&state, me).life, 13, "healed by 8 damage");
    act(&mut state, 1, kill(troll));
    assert!(!alive(&state, troll) && alive(&state, boys));
}

/// Rowdy Boys: "Untaps after striking Undead." Corruptor makes the same Mortal Undead.
#[test]
fn they_stay_tapped_after_striking_the_living() {
    for (player_one, tapped) in [("Sorcerer", true), ("Corruptor", false)] {
        let mut state = realm_for("Sorcerer", player_one);
        let boys = put(&mut state, "Rowdy Boys", 0, at(7, Surface));
        let soldier = put(&mut state, "Foot Soldier", 1, at(7, Surface));
        act(&mut state, 0, Action::AttackUnit { attacker_id: boys, target_id: soldier });
        assert!(!alive(&state, soldier));
        assert_eq!(unit(&state, boys).tapped, tapped, "{player_one}");
    }
}
