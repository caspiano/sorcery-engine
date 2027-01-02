use sorcery_engine::{
    actions::expand_actions_without_hooks,
    cards::{CardId, card_by_name},
    effects::summon_token_at,
    engine::{Action, DeckSpec, apply_action_without_hooks, create_game_with_first},
    grid::Region,
    state::{Artifact, Phase, Site},
};
fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}
fn deck(name: &str) -> DeckSpec {
    DeckSpec {
        avatar: card(name),
        atlas: vec![card("Windmill"); 12],
        spellbook: vec![],
        collection: vec![],
    }
}
#[test]
fn marks_survive_setup_and_split_only_the_construction_limit() {
    let mut d = deck("Seeker");
    for row in 1..=4 {
        for col in ['A', 'B', 'D', 'E'] {
            d.spellbook
                .push(card(&format!("Treasure Map [X={col}{row}]")));
        }
        assert!(card_by_name(&format!("Treasure Map [X=C{row}]")).is_none());
    }
    assert!(d.validate_marks().is_ok());
    let mut ordinary = d.clone();
    ordinary.avatar = card("Sorcerer");
    assert!(ordinary.validate_marks().is_err());
    let mut dupe = d.clone();
    dupe.spellbook.extend([d.spellbook[0]; 3]);
    assert!(dupe.validate_marks().is_err());
    dupe.spellbook = vec![card("Treasure Map")];
    assert!(dupe.validate_marks().is_err());
    let s = create_game_with_first([d, deck("Sorcerer")], 42, 0);
    let mut marks: Vec<_> = s.players[0]
        .spellbook
        .iter()
        .chain(&s.players[0].hand)
        .filter_map(|c| c.marked_square())
        .collect();
    marks.sort();
    assert_eq!(marks, (0..20).filter(|x| x % 5 != 2).collect::<Vec<_>>());
}

#[test]
fn carried_maps_stack_transfer_and_banish_once_at_the_owners_x() {
    let mut s = create_game_with_first([deck("Seeker"), deck("Sorcerer")], 42, 0);
    s.phase = Phase::Main;
    s.turn = 4;
    for sq in 0..20 {
        s.sites[sq] = Some(Site::played(card("Windmill"), 0, sq as u8));
    }
    let first = summon_token_at(&mut s, "Foot Soldier", 0, 6, Region::Surface).unwrap();
    let other = summon_token_at(&mut s, "Foot Soldier", 0, 6, Region::Surface).unwrap();
    let speed = |s: &sorcery_engine::state::GameState, id| {
        s.movement_range(&s.units[s.unit_index(id).unwrap()])
    };
    let ids = [s.alloc_id(), s.alloc_id()];
    for (id, map) in ids
        .into_iter()
        .zip(["Treasure Map [X=B2]", "Treasure Map [X=A2]"])
    {
        s.artifacts.push(Artifact {
            id,
            card: card(map),
            owner: 0,
            controller: 0,
            sq: 6,
            region: Region::Surface,
            carried_by: Some(first),
            tapped: false,
            facing: 0,
        });
    }
    assert_eq!(speed(&s, first), 3);
    s.artifacts[0].carried_by = Some(other);
    assert_eq!((speed(&s, first), speed(&s, other)), (2, 2));
    let use_map = |artifact_id| Action::ClaimTreasure { artifact_id };
    assert!(apply_action_without_hooks(&mut s, 0, use_map(ids[1])).is_err());
    let claim = use_map(ids[0]);
    assert!(expand_actions_without_hooks(&s, 0).contains(&claim));
    apply_action_without_hooks(&mut s, 0, claim).unwrap();
    assert!(apply_action_without_hooks(&mut s, 0, claim).is_err());
    assert_eq!(
        s.artifacts
            .iter()
            .filter(|a| a.card == card("Treasure") && a.sq == 6)
            .count(),
        5
    );
    assert_eq!(speed(&s, other), 1);
    assert_eq!(
        s.players[0].banished.last().unwrap().marked_square(),
        Some(6)
    );
    assert!(expand_actions_without_hooks(&s, 0).contains(&Action::AvatarDrawSite));
}

// Codex, East and West: "From the First Player's point of view, the East is the eight squares to the right of the
// central column." So both players read X=B2 from the same seat.
#[test]
fn both_players_read_their_maps_from_the_first_players_seat() {
    for (first, spot) in [(0, 6), (1, 13)] {
        for owner in [0, 1] {
            let mut offered = Vec::new();
            for sq in 0..20 {
                let mut s = create_game_with_first([deck("Seeker"), deck("Seeker")], 42, first);
                s.phase = Phase::Main;
                s.turn = 4;
                s.active_player = owner;
                for sq in 0..20 { s.sites[sq] = Some(Site::played(card("Windmill"), 0, sq as u8)); }
                let id = s.alloc_id();
                let bearer = summon_token_at(&mut s, "Foot Soldier", owner, sq, Region::Surface).unwrap();
                s.artifacts.push(Artifact {
                    id, card: card("Treasure Map [X=B2]"), owner, controller: owner, sq, region: Region::Surface,
                    carried_by: Some(bearer), tapped: false, facing: 0,
                });
                if expand_actions_without_hooks(&s, owner).contains(&Action::ClaimTreasure { artifact_id: id }) { offered.push(sq); }
            }
            assert_eq!(offered, [spot], "player {first} goes first, and player {owner} owns the map");
        }
    }
}

// Seeker: each map "gives the bearer Movement +1". Vivien the Enchantress has that ability for her own side.
#[test]
fn vivien_gives_her_side_the_movement_of_an_enemy_seekers_maps() {
    let mut s = create_game_with_first([deck("Sorcerer"), deck("Seeker")], 42, 0);
    s.phase = Phase::Main;
    s.turn = 4;
    for sq in 0..20 {
        s.sites[sq] = Some(Site::played(card("Windmill"), 0, sq as u8));
    }
    let soldier = summon_token_at(&mut s, "Foot Soldier", 0, 6, Region::Surface).unwrap();
    let id = s.alloc_id();
    s.artifacts.push(Artifact {
        id, card: card("Treasure Map [X=B2]"), owner: 1, controller: 1, sq: 6, region: Region::Surface,
        carried_by: Some(soldier), tapped: false, facing: 0,
    });
    let speed = |s: &sorcery_engine::state::GameState| s.movement_range(&s.units[s.unit_index(soldier).unwrap()]);
    assert_eq!(speed(&s), 1, "the Seeker is an enemy");
    let vivien = summon_token_at(&mut s, "Vivien the Enchantress", 0, 7, Region::Surface).unwrap();
    assert_eq!(speed(&s), 2);
    let slot = s.unit_index(vivien).unwrap();
    s.units[slot].silenced = true;
    assert_eq!(speed(&s), 1);
}
