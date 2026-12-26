// SPDX-License-Identifier: MPL-2.0
//! Privileged diagnostic stream. Never send this output to a player.
use serde_json::json;
use sorcery_engine::{
    StaticScriptRegistry,
    actions::expand_actions_with,
    cards::card_by_name,
    ecs::snapshot,
    engine::{Action, DeckSpec, create_game_with_first},
};

fn main() {
    let atlas = ["Valley"; 10];
    let spellbook = ["Bosk Troll"; 10];
    let avatar = "Sorcerer";
    let id = |name| card_by_name(name).unwrap();
    let deck = DeckSpec {
        avatar: id(avatar),
        atlas: atlas.map(id).to_vec(),
        spellbook: spellbook.map(id).to_vec(),
        collection: vec![],
    };
    let registry = StaticScriptRegistry::build();
    let seed = 17;
    let first = 0;
    let mut state = create_game_with_first([deck.clone(), deck], seed, first);
    let list = json!({"avatar": avatar, "atlas": atlas, "spellbook": spellbook, "collection": []});
    let header = json!({
        "schema": "sorcery-opening-v1",
        "version": env!("CARGO_PKG_VERSION"),
        "revision": std::env::var("SORCERY_REVISION").ok(),
        "seed": seed, "first": first, "decks": [list, list]
    });
    println!("{header}");
    for step in 0..3 {
        let (player, action) = match step {
            0 => (0, Action::KeepHand),
            1 => (1, Action::KeepHand),
            _ => {
                let player = state.action_player();
                let offers = expand_actions_with(&state, player, &registry);
                (player, offers.into_iter().next().expect("opening action"))
            }
        };
        let record = snapshot::attempt(&mut state, step, player, action, &registry);
        println!("{record}");
        assert_eq!(record["result"]["variant"], "Advanced");
    }
}
