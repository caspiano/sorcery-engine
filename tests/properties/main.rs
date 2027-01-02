//! Rules that hold for every card in the catalogue.
//!
//! A rule in `rules.rs` is a function of a random game: a crowded board, hands
//! and Avatars from the whole catalogue, and a few random legal actions. To add
//! one, write what must be true and list it here. A failure prints the fewest
//! cards that still break it.
//!
//! `SURVEY=60 cargo test --release --test properties storage -- --nocapture`
//! lists every game it can find in a minute instead of stopping at the first.
mod anchors;
mod interactions;
mod rules;
mod table;

use sorcery_engine::cards::{CardId, CardType, card_by_name};
use sorcery_engine::engine::Picks;
use sorcery_engine::generated_cards::CARD_COUNT;
use table::{Piece, Property, Scenario, Verdict, piece};

/// Run each rule on the full catalogue and on every regression board below.
macro_rules! rules {
    ($($rule:ident,)*) => {
        $(#[test] fn $rule() {
            Property { games: 8_000 }.holds(rules::$rule);
        })*

        const RULES: &[(&str, fn(&Scenario) -> Verdict)] = &[$((stringify!($rule), rules::$rule)),*];
    };
}

rules! {
    somebody_can_always_act,
    settling_a_settled_board_changes_nothing,
    replaying_an_action_gives_the_same_game,
    objects_have_their_own_ids_and_stay_with_their_carrier,
    avatars_never_enter_void_and_void_has_no_site,
    avatars_keep_their_identity_and_immunities,
    avatar_life_stays_within_the_current_maximum,
    basic_actions_respect_control_disability_and_tap_costs,
    disabled_minions_and_avatars_cannot_keep_forbidden_marks,
    submerged_units_stay_on_water_sites,
    offered_actions_can_be_played,
    a_refused_action_changes_nothing,
    storage_order_changes_nothing,
    swapping_the_players_mirrors_the_game,
    a_player_never_has_too_many_choices,
    nothing_is_unfinished_when_the_turn_may_end,
    every_way_of_striking_does_the_same,
    every_way_of_taking_control_does_the_same,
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
        vec![dying(piece("Atlas Wanderers", 0, 12)), piece("The Geistwood", 0, 12)],
        vec![piece("Peace Offering", 1, 7), piece("Atlas Wanderers", 0, 13)],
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
        vec![piece("Bodach Bogeyman", 0, 6), piece("Megamoeba", 0, 7), piece("Pied Piper of Hameln", 1, 12)],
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
        Scenario { active: 1, voids: vec![10], ..Scenario::plain(vec![piece("Mountain Giant", 0, 6), piece("Wuthering Heights", 1, 7)]) },
        holding(&["Rest in Peace"], vec![piece("Hyperparasite", 0, 7), carried(piece("Tide Naiads", 0, 7))]),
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

/// A Genesis that plays a site, whose Genesis summons a minion, whose Genesis asks for something. Random games seldom get
/// that far, so play many short ones on boards where it is likely.
#[test]
fn a_genesis_inside_a_genesis_leaves_nothing_unfinished() {
    let dying = |name, owner| Piece { dying: true, ..piece(name, owner, 11) };
    let boards = [
        (vec!["Landmass", "Boneyard"], vec![dying("Frost Elemental", 0)]),
        (vec!["Landmass", "Boneyard"], vec![dying("Frost Elemental", 0), dying("Frost Elemental", 1)]),
        (vec!["Reed Cord Measurer", "Boneyard", "Spire"], vec![dying("Reed Cord Measurer", 0)]),
        (vec!["Raise Dead", "Imperial Road", "Spire"], vec![dying("Reed Cord Measurer", 0), piece("Boulevard of Bones", 0, 6)]),
    ];
    let mut random = 7u64;
    for (hand, mut pieces) in boards {
        pieces.push(piece("Bosk Troll", 1, 7));
        for _ in 0..1_000 {
            let choices = (0..6).map(|_| {
                random = random.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
                (random >> 40) as u16
            }).collect();
            let hand = hand.iter().map(|name| card_by_name(name).expect(name)).collect();
            let game = Scenario { hands: [hand, vec![]], voids: vec![1, 3], choices, ..Scenario::plain(pieces.clone()) };
            rules::nothing_is_unfinished_when_the_turn_may_end(&game).unwrap_or_else(|error| panic!("{error}\n{}", game.describe()));
        }
    }
}

/// The Geistwood: "Genesis abilities here are also Deathrite abilities." So every Genesis has to finish while its minion dies.
#[test]
fn every_minion_can_die_on_the_geistwood() {
    let minions: Vec<_> = (0..CARD_COUNT as u16).map(CardId).filter(|card| card.def().card_type == CardType::Minion).collect();
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let broken = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| for share in minions.chunks(minions.len().div_ceil(workers)) {
        let broken = &broken;
        scope.spawn(move || for card in share {
            let name = card.def().name;
            let pieces = vec![Piece { dying: true, ..piece(name, 0, 12) }, piece("The Geistwood", 0, 12), piece("Bosk Troll", 1, 12)];
            let game = Scenario { choices: vec![0, 101, 202, 303, 404], ..Scenario::plain(pieces) };
            if let Err(error) = rules::nothing_is_unfinished_when_the_turn_may_end(&game) {
                broken.lock().unwrap().push(format!("{name}: {error}"));
            }
        });
    });
    let broken = broken.into_inner().unwrap();
    assert!(broken.is_empty(), "{broken:#?}");
}

/// He holds the Skull underwater at 17. Then the Rats step there, and the site stops being water.
#[test]
fn what_yog_sothoth_holds_below_a_site_stays_with_him_when_it_dries() {
    let case = Scenario {
        active: 1,
        voids: vec![4, 5, 10, 16, 18],
        hands: [vec![], vec![card_by_name("Bleeding Skull").unwrap()]],
        order: 1_906_849_566_417_247_115,
        choices: vec![53833, 64807],
        ..Scenario::plain(vec![
            Piece { tapped: true, ..piece("Yog-Sothoth", 1, 13) }, piece("Granary Rats", 1, 12), piece("Spear of Destiny", 0, 6),
        ])
    };
    rules::objects_have_their_own_ids_and_stay_with_their_carrier(&case).unwrap();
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

// A lone target big enough to survive the Shade and the knight together.
fn attack_the_slug(case: &Scenario, retaliate: bool) -> (sorcery_engine::state::GameState, u16, u16) {
    use sorcery_engine::{effects::summon_token_at, engine::Action, grid::Region};
    let mut s = case.build();
    let attacker = s.units.iter().find(|u| !u.is_avatar).unwrap().id;
    let target = summon_token_at(&mut s, "Ten-tonne Slug", 1 - case.active, 7, Region::Surface).unwrap();
    let slot = s.unit_index(target).unwrap();
    s.units[slot].power_mod = 3;
    s.units[slot].disabled = !retaliate;
    let slot = s.unit_index(attacker).unwrap();
    s.units[slot].ward = true;
    table::settle(&mut s);
    table::act(&mut s, Action::AttackUnit { attacker_id: attacker, target_id: target }).unwrap();
    let pass = Action::Defend { units: Picks::NONE };
    if table::offers(&s, s.action_player()).contains(&pass) {
        table::act(&mut s, pass).unwrap();
    }
    (s, attacker, target)
}

#[test]
fn only_an_adjacent_agravaine_adds_a_strike_and_only_retaliation_destroys_the_shade() {
    for player in [0, 1] {
        for (sq, damage) in [(8, 7), (13, 4)] {
            let case = Scenario {
                active: player,
                ..Scenario::plain(vec![piece("Phantasmal Shade", player, 7), piece("Sir Agravaine", player, sq)])
            };
            for retaliate in [false, true] {
                let (s, shade, target) = attack_the_slug(&case, retaliate);
                assert_eq!(s.units[s.unit_index(target).unwrap()].damage, damage);
                assert_eq!(s.unit_index(shade).is_none(), retaliate, "Ward prevents damage, not the strike");
                let knight = s.units.iter().find(|u| u.card.def().name == "Sir Agravaine").unwrap();
                assert!(knight.stealth);
            }
            rules::every_way_of_striking_does_the_same(&case).unwrap();
        }
    }
}

#[test]
fn a_sword_splash_that_kills_candlemas_monks_ends_the_turn_and_clears_damage() {
    for player in [0, 1] {
        let case = Scenario {
            active: player,
            ..Scenario::plain(vec![
                piece("Bosk Troll", player, 7),
                Piece { carried: true, ..piece("Flaming Sword", player, 7) },
                piece("Candlemas Monks", 1 - player, 7),
            ])
        };
        let (s, _, target) = attack_the_slug(&case, false);
        assert!(s.units.iter().all(|u| u.card.def().name != "Candlemas Monks"));
        assert_eq!(s.turn, case.build().turn + 1);
        assert_eq!(s.active_player, 1 - player);
        assert_eq!(s.units[s.unit_index(target).unwrap()].damage, 0);
        rules::every_way_of_striking_does_the_same(&case).unwrap();
    }
}

#[test]
fn false_idol_answers_the_tap_of_an_attack_and_not_a_strike() {
    use sorcery_engine::{effects::summon_token_at, engine::{Action, strike_unit}, grid::Region};
    for (player, attacks) in [(0, false), (0, true), (1, false), (1, true)] {
        let case = Scenario {
            active: player,
            ..Scenario::plain(vec![piece("Bosk Troll", player, 7), piece("Bosk Troll", player, 12), piece("False Idol", player, 11)])
        };
        let mut s = case.build();
        let [troll, other] = [7, 12].map(|sq| s.units.iter().find(|u| !u.is_avatar && u.sq == sq).unwrap().id);
        let target = summon_token_at(&mut s, "Ten-tonne Slug", 1 - player, 7, Region::Surface).unwrap();
        let slot = s.unit_index(target).unwrap();
        s.units[slot].disabled = true;
        table::settle(&mut s);
        // False Idol looks for new taps as each action ends.
        let stay = |s: &mut sorcery_engine::state::GameState, unit_id| {
            table::act(s, Action::MoveByPath { unit_id, path: Default::default(), attack: None }).unwrap();
            let decline = Action::ChooseMoveAttack { attacker_id: unit_id, target: None };
            if table::offers(s, s.action_player()).contains(&decline) { table::act(s, decline).unwrap(); }
        };
        let avatar = s.players[usize::from(player)].avatar_unit_id;
        stay(&mut s, avatar);
        let drawn = |s: &sorcery_engine::state::GameState| [0, 1].map(|seat: usize| s.players[seat].hand.len());
        assert_eq!(drawn(&s), [0, 0]);
        if attacks {
            table::act(&mut s, Action::AttackUnit { attacker_id: troll, target_id: target }).unwrap();
            let pass = Action::Defend { units: Picks::NONE };
            if table::offers(&s, s.action_player()).contains(&pass) { table::act(&mut s, pass).unwrap(); }
        } else {
            strike_unit(&mut s, troll, target);
            table::settle(&mut s);
        }
        assert_eq!(s.units[s.unit_index(target).unwrap()].damage, 3, "both ways strike");
        // Another Troll taps, so the Idol looks again whichever way the first one struck.
        stay(&mut s, other);
        let mut expected = [0, 0];
        expected[usize::from(1 - player)] = 1 + usize::from(attacks);
        assert_eq!(drawn(&s), expected);
    }
}

#[test]
fn a_strike_finishes_with_the_same_disabled_bystanders_at_rest() {
    let case = Scenario::plain(vec![piece("Stone-gaze Gorgons", 0, 7), piece("Malakhim", 0, 8)]);
    let (s, _, _) = attack_the_slug(&case, false);
    let angel = s.units.iter().find(|u| u.card.def().name == "Malakhim").unwrap();
    assert!(angel.is_disabled() && !angel.ward);
    rules::every_way_of_striking_does_the_same(&case).unwrap();
}

#[test]
fn a_redirected_strike_settles_gawains_damage_before_returning_to_rest() {
    let case = Scenario::plain(vec![
        piece("Hibernal Legion", 0, 11),
        piece("Hillock Basilisk", 0, 7),
        piece("Entombed", 0, 12),
        Piece { carried: true, ..piece("Sir Gawain", 1, 11) },
    ]);
    rules::every_way_of_striking_does_the_same(&case).unwrap();
}

#[test]
fn a_chimera_can_decline_other_targets_and_deliver_a_single_strike() {
    use sorcery_engine::engine::Action;
    let case = Scenario::plain(vec![
        piece("Karkemish Chimera", 0, 7),
        piece("Vatn Draconis", 1, 7),
    ]);
    let (mut s, attacker_id, target) = attack_the_slug(&case, false);
    table::act(&mut s, Action::ChooseMoveAttack { attacker_id, target: None }).unwrap();
    let pass = Action::Defend { units: Picks::NONE };
    if table::offers(&s, 1).contains(&pass) {
        table::act(&mut s, pass).unwrap();
    }
    assert_eq!(s.units[s.unit_index(target).unwrap()].damage, 6);
    let other = s.units.iter().find(|u| u.card.def().name == "Vatn Draconis").unwrap();
    assert_eq!(other.damage, 0);
    rules::every_way_of_striking_does_the_same(&case).unwrap();
}

#[test]
fn a_strike_uses_the_same_chosen_damage_order_inside_and_outside_combat() {
    use sorcery_engine::engine::Action;
    let mut case = Scenario::plain(vec![
        piece("Bosk Troll", 0, 7),
        piece("Golden Harp", 0, 7),
        piece("Mask of Mayhem", 0, 7),
    ]);
    let (s, _, target) = attack_the_slug(&case, false);
    let offers = table::offers(&s, 0);
    assert_eq!(offers.len(), 2);
    let mut amounts = vec![];
    for (index, action) in offers.into_iter().enumerate() {
        assert!(matches!(action, Action::ChooseDamageModifier { .. }));
        let mut branch = s.clone();
        table::act(&mut branch, action).unwrap();
        amounts.push(branch.units[branch.unit_index(target).unwrap()].damage);
        case.choices = vec![index as u16];
        rules::every_way_of_striking_does_the_same(&case).unwrap();
    }
    amounts.sort_unstable();
    assert_eq!(amounts, [2, 4]);

    // The same two modifiers are ordered afresh for the knight's strike.
    case.pieces.push(piece("Sir Agravaine", 0, 8));
    for first in [0, 1] {
        for second in [0, 1] {
            case.choices = vec![first, second];
            rules::every_way_of_striking_does_the_same(&case).unwrap();
        }
    }
}

#[test]
fn surface_treasures_can_be_picked_up_but_cannot_start_in_transit() {
    use sorcery_engine::engine::Action;
    for treasure in ["Buried Treasure", "Sunken Treasure"] {
        let case = Scenario::plain(vec![
            piece("Bosk Troll", 0, 7),
            Piece { carried: true, ..piece(treasure, 0, 7) },
        ]);
        let mut s = case.build();
        table::settle(&mut s);
        assert_eq!(s.artifacts[0].carried_by, None);
        let pickup = Action::PickUp {
            unit_id: s.units.iter().find(|u| !u.is_avatar).unwrap().id,
            artifact_id: s.artifacts[0].id,
        };
        assert!(table::offers(&s, 0).contains(&pickup));
        table::act(&mut s, pickup).unwrap();
        assert!(s.artifacts.is_empty());
        assert!(s.players[0].cemetery.contains(&card_by_name(treasure).unwrap()));
        rules::every_way_of_striking_does_the_same(&case).unwrap();
    }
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
