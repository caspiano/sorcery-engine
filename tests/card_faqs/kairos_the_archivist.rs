//! Official FAQs for Kairos the Archivist.
use crate::support::*;
use sorcery_engine::engine::{SiteSelection, SiteTarget, SlotOrder};

const KAIROS: u8 = 12;

/// Player 0 casts Kairos, who archives the realm.
fn archive(state: &mut GameState) {
    cast_minion(state, "Kairos the Archivist", at(KAIROS, Surface));
}

/// Player 0 kills Kairos with a Lightning Bolt, and every archived card returns.
#[track_caller]
fn rewind(state: &mut GameState) {
    cast_magic(state, "Lightning Bolt", Some(KAIROS), None);
    assert!(state.players[0].banished.contains(&card("Kairos the Archivist")));
}

/// A minion that is a card of its own and not a token, so it has a zone to go to.
fn put_card(state: &mut GameState, name: &str, player: u8, place: Loc) -> u16 {
    let id = put(state, name, player, place);
    unit_mut(state, id).card = card(name);
    id
}

/// Player 0 casts Earthquake. The sites on `anchor`, east, north and northeast of it go to these slots of the same list.
fn earthquake(state: &mut GameState, anchor: u8, slots: [u8; 4]) {
    cast_magic(state, "Earthquake", None, None);
    let order = SlotOrder::new(&slots).unwrap();
    act(state, 0, Action::ChooseSites { sites: SiteSelection::Permutation { anchor, order } });
}

fn step(state: &mut GameState, unit_id: u16, sq: u8) {
    act(state, 0, Action::MoveUnit { unit_id, dest: at(sq, Surface) });
    if offers(state, 0).contains(&Action::ChooseMoveAttack { attacker_id: unit_id, target: None }) {
        act(state, 0, Action::ChooseMoveAttack { attacker_id: unit_id, target: None });
    }
}

fn place_of(state: &GameState, id: u16) -> Loc {
    at(unit(state, id).sq, unit(state, id).region)
}

fn sites(state: &GameState, squares: [u8; 4]) -> [Option<&'static str>; 4] {
    squares.map(|sq| state.sites[usize::from(sq)].map(|site| site.card.def().name))
}

/// FAQ, Kairos the Archivist, on an artifact cast to a unit that then moves: "The artifact gets left behind, wherever it
/// is. It's like we're rewinding time, not actually moving cards around."
#[test]
fn a_returning_unit_leaves_a_newer_artifact_behind() {
    let mut state = realm();
    let troll = put(&mut state, "Bosk Troll", 0, at(7, Surface));
    let old = artifact(&mut state, "Sword and Shield", 0, at(7, Surface), Some(troll));
    archive(&mut state);
    hold(&mut state, 0, "Key to the City");
    act(&mut state, 0, Action::CastCarriedArtifact { hand_idx: 0, unit_id: troll });
    let new = state.artifacts.iter().map(|artifact| artifact.id).max().unwrap();
    step(&mut state, troll, 8);
    let place = |state: &GameState, id| {
        let artifact = state.artifacts.iter().find(|artifact| artifact.id == id).unwrap();
        (artifact.sq, artifact.carried_by)
    };
    assert_eq!([place(&state, old), place(&state, new)], [(8, Some(troll)); 2]);
    rewind(&mut state);
    assert_eq!(place_of(&state, troll), at(7, Surface));
    assert_eq!([place(&state, old), place(&state, new)], [(7, Some(troll)), (8, None)]);
}

/// Kairos returns player 0's Avatar to square 2, and no site. Ersatz Platz was there, but it was moved to square 3 and
/// banished. The new site there is in the way of the Pond that returns.
fn stranded() -> GameState {
    let mut state = realm();
    site(&mut state, 2, 0, "Ersatz Platz");
    site(&mut state, 3, 0, "Pond");
    state.players[0].collection = vec![card("Steppe")];
    archive(&mut state);
    earthquake(&mut state, 2, [1, 0, 2, 3]);
    assert_eq!(unit(&state, avatar(&state, 0)).sq, 3);
    act(&mut state, 0, Action::PlayCollectionSite { card: card("Steppe"), sq: 3 });
    assert!(state.players[0].banished.contains(&card("Ersatz Platz")));
    rewind(&mut state);
    assert_eq!(sites(&state, [1, 2, 3, 4]), [Some("Pond"), None, Some("Pond"), Some("Valley")]);
    assert_eq!(unit(&state, avatar(&state, 0)).sq, 2);
    state
}

/// FAQ, Kairos the Archivist: "Can your avatar end up in the void after Kairos dies?" "If it does happen, the mandatory
/// actions rule will apply to you, and if you have a site in hand, you'll be required to play it."
#[test]
fn an_avatar_left_in_the_void_must_play_a_site_under_itself() {
    let mut state = stranded();
    assert!(offers(&state, 0).contains(&Action::EndTurn), "nothing is mandatory without a site in hand");
    state.players[0].hand = vec![card("Valley"), card("Bosk Troll")];
    assert_eq!(offers(&state, 0), [Action::AvatarPlaySite { hand_idx: 0, sq: 2 }]);
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 2 });
    assert_eq!(place_of(&state, avatar(&state, 0)), at(2, Surface));
    assert!(offers(&state, 0).contains(&Action::EndTurn));
}

/// FAQ, Kairos the Archivist: "Can your avatar end up in the void after Kairos dies?" "It's theoretically possible!" Codex,
/// Void: a void square "only has a single location, the void". So the Avatar can target the void, and not the surface.
#[test]
fn an_avatar_left_in_the_void_is_in_the_void_region() {
    let mut state = stranded();
    hold(&mut state, 0, "Lightning Bolt");
    let bolt = |sq| Action::CastMagic { hand_idx: 0, caster_id: avatar(&state, 0), target_sq: Some(sq), target_unit: None };
    assert_eq!([2, 12].map(|sq| offers(&state, 0).contains(&bolt(sq))), [true, false], "{:?}", place_of(&state, avatar(&state, 0)));
}

/// FAQ, Kairos the Archivist: "When we 'return all archived cards to their recorded state,' do all changes happen
/// simultaneously?" "Yes."
#[test]
fn everything_returns_at_once() {
    // Two sites have changed places. Neither is in the way of the other.
    let mut state = realm();
    let troll = put_card(&mut state, "Bosk Troll", 0, at(6, Surface));
    archive(&mut state);
    assert_eq!(sites(&state, [5, 6, 10, 11]), [Some("Pond"), Some("Wasteland"), Some("Wasteland"), Some("Spire")]);
    earthquake(&mut state, 5, [1, 0, 2, 3]);
    assert_eq!(sites(&state, [5, 6, 10, 11]), [Some("Wasteland"), Some("Pond"), Some("Wasteland"), Some("Spire")]);
    assert!(!alive(&state, troll), "Earthquake burrowed it");
    rewind(&mut state);
    assert_eq!(sites(&state, [5, 6, 10, 11]), [Some("Pond"), Some("Wasteland"), Some("Wasteland"), Some("Spire")]);
    assert_eq!(place_of(&state, troll), at(6, Surface));
    assert_eq!(state.players[0].banished, [card("Kairos the Archivist")]);

    // A site and the Troll on it return together, so the Troll is never in the void.
    let mut state = realm();
    site(&mut state, 6, 0, "Cloud City");
    void(&mut state, &[7]);
    let troll = put_card(&mut state, "Bosk Troll", 0, at(6, Surface));
    archive(&mut state);
    act(&mut state, 0, Action::ActivateSite { sq: 6, target: SiteTarget::Destination(7) });
    assert_eq!(place_of(&state, troll), at(7, Surface));
    rewind(&mut state);
    assert_eq!(sites(&state, [6, 7, 8, 9]), [Some("Cloud City"), None, Some("Valley"), Some("Pond")]);
    assert_eq!(place_of(&state, troll), at(6, Surface));
}

/// FAQ, Kairos the Archivist, on Earthquake: "The sites that were originally on squares 3, 8, and 9 go back to where they
/// were, all simultaneously. The Lone Tower does not change squares because it was not an archived card. If it's now in the
/// way and in square 3, 8, or 9, it will get banished by the site that's returning there."
#[test]
fn returning_sites_banish_a_newer_site_only_if_it_is_in_the_way() {
    // Squares 3, 4, 8 and 9 of the FAQ are 2, 3, 7 and 8 here.
    for (slots, shaken, tower_stays) in [
        ([1, 2, 3, 0], ["Valley", "Wasteland", "Lone Tower", "Spire"], false),
        ([2, 1, 3, 0], ["Valley", "Lone Tower", "Wasteland", "Spire"], true),
    ] {
        let mut state = realm();
        void(&mut state, &[3]);
        archive(&mut state);
        hold(&mut state, 0, "Lone Tower");
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
        earthquake(&mut state, 2, slots);
        assert_eq!(sites(&state, [2, 3, 7, 8]), shaken.map(Some));
        rewind(&mut state);
        assert_eq!(sites(&state, [2, 3, 7, 8]), [Some("Wasteland"), tower_stays.then_some("Lone Tower"), Some("Spire"), Some("Valley")]);
        assert_eq!(state.players[0].banished.contains(&card("Lone Tower")), !tower_stays);
        assert_eq!(state.players[0].banished.len(), 2 - usize::from(tower_stays), "only Kairos and a Tower in the way");
    }
}

/// FAQ, Kairos the Archivist: "If Kairos archived the realm with Rubble in it, then Rubble will replace whatever sites are
/// there when cards return to their recorded state, banishing any sites in the way!"
#[test]
fn returning_rubble_banishes_the_site_that_replaced_it() {
    let mut state = realm();
    state.sites[7] = Some(Site { is_rubble: true, ..Site::played(card("Rubble"), 0, 7) });
    archive(&mut state);
    hold(&mut state, 0, "Lone Tower");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    assert_eq!(state.sites[7].unwrap().card, card("Lone Tower"));
    rewind(&mut state);
    assert!(state.sites[7].is_some_and(|site| site.is_rubble && site.card == card("Rubble")));
    assert!(state.players[0].banished.contains(&card("Lone Tower")));
}

/// FAQ, Kairos the Archivist: "When a card is 'returned to its recorded state,' does it move or enter the location?" "No. It
/// does not enter the location; simply place it wherever the picture shows. This is not movement."
#[test]
fn a_returning_minion_neither_leaves_nor_enters_a_site() {
    let mut state = realm();
    // The Pit kills each minion that enters it. The Patch deals 1 damage to each enemy that enters or leaves it.
    site(&mut state, 7, 1, "Bottomless Pit");
    site(&mut state, 8, 1, "Briar Patch");
    let troll = put_card(&mut state, "Bosk Troll", 0, at(7, Surface));
    archive(&mut state);
    step(&mut state, troll, 8);
    assert_eq!(unit(&state, troll).damage, 1);

    let mut walked = state.clone();
    unit_mut(&mut walked, troll).tapped = false;
    step(&mut walked, troll, 7);
    assert!(!alive(&walked, troll), "the Pit kills it when it walks back");

    rewind(&mut state);
    assert_eq!((place_of(&state, troll), unit(&state, troll).damage), (at(7, Surface), 0));
}

/// Makes a change to a unit `before` Kairos archives the realm, or after that. Then the unit dies, and Kairos returns it.
fn archived(mut state: GameState, unit_id: u16, before: bool, change: impl Fn(&mut GameState)) -> GameState {
    if before { change(&mut state); }
    archive(&mut state);
    if !before { change(&mut state); }
    let sq = unit(&state, unit_id).sq;
    cast_magic(&mut state, "Lightning Bolt", Some(sq), None);
    assert!(!alive(&state, unit_id));
    rewind(&mut state);
    assert_eq!(unit(&state, unit_id).damage, 0);
    state
}

/// FAQ, Kairos the Archivist, on what the archive includes: "whether a unit has used its Pick Up and Drop ability for the
/// turn, the controller of a Mesmerized minion, or if there's an ongoing effect on a minion like Power of Flight".
#[test]
fn the_archive_includes_used_abilities_control_and_effects_on_a_minion() {
    for before in [true, false] {
        let mut state = realm();
        let troll = put_card(&mut state, "Bosk Troll", 0, at(7, Surface));
        let [first, second] = [(); 2].map(|()| artifact(&mut state, "Key to the City", 0, at(7, Surface), None));
        let pick_up = |artifact_id| Action::PickUp { unit_id: troll, artifact_id };
        let state = archived(state, troll, before, |state| act(state, 0, pick_up(first)));
        assert_eq!(state.artifacts.iter().find(|artifact| artifact.id == first).unwrap().carried_by, before.then_some(troll));
        assert_eq!(offers(&state, 0).contains(&pick_up(second)), !before, "picked up before the archive: {before}");

        let mut state = realm();
        let troll = put_card(&mut state, "Bosk Troll", 1, at(7, Surface));
        let state = archived(state, troll, before, |state| cast_magic(state, "Mesmerism", None, Some(troll)));
        assert_eq!((unit(&state, troll).controller, unit(&state, troll).owner), (u8::from(!before), 1));

        let mut state = realm();
        let troll = put_card(&mut state, "Bosk Troll", 0, at(7, Surface));
        let mut state = archived(state, troll, before, |state| cast_magic(state, "Power of Flight", None, Some(troll)));
        let flies = |state: &GameState| state.unit_keywords(unit(state, troll)).has(Keywords::AIRBORNE);
        assert_eq!(flies(&state), before);
        for _ in 0..2 { pass_turn(&mut state); }
        assert!(!flies(&state), "it lasts until the next turn, as it did when it was cast");
    }
}

/// FAQ, Kairos the Archivist, on a card "returned to its recorded state": "No, it is not entering the realm. Genesis,
/// Stealth, Lance, etc. will not trigger."
#[test]
fn a_returning_minion_does_not_enter_the_realm() {
    let gains = |state: &GameState, id: u16| {
        let lances = state.artifacts.iter().filter(|artifact| artifact.card == card("Lance")).count();
        (state.players[0].hand.len(), unit(state, id).stealth, lances)
    };
    // Land Surveyor: "Genesis: Draw a site."
    for (name, entering) in [("Land Surveyor", (1, false, 0)), ("Band of Thieves", (0, true, 0)), ("Purple Knight", (0, false, 1))] {
        let mut state = realm();
        let id = cast_minion(&mut state, name, at(6, Surface));
        assert_eq!(gains(&state, id), entering, "{name} enters");

        let mut state = realm();
        let id = put_card(&mut state, name, 0, at(6, Surface));
        unit_mut(&mut state, id).stealth = false;
        state.artifacts.clear();
        assert_eq!(gains(&state, id), (0, false, 0));
        let state = archived(state, id, true, |_| {});
        assert_eq!(gains(&state, id), (0, false, 0), "{name} returns");
    }
}

/// FAQ, Kairos the Archivist: "Do I archive global effects like Critical Strike?" "No, since it's not an 'archived card,' but
/// instead an ongoing effect that hasn't yet been applied."
#[test]
fn a_critical_strike_is_not_archived() {
    // Critical Strike: "The next time an ally strikes a unit this turn, it deals double damage."
    for (before, spent, damage) in [(true, true, 3), (true, false, 6), (false, true, 3), (false, false, 6)] {
        let mut state = realm();
        let attacker_id = put(&mut state, "Bosk Troll", 0, at(7, Surface));
        let target_id = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
        let strike = |state: &mut GameState| {
            act(state, 0, Action::AttackUnit { attacker_id, target_id });
            unit(state, target_id).damage
        };
        if before { cast_magic(&mut state, "Critical Strike", None, None); }
        archive(&mut state);
        if !before { cast_magic(&mut state, "Critical Strike", None, None); }
        if spent { assert_eq!(strike(&mut state), 6); }
        rewind(&mut state);
        assert_eq!(unit(&state, target_id).damage, 0);
        assert_eq!(strike(&mut state), damage, "cast before the archive {before}, spent {spent}");
    }
}

/// FAQ, Kairos the Archivist: "The test for inclusion in the archive is if the effect is currently applying to a card in the
/// realm. E.g. Whether or not you've discarded a card for Wizard's Den would be included in the archive."
#[test]
fn a_discard_for_wizards_den_is_archived() {
    for discarded in [false, true] {
        let mut state = realm();
        site(&mut state, 7, 1, "Wizard's Den");
        state.players[1].hand = vec![card("Bosk Troll"); 3];
        let [first, second] = [(); 2].map(|()| put(&mut state, "Bosk Troll", 0, at(7, Surface)));
        // A Troll attacks the Den. How many cards does player 1 have after that?
        let attack = |state: &mut GameState, attacker_id| {
            act(state, 0, Action::AttackSite { attacker_id, sq: 7 });
            let discard = Action::discard(0);
            if offers(state, 1).contains(&discard) { act(state, 1, discard); }
            assert!(!state.has_pending_response());
            state.players[1].hand.len()
        };
        if discarded { assert_eq!(attack(&mut state, first), 2); }
        archive(&mut state);
        if discarded {
            // The Den leaves the realm, so it has to remember the discard when it returns.
            cast_magic(&mut state, "Raze", Some(7), Some(first));
            assert!(state.sites[7].unwrap().is_rubble);
        } else {
            assert_eq!(attack(&mut state, second), 2);
        }
        rewind(&mut state);
        assert_eq!(state.sites[7].unwrap().card, card("Wizard's Den"));
        assert_eq!(attack(&mut state, second), if discarded { 2 } else { 1 });
    }
}
