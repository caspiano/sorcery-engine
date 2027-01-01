//! Rulings that no other test covers. The expected results come from the official Codex, FAQs and card text.
use crate::support::*;
use sorcery_engine::actions::{CastTarget, CostChoice, DisplaceTarget, ResponseTarget, SiteTarget};
use sorcery_engine::grid::CardinalDirection;

fn life(state: &GameState, player: u8) -> i16 {
    unit(state, avatar(state, player)).life
}

fn asked(state: &GameState) -> u8 {
    u8::from(offers(state, 0).is_empty())
}

/// How the board can look after every way to answer what the engine asks.
fn outcomes(state: &GameState, look: &impl Fn(&GameState) -> String, found: &mut Vec<String>) {
    if !state.has_pending_response() {
        let end = look(state);
        if !found.contains(&end) { found.push(end); }
        return;
    }
    let player = asked(state);
    for answer in offers(state, player) {
        let mut next = state.clone();
        act(&mut next, player, answer);
        outcomes(&next, look, found);
    }
}

/// Codex, Moving to a Specific Location Via a Special Ability or Magic: "the controller of the effect must specify a path that is
/// the fewest possible steps to the destination." FAQ, Pathfinder: he can play the site "even if you know you cannot move to it".
#[test]
fn pathfinder_walks_around_a_perilous_bridge_to_the_site_he_played() {
    for (under_him, sides, ends) in [("Valley", &[1, 6][..], 7), ("Perilous Bridge", &[1, 6], 7), ("Perilous Bridge", &[], 2)] {
        let mut state = realm_for("Pathfinder", "Sorcerer");
        void(&mut state, &[1, 3, 6, 7, 8]);
        site(&mut state, 2, 0, under_him);
        for &sq in sides { site(&mut state, sq, 0, "Valley"); }
        state.players[0].atlas.push(card("Valley"));
        act(&mut state, 0, Action::AvatarPlayAtlasSite { sq: 7 });
        assert!(state.sites[7].is_some());
        assert_eq!(unit(&state, avatar(&state, 0)).sq, ends, "from a {under_him} with sites on {sides:?}");
    }
}

/// The same Codex entry: "If there are multiple equally short paths, the controller chooses."
#[test]
fn pathfinder_chooses_between_equally_short_routes() {
    use sorcery_engine::movement::MovePath;
    let mut state = realm_for("Pathfinder", "Sorcerer");
    void(&mut state, &[7]);
    site(&mut state, 2, 0, "Perilous Bridge");
    state.players[0].atlas.push(card("Valley"));
    act(&mut state, 0, Action::AvatarPlayAtlasSite { sq: 7 });
    let me = avatar(&state, 0);
    let routes = [[1, 6, 7], [3, 8, 7]].map(|squares| {
        let path = MovePath::from_steps(&squares.map(|sq| at(sq, Surface))).unwrap();
        Action::MoveByPath { unit_id: me, path, attack: None }
    });
    let offered = offers(&state, 0);
    assert!(offers(&state, 1).is_empty());
    assert_eq!((offered.len(), routes.iter().all(|route| offered.contains(route))), (2, true), "{offered:?}");
    for route in routes {
        let mut state = state.clone();
        act(&mut state, 0, route);
        assert_eq!(unit(&state, me).sq, 7);
        assert!(!state.has_pending_response());
    }
}

/// The same rule, after the new site's own Genesis moved Pathfinder one step further away.
#[test]
fn pathfinder_walks_from_where_undertow_left_him() {
    let mut state = realm_for("Pathfinder", "Sorcerer");
    for sq in [6, 7] { site(&mut state, sq, 0, "Pond"); }
    void(&mut state, &[8]);
    let me = avatar(&state, 0);
    unit_mut(&mut state, me).sq = 7;
    state.players[0].atlas.push(card("Undertow"));
    act(&mut state, 0, Action::AvatarPlayAtlasSite { sq: 8 });
    act(&mut state, 0, Action::ChooseEntity { entity_id: Some(me) });
    act(&mut state, 0, Action::ChooseSquare { sq: Some(6) });
    while state.has_pending_response() {
        let route = offers(&state, 0)[0];
        act(&mut state, 0, route);
    }
    assert_eq!(unit(&state, me).sq, 8);
}

/// Codex, Spell: "Every card in your spellbook is a spell!" FAQ, Magician: "All cards in your spellbook are considered spells while
/// in your spellbook, so you can draw it normally."
#[test]
fn magician_finds_a_site_with_demonic_contract() {
    for (demon, unique) in [("Corruptor Freak", false), ("Asmodeus", true)] {
        let mut state = realm_for("Magician", "Sorcerer");
        put(&mut state, demon, 0, at(7, Surface));
        state.players[0].spellbook = ["Valley", "Roots of Yggdrasil", "Zap!", "Chain Lightning"].into_iter().map(card).collect();
        cast_magic(&mut state, "Demonic Contract", None, None);
        let pay = Action::ChooseCost { choice: CostChoice::PayLife { amount: 4 } };
        if offers(&state, 0).contains(&pay) { act(&mut state, 0, pay); }
        let found = |name| Action::ChooseCard { card: Some(card(name)) };
        let offered = offers(&state, 0);
        for (name, can) in [("Zap!", true), ("Chain Lightning", true), ("Valley", true), ("Roots of Yggdrasil", unique)] {
            assert_eq!(offered.contains(&found(name)), can, "{name} with {demon}");
        }
        act(&mut state, 0, found("Valley"));
        assert!(state.players[0].hand.contains(&card("Valley")));
    }
}

/// The same FAQ. Common Sense: "Search your spellbook for an Ordinary card".
#[test]
fn magician_finds_an_ordinary_site_with_common_sense() {
    let mut state = realm_for("Magician", "Sorcerer");
    state.players[0].spellbook = ["Valley", "Roots of Yggdrasil", "Zap!"].into_iter().map(card).collect();
    cast_magic(&mut state, "Common Sense", None, None);
    let offered = offers(&state, 0);
    for (name, can) in [("Valley", true), ("Zap!", true), ("Roots of Yggdrasil", false)] {
        assert_eq!(offered.contains(&Action::ChooseCard { card: Some(card(name)) }), can, "{name}");
    }
}

/// The Inquisition: "When an opponent can see this card in your hand or spellbook, you may summon it." Swiven Scout: "Enemy Avatars
/// within Swiven Scout's range of motion play with their hands revealed."
#[test]
fn the_inquisition_can_be_summoned_from_a_hand_that_swiven_scout_reveals() {
    for (name, sees) in [("Swiven Scout", true), ("Bosk Troll", false)] {
        let mut state = realm();
        // Two steps from the Avatar on 17.
        put(&mut state, name, 0, at(7, Surface));
        state.players[1].spellbook.push(card("The Inquisition"));
        pass_turn(&mut state);
        assert!(state.players[1].hand.contains(&card("The Inquisition")));
        assert_eq!(offers(&state, 1).iter().any(|action| matches!(action, Action::SummonRevealed { .. })), sees, "{name}");
    }
}

/// The engine asks once each time that the card becomes visible, as it does for other reveals. No official text says this.
#[test]
fn a_declined_inquisition_is_not_offered_again_while_the_scout_still_reveals_it() {
    let mut state = realm();
    let scout = put(&mut state, "Swiven Scout", 0, at(7, Surface));
    hold(&mut state, 1, "The Inquisition");
    // Each move lets the engine look at the board again.
    let look = |state: &mut GameState| {
        let walker = put(state, "Foot Soldier", 0, at(0, Surface));
        act(state, 0, Action::MoveUnit { unit_id: walker, dest: at(1, Surface) });
        offers(state, 1).iter().any(|action| matches!(action, Action::SummonRevealed { .. }))
    };
    assert!(look(&mut state));
    act(&mut state, 1, Action::FinishSelection);
    assert!(!look(&mut state), "still visible");
    // Hide the hand, then reveal it again.
    for (sq, sees) in [(0, false), (7, true)] {
        unit_mut(&mut state, scout).sq = sq;
        assert_eq!(look(&mut state), sees, "Scout on {sq}");
    }
}

/// FAQ, The Rack: "The avatar has to be able to enter the location for the effect to work".
/// FAQ, Sphere of Animosity: "Avatars currently under the Sphere of Animosity can't enter locations not occupied by the
/// Sphere."
#[test]
fn the_rack_cannot_stretch_an_avatar_out_of_the_sphere() {
    for (sphere, reach) in [(false, &[2, 6, 8, 12][..]), (true, &[8, 12])] {
        let mut state = realm();
        let victim = avatar(&state, 1);
        unit_mut(&mut state, victim).sq = 7;
        let troll = put(&mut state, "Bosk Troll", 0, at(7, Surface));
        artifact(&mut state, "The Rack", 0, at(7, Surface), Some(troll));
        // It covers 7, 8, 12 and 13.
        if sphere { cast_aura(&mut state, "Sphere of Animosity", 7); }
        act(&mut state, 0, Action::AttackUnit { attacker_id: troll, target_id: victim });
        let mut offered: Vec<u8> = offers(&state, 0).into_iter().filter_map(|action| match action {
            Action::ChooseEntityAt { entity_id, at } if entity_id == victim => Some(at.sq),
            _ => None,
        }).collect();
        offered.sort();
        assert_eq!(offered, reach, "under the Sphere: {sphere}");
    }
}

/// Codex, Adjacent: "the middle square has 5 adjacent squares - itself and four others." Codex, Range of Motion, example 6,
/// has a card whose Genesis chose the card itself: "it's a Bog, having targeted itself". Cards that leave themselves out say
/// "another" or "other".
#[test]
fn a_genesis_can_target_the_minion_it_belongs_to() {
    // Corruptor makes the Priest an Undead, so it is Evil.
    for name in ["Frost Elemental", "Vile Imp", "Lava Elemental", "Town Priest"] {
        let mut state = realm_for("Corruptor", "Sorcerer");
        put(&mut state, "Vile Imp", 1, at(8, Surface));
        put(&mut state, "Vile Imp", 1, at(6, Surface));
        let id = cast_minion(&mut state, name, at(7, Surface));
        let itself = [Action::ChooseEntity { entity_id: Some(id) }, Action::ChooseGenesisTarget { id: Some(id), at: None }];
        assert!(offers(&state, 0).iter().any(|action| itself.contains(action)), "{name}");
    }
}

/// Gabriel: "Choose another allied minion." Mesmer Demon: "Tap target adjacent enemy minion and make it step closer."
#[test]
fn a_genesis_for_another_or_an_enemy_minion_leaves_its_own_minion_out() {
    for name in ["Archangel Gabriel", "Mesmer Demon"] {
        let mut state = realm();
        // Gabriel needs more Air than these sites give.
        for sq in 8..11 { site(&mut state, sq, 0, "Spire"); }
        let id = cast_minion(&mut state, name, at(7, Surface));
        assert!(!state.has_pending_response(), "{name}");
        assert!(!unit(&state, id).tapped && state.private_spell_at(id, 0, 0).is_none(), "{name}");
    }
}

/// Card text: Town Priest returns an Evil minion to hand, and Town makes it cost nothing there, so Corruptor can cast it
/// again and again.
#[test]
fn town_priest_returns_itself_under_corruptor() {
    let mut state = realm_for("Corruptor", "Sorcerer");
    site(&mut state, 7, 0, "Town");
    let mana = state.available_mana(0);
    for _ in 0..3 {
        // With no other choice, the engine may return it without asking.
        hold(&mut state, 0, "Town Priest");
        act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 7, region: Surface });
        if state.has_pending_response() {
            let priest = named(&state, "Town Priest");
            act(&mut state, 0, Action::ChooseEntity { entity_id: Some(priest) });
        }
        assert_eq!(state.players[0].hand.as_slice(), [card("Town Priest")]);
        assert_eq!(state.available_mana(0), mana);
    }
}

/// FAQ, Pathfinder, on Mirage: its "ability can modify the play restrictions on Pathfinder". Heirloom Lost: "You may play this
/// to replace any player's Elite or Unique site, under their control." Pathfinder still needs an adjacent square.
#[test]
fn pathfinder_plays_heirloom_lost_over_an_adjacent_elite_site() {
    let mut state = realm_for("Pathfinder", "Sorcerer");
    // Of the squares next to Pathfinder on 2, only 7 has an Elite or Unique site.
    for (sq, name, player) in [(3, "Gnome Hollows", 1), (7, "Dread Thicket", 1), (12, "Dread Thicket", 0), (19, "City of Glass", 1)] {
        site(&mut state, sq, player, name);
    }
    state.players[0].atlas.push(card("Heirloom Lost"));
    let squares: Vec<u8> = offers(&state, 0).into_iter().filter_map(|action| match action {
        Action::AvatarPlayAtlasSite { sq } => Some(sq),
        _ => None,
    }).collect();
    assert_eq!(squares, [7]);
    act(&mut state, 0, Action::AvatarPlayAtlasSite { sq: 7 });
    let played = state.sites[7].unwrap();
    assert_eq!((played.card, played.controller), (card("Heirloom Lost"), 1), "under their control");
    assert_eq!(unit(&state, avatar(&state, 0)).sq, 7);
}

/// What can change when player 0 casts `name` and the only ally in reach is on 12. One enemy is there too, and one on the
/// Pond at 13 bears an artifact.
fn changes(name: &str, disabled: bool) -> Vec<String> {
    let mut state = realm();
    let me = avatar(&state, 0);
    unit_mut(&mut state, me).sq = 0;
    let ally = put(&mut state, "Ten-tonne Slug", 0, at(12, Surface));
    let here = put(&mut state, "Bosk Troll", 1, at(12, Surface));
    let beside = put(&mut state, "Bosk Troll", 1, at(13, Surface));
    let sword = artifact(&mut state, "Sword and Shield", 1, at(13, Surface), Some(beside));
    unit_mut(&mut state, ally).disabled = disabled;
    hold(&mut state, 0, name);
    let look = |state: &GameState| {
        let units = [ally, here, beside].map(|id| state.unit_index(id).map(|i| (state.units[i].sq, state.units[i].region, state.units[i].damage)));
        format!("{units:?}, its artifact {}", state.artifacts.iter().any(|item| item.id == sword))
    };
    let before = look(&state);
    let mut found = vec![];
    for cast in offers(&state, 0).into_iter().filter(|action| matches!(action, Action::CastMagic { .. })) {
        let mut after = state.clone();
        act(&mut after, 0, cast);
        outcomes(&after, &look, &mut found);
    }
    found.retain(|end| *end != before);
    found
}

/// Codex, Disabled: "They also cannot take any action granted by another card or effect (e.g. Raze, Trial by Water)". The ally
/// is the one that tempts, or that targets an enemy.
#[test]
fn a_disabled_ally_cannot_act_for_a_spell() {
    for name in ["Lure", "Joust!", "Shatter Strike"] {
        assert!(!changes(name, false).is_empty(), "{name}");
        assert_eq!(changes(name, true), [""; 0], "{name} with a disabled ally");
    }
}

/// The same sentence of the Codex. Here the action is a fight.
#[test]
fn a_disabled_ally_cannot_fight_for_a_spell() {
    for name in ["Duel", "Blaze of Glory"] {
        assert!(!changes(name, false).is_empty(), "{name}");
        assert_eq!(changes(name, true), [""; 0], "{name} with a disabled ally");
    }
}

/// FAQ, Windblast: "artifacts that are carried get pushed as well", and they stay with their bearers "Since all of the movement
/// is simultaneous". Scatter pushes "everything at target location one step, one at a time."
#[test]
fn scatter_pushes_a_carried_artifact_away_from_its_bearer() {
    // Blade of Thorns "can't drop", but a push is not a drop.
    for name in ["Sword and Shield", "Blade of Thorns"] {
        let mut state = realm();
        let bearer = put(&mut state, "Bosk Troll", 1, at(7, Surface));
        let item = artifact(&mut state, name, 1, at(7, Surface), Some(bearer));
        cast_magic(&mut state, "Scatter", Some(7), None);
        act(&mut state, 0, Action::ChooseGenesisTarget { id: Some(item), at: Some(at(8, Surface)) });
        let pushed = state.artifacts.iter().find(|artifact| artifact.id == item).unwrap();
        assert_eq!((pushed.sq, pushed.carried_by), (8, None), "{name}");
        assert_eq!(unit(&state, bearer).sq, 7, "{name}");
    }
}

/// An artifact that its bearer has already taken along still gets its own push.
#[test]
fn scatter_pushes_an_artifact_after_its_bearer() {
    let mut state = realm();
    let bearer = put(&mut state, "Bosk Troll", 1, at(7, Surface));
    let item = artifact(&mut state, "Sword and Shield", 1, at(7, Surface), Some(bearer));
    let push = |id, sq| Action::ChooseGenesisTarget { id: Some(id), at: Some(at(sq, Surface)) };
    cast_magic(&mut state, "Scatter", Some(7), None);
    act(&mut state, 0, push(bearer, 8));
    let place = |state: &GameState| state.artifacts.iter().find(|a| a.id == item).map(|a| (a.sq, a.carried_by)).unwrap();
    assert_eq!(place(&state), (8, Some(bearer)));
    act(&mut state, 0, push(item, 13));
    assert_eq!((place(&state), unit(&state, bearer).sq), ((13, None), 8));
    assert!(!state.has_pending_response());
}

/// Codex, Carrying Artifacts: "If they ever share no locations, the carried artifact is automatically dropped."
#[test]
fn scatter_leaves_an_artifact_with_a_giant_that_still_occupies_its_location() {
    for (to, carried) in [(8, true), (6, false)] {
        let mut state = realm();
        // It covers 7, 8, 12 and 13.
        let giant = put(&mut state, "Mountain Giant", 1, at(7, Surface));
        let item = artifact(&mut state, "Sword and Shield", 1, at(7, Surface), Some(giant));
        cast_magic(&mut state, "Scatter", Some(7), None);
        act(&mut state, 0, Action::ChooseGenesisTarget { id: Some(item), at: Some(at(to, Surface)) });
        let pushed = state.artifacts.iter().find(|a| a.id == item).unwrap();
        assert_eq!((pushed.sq, pushed.carried_by.is_some()), (to, carried));
    }
}

/// The spell was cast at 7, which is not where the Giant is stored. Only what is at 7 itself gets a push.
#[test]
fn scatter_pushes_a_giant_and_its_artifact_once_each() {
    let push = |id, sq| Action::ChooseGenesisTarget { id: Some(id), at: Some(at(sq, Surface)) };
    for (from, ends) in [(7, vec![(3, false), (7, true), (9, false), (13, true)]), (11, vec![])] {
        let mut state = realm();
        // It covers 6, 7, 11 and 12, then 7, 8, 12 and 13.
        let giant = put(&mut state, "Mountain Giant", 1, at(6, Surface));
        let item = artifact(&mut state, "Sword and Shield", 1, at(from, Surface), Some(giant));
        cast_magic(&mut state, "Scatter", Some(7), None);
        act(&mut state, 0, push(giant, 7));
        let place = |state: &GameState| state.artifacts.iter().find(|a| a.id == item).map(|a| (a.sq, a.carried_by)).unwrap();
        assert_eq!((unit(&state, giant).sq, place(&state)), (7, (from + 1, Some(giant))));
        let mut offered = offers(&state, 0);
        offered.sort_by_key(|action| format!("{action:?}"));
        let mut left: Vec<_> = ends.iter().map(|&(sq, _)| push(item, sq)).collect();
        left.sort_by_key(|action| format!("{action:?}"));
        if ends.is_empty() {
            assert!(!state.has_pending_response());
        } else {
            assert_eq!(offered, left);
        }
        for (sq, carried) in ends {
            let mut state = state.clone();
            act(&mut state, 0, push(item, sq));
            assert_eq!((place(&state), unit(&state, giant).sq), ((sq, carried.then_some(giant)), 7));
            assert!(!state.has_pending_response());
        }
    }
}

/// Codex, When Exactly is After: "Stealth will be lost before Deathrites resolve." FAQ, Infiltrate: "Once the infiltrated minion no
/// longer has stealth, you lose control of it."
#[test]
fn an_infiltrated_minions_deathrite_heals_its_owner() {
    let mut state = realm();
    let [pigs, troll] = ["Muddy Pigs", "Bosk Troll"].map(|name| put(&mut state, name, 1, at(7, Surface)));
    for player in [0, 1] {
        let id = avatar(&state, player);
        unit_mut(&mut state, id).life = 15;
    }
    cast_magic(&mut state, "Infiltrate", None, Some(pigs));
    pass_turn(&mut state);
    pass_turn(&mut state);
    act(&mut state, 0, Action::AttackUnit { attacker_id: pigs, target_id: troll });
    assert!(!alive(&state, pigs) && alive(&state, troll));
    assert_eq!([life(&state, 0), life(&state, 1)], [15, 18]);
}

/// Codex, Interact, lists what counts: striking, casting a spell, activating a special ability and dealing damage. An attack that
/// is evaded is none of them.
#[test]
fn an_attacker_keeps_stealth_when_its_target_dodges() {
    for dodges in [true, false] {
        let mut state = realm();
        site(&mut state, 16, 1, "Pond");
        let troll = put(&mut state, "Bosk Troll", 0, at(7, Surface));
        unit_mut(&mut state, troll).stealth = true;
        let soldier = put(&mut state, "Foot Soldier", 1, at(7, Surface));
        hold(&mut state, 1, "Dodge Roll");
        act(&mut state, 0, Action::AttackUnit { attacker_id: troll, target_id: soldier });
        if dodges {
            let caster_id = avatar(&state, 1);
            act(&mut state, 1, Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly });
            act(&mut state, 1, Action::Evade { dest: Some(at(8, Surface)) });
        } else {
            act(&mut state, 1, Action::PassAttackResponses);
        }
        assert_eq!(alive(&state, soldier), dodges);
        assert!(unit(&state, troll).tapped);
        assert_eq!(unit(&state, troll).stealth, dodges);
    }
}

/// Garden of Eden: "Players can't draw more than one spell each turn." Codex, Can vs. Can't: "the "can't" effects always take
/// precedence."
#[test]
fn garden_of_eden_leaves_interrogators_second_strike_nothing_to_draw() {
    for (garden, drawn) in [(true, 1), (false, 2)] {
        let mut state = realm_for("Interrogator", "Sorcerer");
        if garden { site(&mut state, 0, 0, "Garden of Eden"); }
        let soldiers = [0; 2].map(|_| put(&mut state, "Foot Soldier", 0, at(17, Surface)));
        // Start a fresh turn with a site, so that no spell has been drawn yet.
        pass_turn(&mut state);
        act(&mut state, 1, Action::EndTurn);
        act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Atlas });
        state.players[0].hand.clear();
        let enemy = avatar(&state, 1);
        for attacker_id in soldiers {
            act(&mut state, 0, Action::AttackUnit { attacker_id, target_id: enemy });
            // The official text doesn't say whether they are still asked when no draw can follow.
            let refuse = Action::ChoosePayment { pay: false };
            if offers(&state, 1).contains(&refuse) { act(&mut state, 1, refuse); }
        }
        assert_eq!(state.players[0].hand.len(), drawn, "Garden of Eden: {garden}");
        assert_eq!(life(&state, 1), 18, "the strikes alone");
    }
}

/// Codex, Lethal: "Any damage a Lethal unit deals to a minion is enough to kill it." Abyssal Assault: "an allied Monster may deal 1
/// damage", so the Monster deals it, and not the spell.
#[test]
fn each_point_of_a_lethal_monsters_abyssal_assault_kills() {
    for maidens in [false, true] {
        let mut state = realm();
        let hybrids = put(&mut state, "Horrible Hybrids", 0, at(7, Surface));
        artifact(&mut state, "Poisonous Dagger", 0, at(7, Surface), Some(hybrids));
        let slugs = [8, 12].map(|sq| put(&mut state, "Ten-tonne Slug", 1, at(sq, Surface)));
        // They reduce the single point to nothing for both Slugs.
        if maidens { put(&mut state, "Shield Maidens", 1, at(13, Surface)); }
        let enemy = avatar(&state, 1);
        unit_mut(&mut state, enemy).sq = 6;
        cast_magic(&mut state, "Abyssal Assault", None, None);
        act(&mut state, 0, Action::ChooseUnit { unit_id: hybrids });
        for id in [slugs[0], slugs[1], enemy] { act(&mut state, 0, Action::ChooseTarget { target_id: Some(id) }); }
        assert_eq!(slugs.map(|id| alive(&state, id)), [maidens; 2]);
        assert_eq!(life(&state, 1), 19);
    }
}

/// Leave player 0 exactly this much mana.
fn leave_mana(state: &mut GameState, amount: u16) {
    let spare = state.available_mana(0) - amount;
    assert!(state.pay_mana(0, spare.try_into().unwrap()));
}

/// FAQ, Mock Court: "For each ordinary minion that you would summon, you must pay 1 mana at the moment it would be summoned into the
/// realm", and "Any that you cannot pay for are not summoned."
#[test]
fn plague_of_frogs_summons_as_many_as_mock_court_lets_you_pay_for() {
    for (mana, frogs) in [(1, 0), (4, 3), (8, 7)] {
        let mut state = realm();
        site(&mut state, 0, 0, "Mock Court");
        leave_mana(&mut state, mana);
        hold(&mut state, 0, "Plague of Frogs");
        let caster_id = avatar(&state, 0);
        act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
        act(&mut state, 0, Action::ChooseDestination { dest: at(7, Surface) });
        assert_eq!(state.units.iter().filter(|unit| unit.card == card("Frog") && unit.sq == 7).count(), frogs, "{mana} mana");
        assert_eq!(state.available_mana(0), 0);
        assert!(state.players[0].cemetery.contains(&card("Plague of Frogs")));
    }
}

/// Codex, Mana: "You only have mana on your own turn and cannot spend mana on your opponent's turn." So Mock Court's tax can't be
/// paid then, even by a player with mana left over.
#[test]
fn stygian_archers_raise_no_skeleton_on_the_enemys_turn_under_mock_court() {
    for (court, skeletons) in [(true, 0), (false, 1)] {
        let mut state = realm();
        // Out of reach of both Avatars, which could otherwise defend.
        let archers = put(&mut state, "Stygian Archers", 0, at(10, Surface));
        let soldier = put(&mut state, "Foot Soldier", 1, at(10, Surface));
        if court { site(&mut state, 0, 0, "Mock Court"); }
        pass_turn(&mut state);
        act(&mut state, 1, Action::AttackUnit { attacker_id: soldier, target_id: archers });
        assert!(!alive(&state, soldier));
        assert_eq!(state.units.iter().filter(|unit| unit.card == card("Skeleton")).count(), skeletons, "Mock Court: {court}");
    }
}

/// Mix Aer: "bearer's next Air spell requires no threshold and costs ③ less to cast." Codex, Cost: "Cost cannot be negative."
#[test]
fn mix_aer_raises_x_for_arcane_barrage_by_three() {
    let mut state = realm();
    for sq in [3, 7, 11] { site(&mut state, sq, 0, "Valley"); }
    leave_mana(&mut state, 5);
    let caster_id = avatar(&state, 0);
    let mix = artifact(&mut state, "Mix Aer", 0, at(2, Surface), Some(caster_id));
    hold(&mut state, 0, "Arcane Barrage");
    let most = |state: &GameState| offers(state, 0).into_iter().filter_map(|action| match action {
        Action::CastMagicWithX { x, .. } => Some(x),
        _ => None,
    }).max();
    assert_eq!(most(&state), None, "there is no Air here");
    act(&mut state, 0, Action::ActivateAbility {
        source_id: mix, ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None },
    });
    assert_eq!(most(&state), Some(8));
    let mut small = state.clone();
    act(&mut small, 0, Action::CastMagicWithX { hand_idx: 0, caster_id, x: 2 });
    assert_eq!(small.available_mana(0), 5, "two for free");
    // Seven projectiles kill the Slug. The eighth flies on to the Avatar on 17.
    let slug = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
    act(&mut state, 0, Action::CastMagicWithX { hand_idx: 0, caster_id, x: 8 });
    act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::North });
    assert!(state.available_mana(0) == 0 && !alive(&state, slug));
    assert_eq!(life(&state, 1), 19);
}

/// Codex, Silenced: "A silenced card loses its printed abilities and cannot cast spells." FAQ, Toolbox: its bearer needn't be a
/// Spellcaster, but that doesn't undo a silence.
#[test]
fn a_silenced_bearer_cannot_cast_with_toolbox_or_silver_bullet() {
    for (name, spell) in [("Toolbox", "Zap!"), ("Silver Bullet", "Chain Lightning")] {
        for silenced in [false, true] {
            let mut state = realm();
            let troll = put(&mut state, "Bosk Troll", 0, at(7, Surface));
            let item = artifact(&mut state, name, 0, at(7, Surface), Some(troll));
            put(&mut state, "Foot Soldier", 1, at(8, Surface));
            if silenced { put(&mut state, "Sisters of Silence", 1, at(6, Surface)); }
            state.players[0].collection.push(card(spell));
            let mana = state.available_mana(0);
            act(&mut state, 0, Action::ActivateAbility {
                source_id: item, ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None },
            });
            let choose = Action::DrawFromCollection { card: card(spell) };
            if offers(&state, 0).contains(&choose) { act(&mut state, 0, choose); }
            let casts = offers(&state, 0).iter().any(|action| matches!(action, Action::CastSpell { caster_id, .. } if *caster_id == troll));
            assert_eq!(casts, !silenced, "{name}, silenced: {silenced}");
            if offers(&state, 0).contains(&Action::DeclineCollectionCast) { act(&mut state, 0, Action::DeclineCollectionCast); }
            assert!(state.players[0].collection.contains(&card(spell)));
            assert_eq!(state.available_mana(0), mana);
        }
    }
}

/// FAQ, Pith Imp: the spell "goes to a separate zone as if the Pith Imp was carrying the spell; it does not go to your hand." The
/// Inquisition triggers only in "your hand or spellbook". No source names this pair, so this is an inference.
#[test]
fn pith_imp_steals_the_inquisition_before_it_can_be_summoned() {
    let mut state = realm();
    hold(&mut state, 1, "The Inquisition");
    let imp = cast_minion(&mut state, "Pith Imp", at(7, Surface));
    assert!(state.players[1].hand.is_empty() && !state.has_pending_response());
    assert!(!offers(&state, 1).iter().any(|action| matches!(action, Action::SummonRevealed { .. })));
    cast_magic(&mut state, "Zap!", Some(7), Some(imp));
    assert!(!alive(&state, imp));
    assert_eq!(state.players[1].hand.as_slice(), [card("The Inquisition")]);
}

/// Codex, Nearby: "When referring to nearby sites, nearby voids, or nearby squares the effect can cross the boundaries of regions."
/// Codex, Location: a square with a site has "the surface of the site and the subsurface of the site."
#[test]
fn ground_slam_reaches_under_nearby_sites_but_not_into_the_void() {
    let mut state = realm();
    void(&mut state, &[11]);
    let ally = put(&mut state, "Bosk Troll", 0, at(6, Surface));
    let buried = put(&mut state, "Cave Trolls", 1, at(7, Underground));
    let adrift = put(&mut state, "Barging Barghest", 1, at(11, Void));
    cast_magic(&mut state, "Ground Slam", Some(6), Some(ally));
    assert_eq!([ally, buried, adrift].map(|id| unit(&state, id).damage), [0, 2, 0]);
    assert_eq!(unit(&state, buried).region, Underground);
}

/// FAQ, Displace, on teleporting an aura from a site to the void: "Yes! When moving auras, you ignore the regional boundaries between
/// surface and void locations." Salt the Earth: "Conjure Salt the Earth to a single site, destroying it. Sites can't be played here."
#[test]
fn salt_the_earths_ban_moves_with_it_but_it_destroys_only_where_it_is_conjured() {
    let mut state = realm();
    void(&mut state, &[8]);
    cast_aura(&mut state, "Salt the Earth", 12);
    let salt = CastTarget::Displace(DisplaceTarget::Aura(state.auras[0].id));
    let caster_id = avatar(&state, 0);
    for (dest, banned) in [(at(8, Void), 8), (at(6, Surface), 6)] {
        let mut state = state.clone();
        let beneath = state.sites[6];
        hold(&mut state, 0, "Displace");
        act(&mut state, 0, Action::CastSpell { source: CastSource::Hand(0), caster_id, target: salt });
        act(&mut state, 0, Action::ChooseDestination { dest });
        assert_eq!(state.sites[6].map(|site| site.card), beneath.map(|site| site.card));
        hold(&mut state, 0, "Valley");
        let offered = offers(&state, 0);
        for sq in [8, 12] {
            assert_eq!(offered.contains(&Action::AvatarPlaySite { hand_idx: 0, sq }), sq != banned, "{sq} with Salt the Earth on {banned}");
        }
    }
}

/// Codex, Die: no marked card goes to the cemetery "until all Deathrite effects have resolved", so the Order still stops a minion
/// that wasn't cast from hand.
#[test]
fn an_order_dying_in_the_same_fight_still_banishes_the_hybrids() {
    for (enemy, banished) in [("Order of the White Wing", true), ("Bosk Troll", false)] {
        let mut state = realm();
        state.players[0].collection.push(card("Horrible Hybrids"));
        let loner = put(&mut state, "Estranged Loner", 0, at(7, Surface));
        let foe = put(&mut state, enemy, 1, at(7, Surface));
        let target = unit_mut(&mut state, foe);
        (target.ward, target.damage) = (false, 1);
        act(&mut state, 0, Action::AttackUnit { attacker_id: loner, target_id: foe });
        act(&mut state, 0, Action::ChooseEntity { entity_id: Some(loner) });
        assert!(!alive(&state, loner) && !alive(&state, foe));
        assert_eq!(state.players[0].banished.contains(&card("Horrible Hybrids")), banished, "{enemy}");
        assert_eq!(state.units.iter().any(|unit| unit.card == card("Horrible Hybrids")), !banished, "{enemy}");
    }
}

/// Codex, Disabled: a disabled minion "cannot take steps itself". Lure and Call of the Sea both ask for a step.
#[test]
fn a_disabled_minion_does_not_step_for_lure_or_call_of_the_sea() {
    for (name, target_sq) in [("Lure", None), ("Call of the Sea", Some(13))] {
        for disabled in [false, true] {
            let mut state = realm();
            put(&mut state, "Bosk Troll", 0, at(7, Surface));
            let enemy = put(&mut state, "Coral-Reef Kelpie", 1, at(8, Surface));
            unit_mut(&mut state, enemy).disabled = disabled;
            cast_magic(&mut state, name, target_sq, None);
            while state.has_pending_response() {
                let answer = offers(&state, 0)[0];
                act(&mut state, 0, answer);
            }
            assert_eq!(unit(&state, enemy).sq == 8, disabled, "{name}, disabled: {disabled}");
        }
    }
}

/// FAQ, Flaming Sword: the splash is "damage done by the sword artifact", so the Hero's "Lethal to Evil" doesn't apply to it.
#[test]
fn the_heros_lethal_does_not_reach_the_swords_splash() {
    let mut state = realm();
    let hero = put(&mut state, "Intrepid Hero", 0, at(6, Surface));
    artifact(&mut state, "Flaming Sword", 0, at(6, Surface), Some(hero));
    let [struck, other] = [0; 2].map(|_| {
        let id = put(&mut state, "Ten-tonne Slug", 1, at(6, Surface));
        let slug = unit_mut(&mut state, id);
        (slug.tapped, slug.disabled) = (true, true);
        id
    });
    act(&mut state, 0, Action::AttackUnit { attacker_id: hero, target_id: struck });
    assert!(!alive(&state, struck), "a Monster with 7 power, struck for 4");
    assert_eq!(unit(&state, other).damage, 4);
}

/// FAQ, Pathfinder: you can play the site "even if you know you cannot move to it (Sphere of Animosity) or an effect from the
/// played site immediately stops the Pathfinder from being able to move (Quagmire)."
#[test]
fn pathfinder_plays_quagmire_and_stays_where_he_is() {
    for (name, ends) in [("Spire", 3), ("Quagmire", 2)] {
        let mut state = realm_for("Pathfinder", "Sorcerer");
        void(&mut state, &[3]);
        state.players[0].atlas.push(card(name));
        act(&mut state, 0, Action::AvatarPlayAtlasSite { sq: 3 });
        assert_eq!((state.sites[3].unwrap().card, unit(&state, avatar(&state, 0)).sq), (card(name), ends));
    }
}

/// Persecutor: "brand an enemy so your cards treat them as Evil this turn." It stays so after Infiltrate makes it an ally.
#[test]
fn rasputin_banishes_a_branded_minion_taken_with_infiltrate() {
    for branded in [false, true] {
        let mut state = realm_for("Persecutor", "Sorcerer");
        let troll = put(&mut state, "Bosk Troll", 1, at(7, Surface));
        if branded {
            let source_id = avatar(&state, 0);
            act(&mut state, 0, Action::ActivateAbility {
                source_id, ability: Activation::Printed { slot: 0, target_sq: None, target_unit: Some(troll) },
            });
        }
        cast_magic(&mut state, "Infiltrate", None, Some(troll));
        state.players[0].cemetery.push(card("Grigori Rasputin"));
        let cast = offers(&state, 0).into_iter().find(|action| matches!(action, Action::CastByBanishment { ally, .. } if *ally == troll));
        assert_eq!(cast.is_some(), branded);
        if let Some(cast) = cast {
            act(&mut state, 0, cast);
            let rasputin = named(&state, "Grigori Rasputin");
            assert_eq!(state.unit_power(unit(&state, rasputin)), 5, "2 and the Troll's 3");
            assert!(state.players[1].banished.contains(&card("Bosk Troll")));
        }
    }
}

/// Unland Eel "may drag another minion here down with it." It doesn't target, so Stealth doesn't help.
#[test]
fn unland_eel_drags_down_an_enemy_with_stealth() {
    let mut state = realm();
    let eel = put(&mut state, "Unland Eel", 0, at(13, Surface));
    let troll = put(&mut state, "Bosk Troll", 1, at(13, Surface));
    unit_mut(&mut state, troll).stealth = true;
    act(&mut state, 0, Action::MoveUnit { unit_id: eel, dest: at(13, Underwater) });
    act(&mut state, 0, Action::ChooseDrag { source_id: eel, unit_id: Some(troll) });
    assert!(!alive(&state, troll), "it has no Submerge");
}

/// Codex, Ranged: "Strike the hit unit." So Interrogator counts a ranged strike, and not damage from an ability.
#[test]
fn interrogator_counts_a_ranged_strike_but_not_ability_damage() {
    let pays = |state: &GameState| offers(state, 1).contains(&Action::ChoosePayment { pay: true });
    let mut state = realm_for("Interrogator", "Sorcerer");
    let archers = put(&mut state, "Belmotte Longbowmen", 0, at(12, Surface));
    act(&mut state, 0, Action::ShootRanged { unit_id: archers, direction: CardinalDirection::North });
    assert!(life(&state, 1) == 17 && pays(&state));

    let mut state = realm_for("Interrogator", "Sorcerer");
    cast_minion(&mut state, "Vile Imp", at(12, Surface));
    let enemy = avatar(&state, 1);
    act(&mut state, 0, Action::ChooseEntity { entity_id: Some(enemy) });
    assert!(life(&state, 1) == 18 && !pays(&state) && !state.has_pending_response());
}

/// Codex, Interact: "Triggered abilities and passive abilities aren't activated."
#[test]
fn lilith_keeps_stealth_after_her_end_of_turn_ability() {
    let mut state = realm();
    let lilith = put(&mut state, "Lilith", 0, at(7, Surface));
    unit_mut(&mut state, lilith).stealth = true;
    state.players[1].spellbook.push(card("Bosk Troll"));
    act(&mut state, 0, Action::EndTurn);
    let troll = named(&state, "Bosk Troll");
    assert_eq!((unit(&state, troll).sq, unit(&state, troll).controller), (7, 0));
    assert!(unit(&state, lilith).stealth);
}

/// Codex, Protected from X: a site "cannot cause a Protected Avatar to lose or gain life".
#[test]
fn the_bearer_of_the_key_loses_no_life_to_vindictive_nation() {
    for (key, lost) in [(false, 7), (true, 0)] {
        let mut state = realm();
        for (sq, player, name) in [(8, 0, "Sinkhole"), (12, 1, "Vindictive Nation"), (13, 1, "Valley")] {
            site(&mut state, sq, player, name);
        }
        let me = avatar(&state, 0);
        if key { artifact(&mut state, "Key to the City", 0, at(2, Surface), Some(me)); }
        act(&mut state, 0, Action::ActivateSite { sq: 8, target: SiteTarget::Site(13) });
        assert_eq!(life(&state, 0), 20 - lost, "with the Key: {key}");
    }
}

/// FAQ, Darkest Dungeon: "If there is no legal path that will get both of the involved units to the Dungeon", "both units will
/// remain where they are." The Sphere keeps the Avatar in.
#[test]
fn darkest_dungeon_moves_nobody_when_the_sphere_holds_the_avatar() {
    for sphere in [false, true] {
        let mut state = realm();
        void(&mut state, &[1]);
        let victim = avatar(&state, 1);
        unit_mut(&mut state, victim).sq = 7;
        let troll = put(&mut state, "Bosk Troll", 0, at(7, Surface));
        if sphere { cast_aura(&mut state, "Sphere of Animosity", 7); }
        hold(&mut state, 0, "Darkest Dungeon");
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 1 });
        act(&mut state, 0, Action::AttackUnit { attacker_id: troll, target_id: victim });
        while state.has_pending_response() {
            let route = offers(&state, 0)[0];
            act(&mut state, 0, route);
        }
        assert_eq!([troll, victim].map(|id| unit(&state, id).sq), if sphere { [7, 7] } else { [1, 1] });
    }
}

/// FAQ, Sinister Pond: "Start with the cost of the Evil minion in your hand". Hearkening Kraken is in no body of water there, so
/// nothing makes it cheaper.
#[test]
fn hearkening_kraken_is_no_cheaper_through_sinister_pond() {
    let mut state = realm();
    for (sq, name) in [(7, "Sinister Pond"), (6, "Pond"), (8, "Pond")] { site(&mut state, sq, 0, name); }
    let mortal = put(&mut state, "Sawbones", 0, at(7, Surface));
    for sq in [6, 8] { put(&mut state, "Bosk Troll", 1, at(sq, Surface)); }
    hold(&mut state, 0, "Hearkening Kraken");
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::ActivateSite { sq: 7, target: SiteTarget::Transform { unit_id: mortal, hand_idx: 0 } });
    assert_eq!(mana - state.available_mana(0), 5, "6, less the Mortal's 1");
}

/// Codex, Water Site: a site that "stops providing water affinity" "also stops being a water site."
#[test]
fn sinterfee_turns_the_water_over_a_submerged_minion_to_land() {
    for sq in [13, 7] {
        let mut state = realm();
        let kelpie = put(&mut state, "Coral-Reef Kelpie", 1, at(13, Underwater));
        let rats = put(&mut state, "Sewer Rats", 1, at(13, Underwater));
        cast_minion(&mut state, "Sinterfee", at(8, Surface));
        act(&mut state, 0, Action::ChooseSquare { sq: Some(sq) });
        assert_eq!(alive(&state, kelpie), sq != 13, "it has Submerge and no Burrowing");
        assert_eq!(unit(&state, rats).region, if sq == 13 { Underground } else { Underwater }, "they have both");
    }
}

/// Infusion Factory: "Adjacent artifacts are Automatons with 2 power and their own bearer abilities."
#[test]
fn an_animated_blade_of_thorns_has_5_power_and_costs_its_controller_2_life() {
    let mut state = realm();
    site(&mut state, 7, 0, "Infusion Factory");
    let blade = artifact(&mut state, "Blade of Thorns", 0, at(8, Surface), None);
    settle(&mut state);
    assert_eq!(state.unit_power(unit(&state, blade)), 5);
    act(&mut state, 0, Action::EndTurn);
    assert_eq!(life(&state, 0), 18);
}

/// Root Spider disables minions "directly above it", and a disabled minion "cannot strike" (Codex, Disabled).
#[test]
fn sturmgeist_does_not_strike_from_above_a_burrowed_root_spider() {
    for (spider, lost) in [(false, 3), (true, 0)] {
        let mut state = realm();
        let geist = put(&mut state, "Sturmgeist", 1, at(12, Surface));
        let target = put(&mut state, "Bosk Troll", 1, at(0, Surface));
        if spider { put(&mut state, "Root Spider", 0, at(7, Underground)); }
        cast_magic(&mut state, "Zap!", Some(0), Some(target));
        act(&mut state, 1, Action::ChooseStep { dest: Some(at(7, Surface)) });
        assert_eq!((unit(&state, geist).sq, life(&state, 0)), (7, 20 - lost), "over a Root Spider: {spider}");
    }
}

/// Philosopher's Stone: "The first spell of each element cast by the bearer each turn costs ① less." Scatter is the second Air
/// spell here, but the first Water spell.
#[test]
fn philosophers_stone_discounts_a_second_spell_that_adds_an_element() {
    let mut state = realm();
    let me = avatar(&state, 0);
    artifact(&mut state, "Philosopher's Stone", 0, at(2, Surface), Some(me));
    let troll = put(&mut state, "Bosk Troll", 1, at(0, Surface));
    for (name, target_sq, target_unit, paid) in [("Zap!", 0, Some(troll), 0), ("Scatter", 0, None, 2), ("Scatter", 17, None, 3)] {
        let mana = state.available_mana(0);
        cast_magic(&mut state, name, Some(target_sq), target_unit);
        assert_eq!(mana - state.available_mana(0), paid, "{name}");
        while state.has_pending_response() {
            let push = offers(&state, 0)[0];
            act(&mut state, 0, push);
        }
    }
}
