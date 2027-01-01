//! Official FAQs for The Immortal Throne.
use crate::support::*;
use sorcery_engine::actions::{CastTarget, MinionCost};

fn draws(state: &GameState) -> bool {
    offers(state, 0).contains(&Action::DeclareDrawSplit { sites: 0 })
}

/// A realm with a Throne that has `level` counters, from a site and then minions that cost 1, 2, 3 and 4.
fn throne_at(level: usize) -> GameState {
    let mut state = realm();
    state.gain_mana(0, 20);
    artifact(&mut state, "The Immortal Throne", 0, at(18, Surface), None);
    void(&mut state, &[14]);
    for name in &["Pond", "Wild Boars", "Bosk Troll", "Ogre Goons", "Brown Bears"][..level] {
        if *name == "Pond" {
            hold(&mut state, 0, name);
            act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 14 });
        } else {
            cast_minion(&mut state, name, at(0, Surface));
        }
        act(&mut state, 0, Action::DeclareDrawSplit { sites: 0 });
        act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook });
    }
    state
}

/// FAQ, The Immortal Throne: "Cost in this case means 'printed cost.'"
#[test]
fn it_looks_at_the_printed_cost_of_a_discounted_spell() {
    // Arc Lightning costs 4, and a Mix Aer takes 3 off.
    for (level, draw) in [(1, false), (4, true)] {
        let mut state = throne_at(level);
        let me = avatar(&state, 0);
        let mix = artifact(&mut state, "Mix Aer", 0, at(2, Surface), Some(me));
        let target = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
        act(&mut state, 0, Action::ActivateAbility { source_id: mix, ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None } });
        let mana = state.available_mana(0);
        cast_magic(&mut state, "Arc Lightning", Some(7), Some(target));
        assert_eq!(mana - state.available_mana(0), 1);
        assert_eq!(draws(&state), draw, "level {level}");
    }
}

/// The same FAQ, on "an alternate casting cost".
#[test]
fn it_looks_at_the_printed_cost_of_a_minion_cast_for_another_cost() {
    // De Vermis Mysteriis lets its bearer cast Ogre Goons, which cost 3, for 5.
    for (level, draw) in [(3, true), (5, false)] {
        let mut state = throne_at(level);
        let me = avatar(&state, 0);
        artifact(&mut state, "De Vermis Mysteriis", 0, at(2, Surface), Some(me));
        hold(&mut state, 0, "Ogre Goons");
        let mana = state.available_mana(0);
        act(&mut state, 0, Action::CastSpell {
            source: CastSource::Hand(0), caster_id: me,
            target: CastTarget::Minion { dest: at(0, Surface), cost: MinionCost { alternate: true, use_mark: false } },
        });
        assert_eq!(mana - state.available_mana(0), 5);
        assert_eq!(draws(&state), draw, "level {level}");
    }
}
