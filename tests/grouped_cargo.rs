use sorcery_engine::{
    effects::summon_token_at,
    engine::create_game_in_format,
    prelude::*,
    state::{Artifact, Site},
};

fn board(carrier: &str, count: usize) -> (GameState, u16, Vec<u16>, Vec<u16>) {
    let card = |name| card_by_name(name).unwrap();
    let deck = DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut s = create_game_in_format([deck.clone(), deck], 1, 0, GameFormat::Constructed);
    s.phase = Phase::Main;
    s.turn = 3;
    for (sq, site) in s.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    let carrier = summon_token_at(&mut s, carrier, 0, 6, Region::Surface).unwrap();
    let riders = (0..count)
        .map(|_| summon_token_at(&mut s, "Foot Soldier", 0, 6, Region::Surface).unwrap())
        .collect();
    let artifacts = (0..2)
        .map(|_| {
            let id = s.alloc_id();
            s.artifacts.push(Artifact {
                facing: 0,
                id,
                card: card("Bull Whip"),
                owner: 0,
                controller: 0,
                sq: 6,
                region: Region::Surface,
                carried_by: None,
                tapped: false,
            });
            id
        })
        .collect();
    (s, carrier, riders, artifacts)
}

fn cargo(action: &Action) -> bool {
    matches!(
        action,
        Action::PickUp { .. }
            | Action::Drop { .. }
            | Action::PickUpCargo { .. }
            | Action::DropCargo { .. }
    )
}

fn compare(s: &GameState) {
    let exhaustive = s.actions(Player::P0);
    let grouped = s.grouped_actions(Player::P0);
    let mut expected = exhaustive.iter().copied().filter(cargo).collect::<Vec<_>>();
    assert_eq!(
        grouped.actions,
        exhaustive
            .into_iter()
            .filter(|a| !cargo(a))
            .collect::<Vec<_>>()
    );
    for group in grouped.cargo {
        let artifacts = group.artifacts().collect::<Vec<_>>();
        let passengers = group.passengers().collect::<Vec<_>>();
        for subset in 0..(1usize << (artifacts.len() + passengers.len())) {
            let selected = |ids: &[u16], offset| {
                ids.iter()
                    .enumerate()
                    .filter_map(|(i, &id)| (subset & (1usize << (offset + i)) != 0).then_some(id))
                    .collect::<Vec<_>>()
            };
            let a = selected(&artifacts, 0usize);
            let u = selected(&passengers, artifacts.len());
            let choice = group.select(&a, &u);
            if subset == 0 || u.len() > group.passenger_limit() {
                assert!(choice.is_none());
                continue;
            }
            let index = expected.iter().position(|x| Some(*x) == choice).unwrap();
            expected.swap_remove(index);
        }
    }
    assert!(expected.is_empty());
}

#[test]
fn mixed_groups_cover_exhaustive_actions_and_commit_together() {
    let (mut s, carrier, riders, mut artifacts) = board("Beast of Burden", 3);
    compare(&s);
    assert!(s.grouped_actions(Player::P1).cargo.is_empty());
    assert!(sorcery_engine::actions::expand_actions_without_hooks(&s, 2).is_empty());
    let action = {
        let offers = s.grouped_actions(Player::P0);
        let group = offers
            .cargo
            .iter()
            .find(|g| g.carrier() == carrier && g.is_pickup())
            .unwrap();
        assert!(group.select(&[], &[carrier]).is_none());
        assert!(group.select(&[], &[riders[0], riders[0]]).is_none());
        assert!(group.select(&[artifacts[0], artifacts[0]], &[]).is_none());
        assert!(group.select(&[riders[0]], &[]).is_none());
        artifacts.reverse();
        group.select(&artifacts, &riders).unwrap()
    };
    s.apply(Player::P0, action).unwrap();
    compare(&s);
    let drop = {
        let offers = s.grouped_actions(Player::P0);
        let group = offers
            .cargo
            .iter()
            .find(|g| g.carrier() == carrier && !g.is_pickup())
            .unwrap();
        group.select(&artifacts, &riders).unwrap()
    };
    s.apply(Player::P0, drop).unwrap();
    assert!(s.units.iter().all(|u| u.carried_by.is_none()));
    assert!(s.artifacts.iter().all(|a| a.carried_by.is_none()));
}

#[test]
fn single_passenger_and_phase_restrictions_are_preserved() {
    let (mut s, carrier, riders, _) = board("Phantom Steed", 2);
    compare(&s);
    {
        let offers = s.grouped_actions(Player::P0);
        let group = offers
            .cargo
            .iter()
            .find(|g| g.carrier() == carrier && g.is_pickup())
            .unwrap();
        assert_eq!(group.passenger_limit(), 1);
        assert!(group.select(&[], &riders).is_none());
    }
    for phase in [Phase::Start, Phase::Over, Phase::Mulligan] {
        s.phase = phase;
        assert!(s.grouped_actions(Player::P0).cargo.is_empty());
    }
}

#[test]
fn large_pickups_do_not_require_a_subset_list() {
    let (s, carrier, riders, artifacts) = board("Beast of Burden", 28);
    let offers = s.grouped_actions(Player::P0);
    let group = offers.cargo.iter().find(|g| g.carrier() == carrier && g.is_pickup()).unwrap();
    assert_eq!(group.passenger_limit(), 28);
    assert!(matches!(group.select(&artifacts, &riders[..14]), Some(Action::PickUpCargo { cargo, .. }) if cargo.is_full()));
    assert!(group.select(&artifacts, &riders[..15]).is_none(), "one action names up to 16 cards");
}

/// A carrier under 50 allies and 2 artifacts, after an action that names 16 of the allies.
fn open_load() -> (GameState, u16, Vec<u16>, Vec<u16>) {
    let (mut s, carrier, riders, artifacts) = board("Beast of Burden", 50);
    assert_eq!(s.units.len(), 53);
    let before = s.units.clone();
    s.apply(Player::P0, Action::PickUpCargo { unit_id: carrier, cargo: Picks::new(&riders[..16]).unwrap() }).unwrap();
    assert_eq!(format!("{:?}", s.units), format!("{before:?}"), "nothing moves before the load is complete");
    (s, carrier, riders, artifacts)
}

fn carried(s: &GameState, carrier: u16) -> Vec<u16> {
    let units = s.units.iter().filter(|unit| unit.carried_by == Some(carrier)).map(|unit| unit.id);
    let mut cargo: Vec<_> = units.chain(s.artifacts.iter().filter(|item| item.carried_by == Some(carrier)).map(|item| item.id)).collect();
    cargo.sort_unstable();
    cargo
}

#[test]
fn a_full_action_leaves_the_load_open_for_the_rest_of_the_cargo() {
    let (open, carrier, riders, artifacts) = open_load();
    assert!(open.actions(Player::P1).is_empty());
    let group = open.grouped_actions(Player::P0);
    assert_eq!(group.actions, [Action::FinishSelection]);
    let [group] = &group.cargo[..] else { panic!("one load") };
    assert_eq!(group.passengers().collect::<Vec<_>>(), riders[16..]);
    assert_eq!(group.artifacts().collect::<Vec<_>>(), artifacts);

    let pick = |ids: &[u16]| Action::PickUpCargo { unit_id: carrier, cargo: Picks::new(ids).unwrap() };
    for refused in [
        Action::EndTurn, pick(&riders[..1]), pick(&[riders[20], riders[3]]), pick(&[carrier]),
        Action::PickUpCargo { unit_id: riders[20], cargo: [riders[21]].into() },
        Action::DropCargo { unit_id: carrier, cargo: [riders[20]].into() },
    ] {
        let mut s = open.clone();
        assert!(s.apply(Player::P0, refused).is_err(), "{refused:?}");
        assert_eq!(format!("{s:?}"), format!("{open:?}"));
    }

    let mut finished = open.clone();
    finished.apply(Player::P0, Action::FinishSelection).unwrap();
    assert_eq!(carried(&finished, carrier), riders[..16]);

    // An action with room to spare ends the load.
    let mut all = open.clone();
    for part in riders[16..48].chunks(16) {
        all.apply(Player::P0, pick(part)).unwrap();
        assert!(carried(&all, carrier).is_empty());
    }
    all.apply(Player::P0, pick(&[riders[48], riders[49], artifacts[0]])).unwrap();
    assert_eq!(carried(&all, carrier), [&riders[..], &artifacts[..1]].concat());
    assert!(all.grouped_actions(Player::P0).actions.contains(&Action::EndTurn));
}

#[test]
fn a_load_of_any_size_is_one_call_by_id() {
    for count in [14, 15, 30, 50] {
        let (mut s, carrier, riders, artifacts) = board("Beast of Burden", count);
        let load = [&riders[..], &artifacts[..]].concat();
        for pickup in [true, false] {
            s.apply_cargo(Player::P0, carrier, pickup, &artifacts, &riders).unwrap();
            assert_eq!(carried(&s, carrier), if pickup { &load[..] } else { &[] }, "{count} riders");
            assert!(!s.has_pending_response());
        }
    }
}

#[test]
fn apply_by_id_follows_reordered_passengers() {
    let (mut s, carrier, riders, artifacts) = board("Beast of Burden", 3);
    let a = s.unit_index(riders[0]).unwrap();
    let b = s.unit_index(riders[1]).unwrap();
    s.units.swap(a, b);
    s.artifacts.swap(0, 1);
    assert!(matches!(
        s.apply_cargo(Player::P0, carrier, true, &[], &[u16::MAX]),
        Err(ActionError::InvalidChoice(_))
    ));
    s.apply_cargo(Player::P0, carrier, true, &artifacts[..1], &riders[..1])
        .unwrap();
    assert_eq!(s.units[b].carried_by, Some(carrier));
    assert_eq!(s.units[a].carried_by, None);
    assert_eq!(s.artifacts[1].carried_by, Some(carrier));
    assert_eq!(s.artifacts[0].carried_by, None);
}

#[test]
fn hosted_large_cargo_remains_selectable_and_validated() {
    use sorcery_engine::engine::ChoicePurpose;
    use sorcery_engine::session::{Choice, Session, SubmitError};
    let (s, carrier, riders, artifacts) = board("Beast of Burden", 40);
    let candidates = s.policy_actions_with(Player::P0, &StaticScriptRegistry::build());
    assert!(candidates.len() < 1000);
    assert!(candidates.iter().any(|a| matches!(a, Action::PickUpCargo { cargo, .. } if cargo.is_full())));
    let mut game = Session::from_study_state(s);
    let p = 0.try_into().unwrap();
    let d = game.decision(p).unwrap();
    game.check_projection(&d).unwrap();
    let i = d.cargo_groups().iter().position(|g| g.carrier == carrier && g.pickup).unwrap();
    assert_eq!(d.cargo_groups()[i].passengers, riders);
    assert!(d.cargo_choice(i, &[], &[]).is_none());
    assert!(d.cargo_choice(i, &[], &[riders[1], riders[1]]).is_none());
    assert!(d.cargo_choice(i, &[riders[0]], &[]).is_none());
    assert!(d.cargo_choice(i, &[], &riders[..17]).is_none());
    for cargo in [Picks::NONE, [carrier].into(), [u16::MAX].into(), [riders[0], u16::MAX].into()] {
        assert_eq!(game.submit(p, &d, Choice::Cargo { group: i, cargo }), Err(SubmitError::InvalidChoice));
    }
    let choice = d.cargo_choice(i, &artifacts[1..], &riders[3..18]).unwrap();
    #[cfg(feature = "serde")]
    let choice = serde_json::from_str(&serde_json::to_string(&choice).unwrap()).unwrap();
    game.submit(p, &d, choice).unwrap();
    assert_eq!(game.submit(p, &d, choice), Err(SubmitError::Stale));

    let rest = game.decision(p).unwrap();
    game.check_projection(&rest).unwrap();
    assert_eq!(rest.observation().choice_purpose, Some(ChoicePurpose::ContinueLoad { unit_id: carrier }));
    let [menu] = rest.cargo_groups() else { panic!("the same load") };
    assert_eq!((&menu.artifacts[..], &menu.passengers[..]), (&artifacts[..1], &[&riders[..3], &riders[18..]].concat()[..]));
    game.submit(p, &rest, rest.cargo_choice(0, &[], &riders[18..23]).unwrap()).unwrap();
    assert_eq!(carried(game.state(), carrier), [&riders[3..23], &artifacts[1..]].concat());

    let mut state = game.state().clone();
    state.apply_cargo(Player::P0, carrier, false, &artifacts[1..], &riders[3..23]).unwrap();
    assert!(carried(&state, carrier).is_empty());
}

#[test]
fn policy_keeps_full_order_through_the_flat_cargo_limit() {
    let (mut s, carrier, _, _) = board("Beast of Burden", 16);
    s.artifacts.clear();
    assert_eq!(
        s.grouped_actions(Player::P0)
            .cargo
            .iter()
            .find(|g| g.carrier() == carrier)
            .unwrap()
            .combination_count(),
        65535
    );
    assert_eq!(
        s.actions(Player::P0),
        s.policy_actions_with(Player::P0, &StaticScriptRegistry::build())
    );
}

#[test]
fn policy_finishes_or_fills_an_open_load() {
    let (open, carrier, riders, artifacts) = open_load();
    let candidates = open.policy_actions_with(Player::P0, &StaticScriptRegistry::build());
    assert!(candidates.contains(&Action::FinishSelection));
    assert!(candidates.contains(&Action::PickUp { unit_id: carrier, artifact_id: artifacts[1] }));
    let cargo = Picks::new(&riders[16..32]).unwrap();
    assert!(candidates.contains(&Action::PickUpCargo { unit_id: carrier, cargo }));
}
