use sorcery_engine::engine::TopCast;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckSpec, apply_action_without_hooks, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    for (player, square) in [(0, 6), (1, 19)] {
        let slot = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[slot].sq = square;
    }
    state
}

fn with_mana(state: &mut GameState, amount: u16) {
    assert!(state.pay_mana(0, (state.available_mana(0) - amount) as u8));
    assert_eq!(state.available_mana(0), amount);
}

fn cast_at(sq: u8) -> Action {
    Action::CastMinion {
        hand_idx: 0,
        sq,
        region: Region::Surface,
    }
}

fn offered(state: &GameState, action: Action) -> bool {
    expand_actions_with(state, 0, &NoopRegistry).contains(&action)
}

#[test]
fn rarity_discounts_share_offer_and_payment_and_only_apply_to_matching_destinations() {
    for (site, minion) in [
        ("Hamlet", "Bosk Troll"),
        ("Town", "Dwarven Digging Team"),
        ("Major City", "Angel Ascendant"),
    ] {
        let mut state = realm();
        state.sites[7] = Some(Site::played(card(site), 0, 7));
        state.players[0].hand = vec![card(minion)];
        with_mana(&mut state, 1);
        assert!(offered(&state, cast_at(7)));
        assert!(!offered(&state, cast_at(6)));
        assert_eq!(
            apply_action_without_hooks(&mut state, 0, cast_at(6)),
            Err("not enough mana")
        );

        let mut wrong_rarity = state.clone();
        wrong_rarity.players[0].hand[0] = card(if site == "Hamlet" {
            "Dwarven Digging Team"
        } else {
            "Bosk Troll"
        });
        assert!(!offered(&wrong_rarity, cast_at(7)));

        let mut silenced = state.clone();
        silenced.sites[7].as_mut().unwrap().silenced = true;
        assert!(!offered(&silenced, cast_at(7)));
        assert_eq!(
            apply_action_without_hooks(&mut silenced, 0, cast_at(7)),
            Err("not enough mana")
        );
        assert_eq!(silenced.available_mana(0), 1);
        assert_eq!(silenced.players[0].hand, [card(minion)]);

        apply_action_without_hooks(&mut state, 0, cast_at(7)).unwrap();
        assert_eq!(state.available_mana(0), 0);
        assert!(
            state
                .units
                .iter()
                .any(|unit| unit.card == card(minion) && unit.sq == 7)
        );
    }
}

#[test]
fn camelot_reaches_nearby_sites_and_a_replaced_camelot_loses_its_discount() {
    let mut state = realm();
    state.sites[7] = Some(Site::played(card("Camelot"), 0, 7));
    state.players[0].hand = vec![card("Crown Prince")];
    with_mana(&mut state, 2);

    assert!(offered(&state, cast_at(7)));
    assert!(offered(&state, cast_at(13)));
    assert!(!offered(&state, cast_at(19)));

    let mut replacement = state.clone();
    replacement.sites[7] = Some(Site::played(card("Valley"), 0, 7));
    assert!(!offered(&replacement, cast_at(13)));
    assert_eq!(
        apply_action_without_hooks(&mut replacement, 0, cast_at(13)),
        Err("not enough mana")
    );
    apply_action_without_hooks(&mut state, 0, cast_at(13)).unwrap();
    assert_eq!(state.available_mana(0), 0);
}

#[test]
fn dragons_use_the_lair_discount_and_threshold_waiver_from_hand_and_cradle() {
    let mut state = realm();
    state.sites[7] = Some(Site::played(card("Dragonlord's Lair"), 0, 7));
    let dragon = card("Ancient Dragon");
    assert!(!state.thresholds_of(0).meets(dragon.def().thresholds));
    let bearer = summon_token_at(&mut state, "Field Laborers", 0, 7, Region::Surface).unwrap();
    state.players[0].hand = vec![card("Cradle of Etherrum")];
    let cradle = state.next_id;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: bearer,
        },
    )
    .unwrap();

    let mut hand = state.clone();
    hand.players[0].hand = vec![dragon];
    with_mana(&mut hand, 6);
    let action = cast_at(7);
    assert!(offered(&hand, action));
    assert!(!offered(&hand, cast_at(6)));
    assert_eq!(
        apply_action_without_hooks(&mut hand, 0, cast_at(6)),
        Err("threshold not met")
    );

    let mut silenced = hand.clone();
    silenced.sites[7].as_mut().unwrap().silenced = true;
    assert!(!offered(&silenced, action));
    assert_eq!(
        apply_action_without_hooks(&mut silenced, 0, action),
        Err("threshold not met")
    );
    assert_eq!(silenced.players[0].hand, [dragon]);
    assert_eq!(silenced.available_mana(0), 6);
    apply_action_without_hooks(&mut hand, 0, action).unwrap();
    assert_eq!(hand.available_mana(0), 0);

    state.players[0].spellbook = [card("Zap!"), dragon].into_iter().collect();
    with_mana(&mut state, 5);
    let from_cradle = Action::CastSpell {
        source: CastSource::SpellbookTop(TopCast::AtArtifact { artifact_id: cradle }),
        caster_id: state.players[0].avatar_unit_id,
        target: CastTarget::minion(Loc {
            sq: 7,
            region: Region::Surface,
        }),
    };
    assert!(offered(&state, from_cradle));
    apply_action_without_hooks(&mut state, 0, from_cradle).unwrap();
    assert_eq!(state.available_mana(0), 0);
    assert_eq!(state.players[0].spellbook.as_slice(), &[card("Zap!")]);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == dragon && unit.sq == 7)
    );
}
