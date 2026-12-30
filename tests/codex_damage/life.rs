//! Codex, Life and Healing. Use ordinary casts to change the ceiling and
//! observe later effects against each player's own maximum.
use super::*;
use sorcery_engine::effects::deal_damage_to_unit_id;

fn table(seat: u8) -> GameState {
    let mut s = realm(seat);
    for sq in 0..20u8 {
        let name = ["Spire", "Valley", "Wasteland", "Pond"][sq as usize % 4];
        s.sites[sq as usize] = Some(Site::played(card(name), seat, sq));
    }
    s.gain_mana(seat, 60);
    s
}

fn play(s: &mut GameState, name: &str, sq: u8) -> u16 {
    let seat = s.active_player;
    s.players[seat as usize].hand.push(card(name));
    act(
        s,
        seat,
        Action::CastMinion {
            hand_idx: 0,
            sq,
            region: Region::Surface,
        },
    );
    s.units.iter().find(|u| u.card == card(name)).unwrap().id
}

fn lower_maximum(s: &mut GameState, cap: i16) {
    let seat = s.active_player;
    let id = s.players[seat as usize].avatar_unit_id;
    deal_damage_to_unit_id(s, id, 20 - cap);
    settle(s);
    play(s, "Hemogoblin", 6);
    assert_eq!(get(s, id).max_life(), cap);
    assert_eq!(s.avatar_of(1 - seat).unwrap().max_life(), 20);
}

fn totals(s: &GameState, p: u8) -> (i16, i16, bool) {
    let avatar = s.avatar_of(p).unwrap();
    (avatar.life, avatar.max_life(), avatar.deaths_door)
}

// Deathwish FAQ, round down every odd maximum, including one. Reaching
// zero this way is not a damage event, but starts Death's Door protection.
#[test]
fn halving_a_changed_maximum_clamps_life_and_can_reach_zero() {
    for seat in [0, 1] {
        for cap in 0..=20 {
            let mut s = table(seat);
            lower_maximum(&mut s, cap);
            cast_unbound(&mut s, "Deathwish");
            let half = cap / 2;
            assert_eq!(totals(&s, seat), (half, half, half == 0), "cap {cap}");
            assert_eq!(totals(&s, 1 - seat), (10, 10, false));
            if half == 0 {
                assert_eq!(s.avatar_of(seat).unwrap().door_turn, s.turn);
            }
        }
    }
}

// Twist of Fate exchanges the two original values, subject to each
// recipient's ceiling, without a life gain at Death's Door.
#[test]
fn life_exchange_cannot_exceed_either_recipients_maximum() {
    for seat in [0, 1] {
        for cap in 0..=20 {
            let mut s = table(seat);
            lower_maximum(&mut s, cap);
            cast_unbound(&mut s, "Twist of Fate");
            assert_eq!(totals(&s, seat), (cap, cap, cap == 0));
            assert_eq!(totals(&s, 1 - seat), (cap, 20, cap == 0));
        }
    }
}

// Mephistopheles FAQ, both current and maximum life survive replacement.
#[test]
fn replacing_the_avatar_retains_the_current_life_ceiling_and_door() {
    for seat in [0, 1] {
        for cap in [0, 1, 9, 20] {
            let mut s = table(seat);
            lower_maximum(&mut s, cap);
            let at = s.avatar_of(seat).unwrap().sq;
            let id = play(&mut s, "Mephistopheles", at);
            assert_eq!(id, s.players[seat as usize].avatar_unit_id);
            assert_eq!(totals(&s, seat), (cap, cap, cap == 0));
            cast_unbound(&mut s, "Divine Healing");
            assert_eq!(totals(&s, seat), (cap, cap, cap == 0));
        }
    }
}

#[test]
fn kairos_returns_cards_without_rewinding_the_players_life_totals() {
    for seat in [0, 1] {
        let mut s = table(seat);
        let kairos = play(&mut s, "Kairos the Archivist", 7);
        lower_maximum(&mut s, 9);
        let avatar = s.players[seat as usize].avatar_unit_id;
        deal_damage_to_unit_id(&mut s, avatar, 2);
        deal_damage_to_unit_id(&mut s, kairos, 3);
        settle(&mut s);
        assert!(s.unit_index(kairos).is_none());
        assert_eq!(totals(&s, seat), (7, 9, false));
        cast_unbound(&mut s, "Divine Healing");
        assert_eq!(totals(&s, seat), (9, 9, false));
    }
}

// Divine Intervention removes the status before setting life to one.
// A maximum of zero still caps the new value, putting the player back
// at the door. A surviving point of life clears the old protection.
#[test]
fn returning_from_deaths_door_observes_the_current_maximum() {
    for seat in [0, 1] {
        for cap in [0, 1, 12] {
            let mut s = table(seat);
            lower_maximum(&mut s, cap);
            let id = s.players[seat as usize].avatar_unit_id;
            deal_damage_to_unit_id(&mut s, id, cap);
            settle(&mut s);
            assert_eq!(totals(&s, seat), (0, cap, true));
            cast_unbound(&mut s, "Divine Intervention");
            assert_eq!(totals(&s, seat), (cap.min(1), cap, cap == 0));
        }
    }
}

// River of Blood FAQ. Each copy halves the remaining amount and rounds
// down. Apply that result before the maximum, ignoring the other seat.
#[test]
fn numeric_healing_stacks_reductions_before_capping_at_a_changed_maximum() {
    for seat in [0, 1] {
        for cap in [2, 7, 13, 20] {
            for rivers in 0..=3u8 {
                let mut s = table(seat);
                lower_maximum(&mut s, cap);
                for sq in 0..rivers {
                    s.sites[sq as usize] = Some(Site::played(card("River of Blood"), 1 - seat, sq));
                }
                let id = s.players[seat as usize].avatar_unit_id;
                deal_damage_to_unit_id(&mut s, id, cap - 1);
                settle(&mut s);
                cast_unbound(&mut s, "Divine Healing");
                assert_eq!(totals(&s, seat), (cap.min(1 + (7 >> rivers)), cap, false));
                assert_eq!(totals(&s, 1 - seat), (20, 20, false));
            }
        }
    }
}
