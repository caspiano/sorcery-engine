//! Rules that hold for every card in the catalogue.
//!
//! A rule in `rules.rs` is a function of a random game: a crowded board, hands
//! and Avatars from the whole catalogue, and a few random legal actions. To add
//! one, write what must be true and list it here. A failure prints the fewest
//! cards that still break it.
//!
//! `SURVEY=60 cargo test --release --test properties storage -- --nocapture`
//! lists every game it can find in a minute instead of stopping at the first.
mod rules;
mod table;

use sorcery_engine::cards::card_by_name;
use table::{Piece, Property, Scenario, Verdict, piece};

/// Declares a test for each rule. Games with all the cards in one of its lists are skipped.
macro_rules! rules {
    ($($(#[$note:meta])* $rule:ident, except $except:expr;)*) => {
        $($(#[$note])* #[test] fn $rule() {
            Property { games: 8_000, except: &[$except] }.holds(rules::$rule);
        })*

        const RULES: &[(&str, fn(&Scenario) -> Verdict)] = &[$((stringify!($rule), rules::$rule)),*];
    };
}

rules! {
    somebody_can_always_act, except &[];
    settling_a_settled_board_changes_nothing, except &[];
    replaying_an_action_gives_the_same_game, except &[];
    objects_have_their_own_ids_and_stay_with_their_carrier, except &[];
    avatars_never_enter_void_and_void_has_no_site, except &[];
    avatars_keep_their_identity_and_immunities, except &[];
    avatar_life_stays_within_the_current_maximum, except &[];
    basic_actions_respect_control_disability_and_tap_costs, except &[];
    disabled_minions_and_avatars_cannot_keep_forbidden_marks, except &[];
    submerged_units_stay_on_water_sites, except &[];
    offered_actions_can_be_played, except &[];
    storage_order_changes_nothing, except &[];
    swapping_the_players_mirrors_the_game, except &[];
    a_player_never_has_too_many_choices, except &[];
    /// Correct: another minion joins the attack, being struck back destroys the
    /// striker, or a splash ends the turn.
    every_way_of_striking_does_the_same, except &[&["Sir Agravaine"], &["Phantasmal Shade"], &["Candlemas Monks"]];
    every_way_of_taking_control_does_the_same, except &[];
}

/// Boards that once broke a rule. Every rule is checked on each of them.
#[test]
fn mended_boards_stay_mended() {
    let dying = |piece: Piece| Piece { dying: true, ..piece };
    let carried = |piece: Piece| Piece { carried: true, ..piece };
    let holding = |cards: &[&str], pieces: Vec<Piece>| {
        let hand = cards.iter().map(|name| card_by_name(name).expect(name)).collect();
        Scenario { hands: [hand, vec![]], ..Scenario::plain(pieces) }
    };
    let led_by = |avatar: &str, game: Scenario| Scenario { avatars: [card_by_name(avatar).expect(avatar), game.avatars[1]], ..game };
    let boards = [
        vec![piece("The Round Table", 1, 8), piece("Death Dealer", 0, 12), piece("The Green Knight", 1, 8)],
        vec![piece("Chains of Prometheus", 0, 6), piece("Squirming Mass", 1, 11),
             piece("The White Death", 0, 11), piece("King of the Realm", 0, 13),
             piece("The Inquisition", 0, 6), piece("Heretics of Seth", 0, 8), piece("False Idol", 0, 12)],
        vec![piece("Muddy Pigs", 0, 7), piece("Panpipes of Pnom", 0, 12)],
        vec![piece("Frisky Red Squirrel", 0, 7), piece("Frisky Red Squirrel", 0, 12),
             dying(piece("Sacred Stag", 0, 11)), piece("Merlin's Staff", 0, 6)],
        vec![piece("Sea Raider", 0, 6), piece("Updraft Ridge", 0, 13), carried(piece("East-West Dragon", 0, 11))],
        vec![piece("Army of the Dead", 0, 6), piece("Panpipes of Pnom", 0, 7)],
        vec![piece("Serava Townsfolk", 0, 11), carried(piece("Instigator Imp", 1, 8)),
             piece("Hotwheel", 1, 6), piece("Dust Devil", 0, 12), piece("Frontier Settlers", 0, 12)],
        (0..21).map(|_| piece("Foot Soldier", 0, 6)).collect(),
        vec![dying(piece("Lacuna Entity", 0, 7)), piece("Ultimate Horror", 0, 7), piece("Redbreast Robin", 0, 8)],
        vec![piece("Rimland Nomads", 0, 7), piece("Great Wall", 1, 7)],
        vec![piece("Maze Minotaur", 1, 11), piece("Cloud Spirit", 0, 13)],
        vec![piece("Azuridge Caravan", 0, 13), carried(piece("Cold Iron Rod", 1, 8))],
        vec![piece("Sister Stefánia", 0, 12), piece("Sister Stefánia", 1, 6)],
        vec![dying(piece("Sir Lamorak", 1, 8)), piece("Flagellant", 0, 7)],
        vec![piece("Lady Iseult", 0, 7), dying(piece("Wicked Witch", 0, 8)), dying(piece("Vile Imp", 0, 8))],
        vec![dying(piece("Lady Iseult", 0, 6)), dying(piece("Lady Iseult", 0, 7))],
        vec![piece("Far East Assassin", 1, 13), dying(piece("King of the Realm", 1, 12)), dying(piece("Sir Bors the Younger", 0, 11))],
        vec![dying(piece("Midnight Rogue", 0, 13)), piece("Kor Crematory", 1, 7), dying(piece("Granary Rats", 0, 11))],
        vec![piece("Hillock Basilisk", 0, 6), piece("Hounds of Ondaros", 0, 6), piece("The Void", 0, 6)],
        vec![piece("Bodach Bogeyman", 0, 7), carried(piece("Sir Balin", 1, 7)), piece("King of the Realm", 0, 12)],
        vec![piece("Saracen Raiders", 0, 7), carried(piece("Flaming Sword", 0, 7)), piece("Bosk Troll", 1, 7)],
        vec![piece("Giant Killer", 0, 12), carried(piece("Holy Water", 0, 13)), piece("Holy Warrior", 1, 11), piece("Kettletop Leprechaun", 1, 11)],
        vec![piece("Aethermoeba", 0, 6), carried(piece("War Horse", 0, 7))],
        vec![piece("Megamoeba", 0, 8), carried(piece("Onyx Core", 0, 11)), piece("Kingdom of Agartha", 0, 11)],
        vec![piece("Vatn Draconis", 1, 12), carried(piece("Tide Naiads", 0, 8))],
        vec![piece("Bull Demons of Adum", 0, 11), piece("Common Cottagers", 0, 12), piece("Makeshift Barricade", 0, 12), piece("Keening Banshee", 0, 12)],
        vec![piece("Goat for Azazel", 0, 8), piece("Sindbad", 1, 12)],
        vec![piece("Sir Gawain", 0, 8), piece("Sindbad", 1, 12)],
        vec![piece("Deep Sea", 0, 7), piece("Foot Soldier 2", 0, 7), carried(piece("Giant Shark", 0, 11))],
        vec![piece("Red Rock of Ravannis", 0, 6), piece("Goswhit Helmet", 0, 12), piece("Amethyst Core", 0, 12)],
        vec![piece("Stitched Abomination", 0, 12), piece("Clamor of Harpies", 0, 7), dying(piece("Search Party", 0, 12))],
    ];
    let hands = [
        holding(&["Jormungand"], vec![piece("Sinister Pond", 0, 8), piece("Horrible Hybrids", 0, 8), carried(piece("Sir Balin", 0, 8))]),
        holding(&["Cage of Sidrak"], vec![piece("Infusion Factory", 0, 13), piece("Lady Iseult", 1, 11)]),
        holding(&["Earthquake"], vec![piece("Edge of the World", 0, 6), piece("Order of the Sacred Oak", 0, 7)]),
        holding(&["Bodach Bogeyman"], vec![piece("Hillock Basilisk", 1, 11)]),
        Scenario { hands: [vec![], vec![card_by_name("Silver Bullet").unwrap()]],
            ..Scenario::plain(vec![piece("The Round Table", 0, 7), dying(piece("Ultimate Horror", 0, 7)),
                                  carried(piece("White Knight", 0, 13)), piece("The Inquisition", 0, 7)]) },
        holding(&["Ultimate Horror"], vec![piece("Barrow Wight", 0, 11), dying(piece("Lacuna Entity", 0, 13))]),
        holding(&["The Lady of the Lake"], vec![dying(piece("Virgin in Prayer", 0, 12)), piece("Avalon", 0, 8)]),
        holding(&["Divine Intervention", "Demonic Contract"], vec![piece("Fenvale Muse", 0, 8)]),
        holding(&["Courtesan Thaïs", "Chain Lightning"], vec![piece("Bosk Troll", 1, 7)]),
        holding(&["Selfsame Simulacrum"], vec![piece("Infusion Factory", 0, 7), piece("Gilded Aegis", 0, 8)]),
        holding(&["Evil Twin"], vec![piece("Infusion Factory", 0, 7), piece("Rolling Boulder", 1, 8)]),
        led_by("Frost Mage", holding(&[], vec![piece("Vivien the Enchantress", 0, 12), piece("Blasted Oak", 0, 13), piece("Squeakers", 0, 13)])),
    ];
    let games: Vec<_> = boards.into_iter().map(Scenario::plain).chain(hands).collect();
    std::thread::scope(|scope| for board in &games {
        scope.spawn(move || for (name, rule) in RULES {
            for order in 0..24u64 {
                let choices = (0..5).map(|step| (order * 37 + step * 101) as u16).collect();
                let game = Scenario { choices, order, ..board.clone() };
                rule(&game).unwrap_or_else(|error| panic!("{name}: {error}\n{}", game.describe()));
            }
        });
    });
}

// Preserve the actual reduced prefixes. Reordering choices in the action list
// can otherwise leave the same generated board without the triggering action.
// Seed 20261237. The pushed unit's walk and the remaining entry batch
// both have to resume after the Bridge in a pending settlement.
#[test]
fn a_screamer_step_during_settlement_keeps_the_walk_and_the_entry_batch() {
    let case = Scenario {
        order: 5_153_644_722_773_979_277,
        choices: vec![0],
        ..Scenario::plain(vec![
            piece("Screamer", 0, 13),
            Piece { dying: true, ..piece("Sacred Stag", 0, 11) },
            piece("Lord of Destruction", 1, 12),
            piece("Troll Bridge", 0, 11),
        ])
    };
    rules::offered_actions_can_be_played(&case).unwrap();
    rules::replaying_an_action_gives_the_same_game(&case).unwrap();
}

#[test]
fn a_teleport_cannot_offer_an_avatar_a_subsurface_location() {
    let case = Scenario {
        hands: [vec![card_by_name("Flanking Maneuver").unwrap()], vec![]],
        order: 16_303_408_036_410_458_278,
        choices: vec![57891, 29171, 55546],
        ..Scenario::plain(vec![])
    };
    rules::avatars_keep_their_identity_and_immunities(&case).unwrap();
}

#[test]
fn carrying_is_checked_at_the_attachment_point_of_a_growing_minion() {
    let case = Scenario {
        active: 1,
        order: 12_092_432_128_161_006_691,
        choices: vec![59920, 54805, 15839, 46144],
        ..Scenario::plain(vec![
            piece("Hellmouth", 0, 13),
            Piece { dying: true, ..piece("Flayer", 0, 7) },
            Piece { carried: true, ..piece("Payload Trebuchet", 0, 6) },
            Piece { carried: true, ..piece("Megamoeba", 1, 12) },
        ])
    };
    rules::objects_have_their_own_ids_and_stay_with_their_carrier(&case).unwrap();
}

#[test]
fn control_effects_with_different_durations_agree_while_active() {
    let case = Scenario::plain(vec![
        piece("Remote Desert", 0, 11),
        piece("Wraetannis Titan", 1, 13),
        Piece { carried: true, ..piece("Candlemas Monks", 0, 12) },
    ]);
    rules::every_way_of_taking_control_does_the_same(&case).unwrap();

    use sorcery_engine::{effects::summon_token_at, engine::Action, grid::Region};
    for (spell, expected) in [("Betrayal", 1), ("Infiltrate", 0)] {
        let mut state = case.build();
        let id = summon_token_at(&mut state, "Bosk Troll", 1, 1, Region::Surface).unwrap();
        table::settle(&mut state);
        let turn = state.turn;
        state.players[0].hand = vec![card_by_name(spell).unwrap()];
        let cast = table::offers(&state, 0).into_iter().find(|a| {
            matches!(a, Action::CastMagic { target_unit: Some(target), .. } if *target == id)
        }).expect(spell);
        table::act(&mut state, cast).unwrap();
        assert!(state.turn > turn, "the Monks ended the turn during {spell}");
        assert_eq!(state.units[state.unit_index(id).unwrap()].controller, expected);
    }
}

#[test]
fn a_genesis_granted_by_saintweald_is_independent_of_the_next_strike() {
    let case = Scenario::plain(vec![
        piece("Sir Galahad", 0, 13),
        piece("Saintweald", 0, 11),
        piece("Crown Prince", 0, 11),
    ]);
    rules::every_way_of_striking_does_the_same(&case).unwrap();
}

// Codex, Oversized Units. The anchor is an implementation detail. Both
// players see the same four squares, including the item carried on one.
#[test]
fn reversing_the_realm_turns_the_whole_footprint_and_its_cargo() {
    use sorcery_engine::ecs::geometry::occupied_squares;
    use table::{same, seen_by};
    for sq in [0, 3, 6, 7, 11, 13] {
        let giant = piece("Mountain Giant", 0, sq);
        let item = Piece {
            carried: true,
            ..piece("Bull Whip", 0, 1)
        };
        let s = Scenario::plain(vec![giant, item]);
        let mine = s.build();
        let theirs = s.mirrored(&mine);
        let squares = |state: &sorcery_engine::state::GameState| {
            occupied_squares(state.units.iter().find(|u| !u.is_avatar).unwrap())
        };
        assert_eq!(squares(&mine), 0b11_00011 << sq);
        assert_eq!(squares(&theirs), squares(&mine).reverse_bits() >> 12);
        assert_eq!(theirs.artifacts[0].sq, 19 - sq);
        same(
            "reversed footprint",
            &seen_by(&mine, 0),
            &seen_by(&theirs, 1),
        )
        .unwrap();
    }
}

#[test]
fn reversing_the_realm_uses_the_original_harbinger_marks() {
    let mut s = Scenario::plain(vec![]);
    for seats in [[0, 1], [1, 0], [1, 1]] {
        s.avatars = seats.map(|index| card_by_name(["Sorcerer", "Harbinger"][index]).unwrap());
        let mine = s.build();
        let theirs = s.mirrored(&mine);
        for seat in 0..2 {
            assert_eq!(
                theirs.harbinger_squares[1 - seat],
                mine.harbinger_squares[seat].reverse_bits() >> 12
            );
        }
    }
}

// The outer ring never occupies an interior square, even if the generator
// asks for a ride. A disjoint rider would invalidate all subsequent spawns.
#[test]
fn generated_passengers_must_actually_meet_their_carrier() {
    use sorcery_engine::ecs::query::{validate_world, View};
    for sq in 0..20 {
        let s = Scenario::plain(vec![
            piece("Bosk Troll", 0, sq),
            Piece { carried: true, ..piece("Jormungand", 0, 0) },
        ]);
        let mine = s.build();
        for board in [&mine, &s.mirrored(&mine)] {
            assert_eq!(validate_world(View::new(board)), Ok(()));
            let rider = board.units.iter().find(|u| u.card == card_by_name("Jormungand").unwrap()).unwrap();
            let on_edge = !(5..15).contains(&sq) || [0, 4].contains(&(sq % 5));
            assert_eq!(rider.carried_by.is_some(), on_edge);
        }
    }
}
