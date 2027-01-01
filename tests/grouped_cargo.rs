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
