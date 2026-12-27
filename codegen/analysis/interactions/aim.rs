//! Compare one activation with one collision. A collision can still be
//! replaced, so attempted damage is measured on a separate control target.
use super::*;
use crate::dsl::book;
use sorcery_engine::{
    cards::Elements,
    engine::{Activation, CardinalDirection},
};

fn exact_amount(term: &Term) -> i32 {
    let bounds = term.quantity.expect("missing amount");
    assert_eq!(bounds.max, Some(bounds.min));
    bounds.min
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card_by_name("Sorcerer").unwrap(),
        atlas: vec![card_by_name("Valley").unwrap(); 15],
        spellbook: vec![card_by_name("Foot Soldier").unwrap(); 30],
        collection: vec![],
    };
    let mut s = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    s.phase = Phase::Main;
    s.turn = 3;
    for (sq, site) in s.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    for (p, sq) in [(0, 0), (1, 19)] {
        let index = s.unit_index(s.players[p].avatar_unit_id).unwrap();
        s.units[index].sq = sq;
        s.players[p].hand.clear();
    }
    s
}

fn next_turn(s: &mut GameState, registry: &StaticScriptRegistry) {
    for p in [0, 1] {
        apply_action_with::<false, _>(s, p, Action::EndTurn, registry, &mut vec![]).unwrap();
        if s.phase != Phase::Main {
            let chooser = s.action_player();
            let draw = Action::DrawChoice {
                deck: sorcery_engine::engine::DeckChoice::Spellbook,
            };
            assert!(expand_actions_with(s, chooser, registry).contains(&draw));
            apply_action_with::<false, _>(s, chooser, draw, registry, &mut vec![]).unwrap();
        }
        assert_eq!(s.phase, Phase::Main);
        assert_eq!(s.active_player, 1 - p);
    }
}

#[test]
fn projectile_payment_and_fire_replacement_match_one_live_collision() {
    let (_, report) = catalogue_report();
    let registry = StaticScriptRegistry::build();
    let phoenix = book::AskelonPhoenix::NAME;
    let replacement = &report.occurrences[&format!("{phoenix}#Static/0")];
    assert!(replacement.effects.listens.contains(&Event::Damage));
    assert!(!replacement.effects.emits.contains(&Event::Damage));
    assert!(
        replacement
            .ability
            .terms
            .iter()
            .any(|t| t.op == Op::Write(Resource::Damage, Change::Prevent)
                && t.layer == Some(Layer::Replacement))
    );
    let boost = replacement
        .ability
        .terms
        .iter()
        .find(|t| t.op == Op::Write(Resource::Power, Change::Add))
        .unwrap();
    assert_eq!(boost.duration, Lifetime::Turn);

    for name in [
        book::Cherubim::NAME,
        book::FlametongueNewt::NAME,
        book::SunspearTribe::NAME,
    ] {
        let source = card_by_name(name).unwrap();
        let fire = source.def().elements.0 & Elements::FIRE != 0;
        let terms = &report.occurrences[&format!("{name}#Activated/0")]
            .ability
            .terms;
        let payment = terms
            .iter()
            .find(|t| {
                matches!(
                    t.op,
                    Op::Write(Resource::Tapped | Resource::Activation, Change::Set)
                )
            })
            .unwrap();
        let (tap, reusable_next_turn) = match (payment.op, payment.duration) {
            (Op::Write(Resource::Tapped, Change::Set), Lifetime::Instant) => (true, true),
            (Op::Write(Resource::Activation, Change::Set), Lifetime::Turn) => (false, true),
            (Op::Write(Resource::Activation, Change::Set), Lifetime::Permanent) => (false, false),
            pair => panic!("unexpected activation cost on {name}: {pair:?}"),
        };
        let damage = terms
            .iter()
            .find(|t| t.op == Op::Emit(Event::Damage))
            .unwrap();
        assert_eq!(damage.scope, Scope::AlongPath);
        let mut initial = realm();
        let id = summon_token_at(&mut initial, name, 0, 6, Region::Surface).unwrap();
        let index = initial.unit_index(id).unwrap();
        initial.units[index].entered_turn = 1;
        let shoot = Action::ActivateAbility {
            source_id: id,
            ability: Activation::Aim(CardinalDirection::East),
        };
        for (target, ward) in [
            (book::ArmyOfTheDead::NAME, false),
            (phoenix, false),
            (phoenix, true),
        ] {
            let mut s = initial.clone();
            let victim = summon_token_at(&mut s, target, 1, 8, Region::Surface).unwrap();
            let index = s.unit_index(victim).unwrap();
            s.units[index].ward = ward;
            let power = |s: &GameState| s.unit_attack(&s.units[s.unit_index(victim).unwrap()]);
            let before = power(&s);
            let mut trace = vec![];
            let mana = s.available_mana(0);
            assert!(expand_actions_with(&s, 0, &registry).contains(&shoot));
            apply_action_with::<true, _>(&mut s, 0, shoot, &registry, &mut trace).unwrap();
            assert_eq!(s.units[s.unit_index(id).unwrap()].tapped, tap, "{name}");
            assert!(!expand_actions_with(&s, 0, &registry).contains(&shoot));
            assert!(apply_action_with::<true, _>(&mut s, 0, shoot, &registry, &mut trace).is_err());
            assert_eq!(
                trace
                    .iter()
                    .filter(|h| h.card == source && matches!(h.hook_kind, HookKind::Activate))
                    .count(),
                1
            );
            let collisions: Vec<_> = trace
                .iter()
                .filter_map(|hit| match hit.hook_kind {
                    HookKind::ProjectileHit { source: card } if card == source => Some(hit.card),
                    _ => None,
                })
                .collect();
            assert_eq!(collisions, [card_by_name(target).unwrap()]);
            assert_eq!(s.available_mana(0), mana);
            let replaced = target == phoenix && fire;
            let hit = &s.units[s.unit_index(victim).unwrap()];
            assert_eq!(
                i32::from(hit.damage),
                if replaced || ward {
                    0
                } else {
                    exact_amount(damage)
                },
                "{name} hit {target}"
            );
            assert_eq!(
                i32::from(power(&s) - before),
                if replaced { exact_amount(boost) } else { 0 },
                "{name} hit {target}"
            );
            assert_eq!(hit.ward, ward && replaced, "{name} hit {target}");
            if ward {
                next_turn(&mut s, &registry);
                assert_eq!(power(&s), before);
                assert_eq!(
                    expand_actions_with(&s, 0, &registry).contains(&shoot),
                    reusable_next_turn,
                    "{name}"
                );
            }
        }
    }
}
