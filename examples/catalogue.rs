//! List each card with its compiled effects and registered hooks.
//! An entry is evidence of registration, not rule coverage.
use sorcery_engine::effects::ScriptRegistry;
use sorcery_engine::generated_cards::CARDS;
use sorcery_engine::generated_effects::CARD_IR;
use sorcery_engine::StaticScriptRegistry;

fn main() {
    let registry = StaticScriptRegistry::build();
    assert_eq!(CARDS.len(), CARD_IR.len());
    println!(
        "id\tname\tkind\ttarget\tcast\tgenesis\tdeathrite\tstart\tend\tstatic_mana\taura_mana\tstatic_power\thooks"
    );
    for (i, (card, ir)) in CARDS.iter().zip(CARD_IR).enumerate() {
        let id = sorcery_engine::cards::CardId(i.try_into().unwrap());
        assert_eq!(id.def().name, card.name);
        assert!(!card.name.contains(['\t', '\n', '\r']));
        let hooks = [
            ("cast", registry.on_cast(id).is_some()),
            ("genesis", registry.genesis(id).is_some()),
            ("deathrite", registry.deathrite(id).is_some()),
            ("start", registry.start_of_turn(id).is_some()),
            ("end", registry.end_of_turn(id).is_some()),
            (
                "artifact_end",
                registry.artifact_end_of_every_turn(id).is_some(),
            ),
            ("activate0", registry.on_activate(id, 0).is_some()),
            ("ability0", registry.unit_ability(id, 0).is_some()),
            ("trap", registry.trap_ability(id).is_some()),
            ("movement", registry.site_movement(id).is_some()),
            ("movement_damage", registry.site_movement_damage(id).is_some()),
        ];
        let names: Vec<_> = hooks
            .iter()
            .filter_map(|&(name, present)| present.then_some(name))
            .collect();
        println!(
            "{i}\t{}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{}\t{}\t{}\t{}",
            card.name,
            card.card_type,
            ir.target,
            ir.on_cast,
            ir.genesis,
            ir.deathrite,
            ir.start_of_turn,
            ir.end_of_turn,
            ir.static_extra_mana,
            ir.aura_extra_mana,
            ir.static_power,
            if names.is_empty() {
                "-".to_owned()
            } else {
                names.join(",")
            }
        );
    }
}
