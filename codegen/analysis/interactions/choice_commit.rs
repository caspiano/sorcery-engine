//! Exercise every transfer marked exact at a choice, before later prompts settle.
use super::*;
use Resource::{Banished, Collection, Hand, Spellbook};
use sorcery_engine::{cards::CardId, engine::HandChoice};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn zones(s: &GameState) -> BTreeMap<(Role, Resource), Vec<CardId>> {
    [Role::Controller, Role::Opponent]
        .into_iter()
        .zip(&s.players)
        .flat_map(|(role, p)| {
            [
                ((role, Hand), p.hand.clone()),
                ((role, Spellbook), p.spellbook.to_vec()),
                ((role, Collection), p.collection.clone()),
                ((role, Banished), p.banished.clone()),
            ]
        })
        .collect()
}

fn play(s: &mut GameState, player: u8, action: Action) {
    let registry = StaticScriptRegistry::build();
    assert!(
        expand_actions_with(s, player, &registry).contains(&action),
        "{action:?}"
    );
    apply_action_with::<false, _>(s, player, action, &registry, &mut vec![]).unwrap();
}

fn commit(s: &mut GameState, player: u8, action: Action, terms: &[&Term], chosen: &[CardId]) {
    let mut expected = zones(s);
    assert!(
        apply_action_with::<false, _>(
            s,
            1 - player,
            action,
            &StaticScriptRegistry::build(),
            &mut vec![]
        )
        .is_err()
    );
    assert_eq!(zones(s), expected);

    assert_eq!(terms.len(), chosen.len());
    for (term, &card) in terms.iter().zip(chosen) {
        assert_eq!(term.branch, Branch::Success);
        assert_eq!(
            term.quantity,
            Some(Bounds {
                min: 1,
                max: Some(1)
            })
        );
        let Op::Transfer(from, to) = term.op else {
            panic!("unexpected commit {term:?}")
        };
        let source = expected.get_mut(&(term.role, from)).unwrap();
        let index = source.iter().position(|&held| held == card).unwrap();
        let taken = source.remove(index);
        expected.get_mut(&(term.role, to)).unwrap().push(taken);
    }
    play(s, player, action);
    assert_eq!(zones(s), expected);
}

fn realm(name: &str) -> GameState {
    let deck = || DeckSpec {
        avatar: card("Elementalist"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut s = main_phase_realm(deck, 17, "Valley");
    for (sq, site) in s.sites.iter_mut().enumerate() {
        let kind = ["Valley", "Spire", "Arid Desert", "Stream"][sq % 4];
        *site = Some(Site::played(card(kind), 0, sq as u8));
    }
    for (p, sq) in [(0, 0), (1, 19)] {
        let i = s.unit_index(s.players[p].avatar_unit_id).unwrap();
        s.units[i].sq = sq;
    }
    s.players[0].hand.push(card(name));
    s.gain_mana(0, 15);
    s
}

#[test]
fn committed_transfers_match_the_chosen_cards_and_owners() {
    let (_, report) = catalogue_report();
    let mut covered = std::collections::BTreeSet::new();
    for row in report.occurrences.values() {
        let terms: Vec<_> = row
            .ability
            .terms
            .iter()
            .filter(|t| t.exact_at == Some(ExactAt::ChoiceCommit))
            .collect();
        let Some(first) = terms.first() else { continue };
        let mut s = realm(&row.ability.card);
        let cast = Action::CastMagic {
            hand_idx: 0,
            caster_id: s.players[0].avatar_unit_id,
            target_sq: None,
            target_unit: None,
        };
        let Op::Transfer(from, to) = first.op else {
            panic!("unexpected commit {first:?}")
        };
        covered.insert((from, to));
        match (from, to) {
            (Spellbook, Hand) => {
                s.players[0]
                    .spellbook
                    .extend(["Zap!", "Blink", "Rescue"].map(card));
                play(&mut s, 0, cast);
                commit(
                    &mut s,
                    0,
                    Action::ChooseLookedDeckCard { slot: 1 },
                    &terms,
                    &[card("Blink")],
                );
                // The card is already in hand while bottom ordering remains open.
                assert!(
                    expand_actions_with(&s, 0, &StaticScriptRegistry::build())
                        .contains(&Action::ChooseLookedDeckCard { slot: 0 })
                );
            }
            (Hand, Banished) => {
                for (chooser, name) in [(0, "Barrow Wight"), (1, "Blink")] {
                    let mut trial = s.clone();
                    trial.players[1].hand = vec![card("Zap!"), card(name)];
                    play(&mut trial, 0, cast);
                    let action = Action::ChooseHandCard {
                        choice: HandChoice::Banish {
                            owner: 1,
                            hand_idx: 1,
                        },
                    };
                    commit(&mut trial, chooser, action, &terms, &[card(name)]);
                }
            }
            (Hand, Collection) => {
                let give = card("Scarecrow");
                let take = card("Wiccan Tools");
                s.sites[6] = None;
                s.players[0].hand.push(give);
                s.players[0].collection = vec![card("Just a Rock"), take];
                play(&mut s, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
                let before = zones(&s);
                let mut declined = s.clone();
                play(&mut declined, 0, Action::ChooseEntity { entity_id: None });
                assert_eq!(zones(&declined), before);
                let pick = |c| Action::ChooseCard { card: Some(c) };
                play(&mut s, 0, pick(give));
                assert_eq!(zones(&s), before);
                commit(&mut s, 0, pick(take), &terms, &[give, take]);
            }
            _ => panic!("untested choice transfer {first:?}"),
        }
    }
    assert_eq!(
        covered,
        [(Spellbook, Hand), (Hand, Banished), (Hand, Collection)].into()
    );
}
