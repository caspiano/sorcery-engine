//! Official FAQs for Lacuna Entity.
use crate::support::*;

/// FAQ, Lacuna Entity, cast to the void: if it pulls in Sisters of Silence, "the Entity will briefly find itself in the void
/// without the voidwalk ability, and will be banished. It will have already pulled the other minion to its location". A
/// Hillock Basilisk "would be banished before it could disable the Entity".
#[test]
fn in_the_void_it_is_banished_with_the_sisters_it_pulls_in_but_outlives_a_basilisk() {
    for (name, entity_lives) in [("Sisters of Silence", false), ("Hillock Basilisk", true), ("Field Laborers", true)] {
        let mut state = realm();
        void(&mut state, &[7]);
        let pulled = put(&mut state, name, 1, at(6, Surface));
        unit_mut(&mut state, pulled).card = card(name);
        put(&mut state, "Foot Soldier", 1, at(12, Surface));
        let entity = cast_minion(&mut state, "Lacuna Entity", at(7, Void));
        act(&mut state, 0, Action::ChooseGenesisTarget { id: Some(pulled), at: None });
        assert!(!alive(&state, pulled) && state.players[1].banished.contains(&card(name)), "{name} has no voidwalk either");
        assert_eq!(alive(&state, entity), entity_lives, "{name}");
        assert_eq!(state.players[0].banished.contains(&card("Lacuna Entity")), !entity_lives);
        if entity_lives { assert!(!unit(&state, entity).is_disabled() && !unit(&state, entity).silenced); }
    }
}
