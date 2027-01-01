//! Official FAQs for Harbinger.
use crate::support::*;
use sorcery_engine::engine::{CastTarget, MinionCost, SiteTarget};

/// FAQ, Harbinger: "Reroll any duplicated results until you have three unique squares."
#[test]
fn setup_always_marks_three_different_squares() {
    let deck = |avatar| DeckSpec {
        avatar: card(avatar), atlas: vec![card("Valley"); 4], spellbook: vec![card("Bosk Troll"); 4], collection: vec![],
    };
    let mut seen = 0;
    for seed in 0..300 {
        let state = create_game_in_format([deck("Harbinger"), deck("Sorcerer")], seed, 0, GameFormat::Constructed);
        assert_eq!(state.harbinger_squares[0].count_ones(), 3, "seed {seed}");
        assert_eq!(state.harbinger_squares[1], 0);
        seen |= state.harbinger_squares[0];
    }
    assert_eq!(seen, (1 << 20) - 1, "every square can be marked");
}

/// FAQ, Harbinger: does the ability combine with Elder Ruins, Troubled Town or Peculiar Port? "Yes! It's effectively a
/// passive ability that can be used whenever you cast a spell on your turn."
#[test]
fn a_minion_that_another_card_lets_you_cast_to_a_marked_square_costs_1_less() {
    for (source, spell, region, cost) in [
        ("Elder Ruins", "Shoggoth", Underwater, 6), ("Troubled Town", "Eltham Townsfolk", Surface, 1),
        ("Peculiar Port", "Horrible Hybrids", Surface, 3),
    ] {
        for marked in [true, false] {
            let mut state = realm_for("Harbinger", "Sorcerer");
            state.harbinger_squares[0] = 1 | 1 << 14 | 1 << if marked { 6 } else { 12 };
            state.players[0].collection = vec![card(spell)];
            if source == "Elder Ruins" {
                site(&mut state, 6, 0, source);
                let offering = put(&mut state, "Foot Soldier", 0, at(6, Surface));
                act(&mut state, 0, Action::ActivateSite { sq: 6, target: SiteTarget::Offering(offering) });
            } else {
                void(&mut state, &[6]);
                hold(&mut state, 0, source);
                act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
            }
            let caster_id = avatar(&state, 0);
            let cast = |cost| Action::CastSpell {
                source: CastSource::Collection(card(spell)), caster_id, target: CastTarget::Minion { dest: at(6, region), cost },
            };
            let choices = offers(&state, 0);
            assert!(choices.contains(&cast(MinionCost::NORMAL)), "{source}");
            assert_eq!(choices.contains(&cast(MinionCost::MARKED)), marked, "{source}");
            let mana = state.available_mana(0);
            act(&mut state, 0, cast(if marked { MinionCost::MARKED } else { MinionCost::NORMAL }));
            assert_eq!(mana - state.available_mana(0), cost - u16::from(marked), "{source}");
            let minion = unit(&state, named(&state, spell));
            assert_eq!((minion.sq, minion.region), (6, region));

            // That was this turn's only use.
            hold(&mut state, 0, "Wild Boars");
            let discounted = |action: &Action| matches!(action, Action::CastSpell { target: CastTarget::Minion { cost: MinionCost::MARKED, .. }, .. });
            assert_eq!(offers(&state, 0).iter().any(discounted), !marked, "{source}");
        }
    }
}
