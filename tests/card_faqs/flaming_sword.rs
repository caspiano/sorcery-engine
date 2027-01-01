//! Official FAQs for Flaming Sword.
use crate::support::*;

/// A Bosk Troll of player 0 with the Sword, 4 power in all, on square 6. 2 tapped Slugs of player 1 are there too.
fn board() -> (GameState, [u16; 3]) {
    let mut state = realm();
    site(&mut state, 6, 1, "Wasteland");
    let bearer = put(&mut state, "Bosk Troll", 0, at(6, Surface));
    artifact(&mut state, "Flaming Sword", 0, at(6, Surface), Some(bearer));
    let slugs = [0; 2].map(|_| {
        let id = put(&mut state, "Ten-tonne Slug", 1, at(6, Surface));
        let slug = unit_mut(&mut state, id);
        (slug.tapped, slug.disabled, slug.power_mod) = (true, true, 10);
        id
    });
    (state, [bearer, slugs[0], slugs[1]])
}

/// FAQ, Flaming Sword: "If the attack damage was increased or decreased, does the splash damage include the change?"
/// "Yes. For example, Critical Strike will splash double damage."
#[test]
fn the_splash_includes_increases_and_decreases_of_the_strike() {
    for (change, dealt) in [(None, 4), (Some("Critical Strike"), 8), (Some("Golden Harp"), 2)] {
        let (mut state, [bearer, target_id, bystander]) = board();
        match change {
            Some("Golden Harp") => { artifact(&mut state, "Golden Harp", 0, at(7, Surface), None); }
            Some(spell) => cast_magic(&mut state, spell, None, None),
            None => {}
        }
        act(&mut state, 0, Action::AttackUnit { attacker_id: bearer, target_id });
        assert_eq!([target_id, bystander].map(|id| unit(&state, id).damage), [dealt; 2], "{change:?}");
    }
}

/// FAQ, Flaming Sword: "If the struck unit isn't an enemy, is any damage splashed?" "No. If there's no 'struck unit', then
/// it has no location. Also, there are no 'other enemies' when there's no enemy initially."
#[test]
fn nothing_is_splashed_unless_an_enemy_unit_is_struck() {
    // The bearer strikes a site.
    let (mut state, [bearer, slug, other]) = board();
    let life = unit(&state, avatar(&state, 1)).life;
    act(&mut state, 0, Action::AttackSite { attacker_id: bearer, sq: 6 });
    assert_eq!(unit(&state, avatar(&state, 1)).life, life - 4);
    assert_eq!([slug, other].map(|id| unit(&state, id).damage), [0; 2]);

    // Backstab makes the bearer strike a tapped minion, which may be an ally.
    for struck_ally in [true, false] {
        let (mut state, [bearer, slug, other]) = board();
        let ally = put(&mut state, "Ten-tonne Slug", 0, at(6, Surface));
        unit_mut(&mut state, ally).tapped = true;
        let struck = if struck_ally { ally } else { slug };
        cast_magic(&mut state, "Backstab", None, Some(bearer));
        act(&mut state, 0, Action::ChooseUnit { unit_id: struck });
        assert_eq!(unit(&state, struck).damage, 4);
        assert_eq!(unit(&state, other).damage, if struck_ally { 0 } else { 4 }, "ally struck: {struck_ally}");
    }
}
