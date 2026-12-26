use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{NativeCast, ScriptRegistry};
use sorcery_engine::generated_cards::CARD_COUNT;
use sorcery_engine::generated_effects::native_group_cast;
use sorcery_engine::StaticScriptRegistry;

#[test]
fn native_group_spells_come_from_one_declaration() {
    let registry = StaticScriptRegistry::build();
    let declared = ["Holy Nova", "Poison Nova", "Minor Explosion"];
    let native = NativeCast::AreaDamage;
    for name in declared {
        let card = card_by_name(name).unwrap();
        assert_eq!(native_group_cast(card), Some(native), "{name}");
        assert_eq!(registry.native_cast(card), Some(native), "{name}");
        assert!(registry.on_cast(card).is_none(), "{name} must use only its native program");
    }
    // A river site can only cast fire spells, so Holy Nova joining the lookup must not make it castable there.
    assert_eq!(card_by_name("Holy Nova").unwrap().def().thresholds.fire, 0);
    let others = (0..CARD_COUNT as u16)
        .map(CardId)
        .filter(|card| declared.iter().all(|name| card_by_name(name) != Some(*card)))
        .filter(|&card| native_group_cast(card).is_some() || registry.native_cast(card).is_some())
        .count();
    assert_eq!(others, 0);
}
