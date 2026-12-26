use crate::hooks::CardHooks;

pub fn register(table: &mut [CardHooks]) {
    crate::hooks::trap_effects::register(table);
    for (id, trap) in crate::generated_rule_permissions::damage_traps() {
        assert!(table[id].trap.replace(trap).is_none(), "duplicate trap at {id}");
    }
}
