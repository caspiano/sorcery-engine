//! Official FAQs for Searing Truth.
use crate::support::*;

/// FAQ, Searing Truth: "Unless resolving on the storyline, X cost spells are treated as costing zero."
#[test]
fn a_revealed_x_spell_costs_zero() {
    for (drawn, damage) in [(["Arcane Barrage", "Twist of Fate"], 0), (["Arcane Barrage", "Zap!"], 1), (["Fireball", "Arcane Barrage"], 4)] {
        let mut state = realm();
        state.players[1].spellbook.extend(drawn.map(card));
        let victim = avatar(&state, 1);
        cast_magic(&mut state, "Searing Truth", None, Some(victim));
        assert_eq!(state.players[1].hand.len(), 2);
        assert_eq!(unit(&state, victim).life, 20 - damage, "{drawn:?}");
    }
}
