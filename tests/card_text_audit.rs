//! Cards whose handlers once departed from their printed text. Each case plays
//! the card where the departure showed.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, Activation, DeckChoice, DeckSpec, WardBearer, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card: {name}"))
}

/// Player 0 has a Valley on squares 0 to 2, 5 to 8 and 11 to 13, and sites of the
/// other elements on the rest. The Avatars stand on squares 0 and 19 of the 5 by 4 realm.
fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 30],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for sq in 0..20 {
        site(&mut state, sq, "Valley");
    }
    for (index, sq) in [3, 4, 9, 10, 14, 15, 16, 17, 18].into_iter().enumerate() {
        site(&mut state, sq, ["Spire", "Arid Desert", "Stream"][index % 3]);
    }
    state.sites[19].as_mut().unwrap().controller = 1;
    for (player, sq) in [(0, 0), (1, 19)] {
        let id = avatar(&state, player);
        unit_mut(&mut state, id).sq = sq;
        state.players[usize::from(player)].hand.clear();
        state.gain_mana(player, 30);
    }
    state
}

fn site(state: &mut GameState, sq: u8, name: &str) {
    state.sites[usize::from(sq)] = Some(Site::played(card(name), 0, sq));
}

fn avatar(state: &GameState, player: u8) -> u16 {
    state.players[usize::from(player)].avatar_unit_id
}

fn unit(state: &GameState, id: u16) -> Unit {
    state.units[state.unit_index(id).unwrap()]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).unwrap();
    &mut state.units[index]
}

fn alive(state: &GameState, id: u16) -> bool {
    sorcery_engine::effects::unit_is_alive(state, id)
}

fn put(state: &mut GameState, name: &str, player: u8, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, player, sq, region).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

fn artifact(state: &mut GameState, name: &str, sq: u8, region: Region, bearer: Option<u16>) -> u16 {
    let id = state.next_id;
    state.next_id += 1;
    let controller = bearer.map_or(0, |id| unit(state, id).controller);
    state.artifacts.push(Artifact {
        id, card: card(name), owner: controller, controller, sq, region,
        carried_by: bearer, tapped: false, facing: 0,
    });
    id
}

fn aura(state: &mut GameState, name: &str, sq_mask: u32) -> u16 {
    let id = state.next_id;
    state.next_id += 1;
    let entered_turn = state.turn;
    state.auras.push(Aura {
        animation: None, copied_from: None, mesmerism: None, owner: 0, id, card: card(name),
        controller: 0, sq_mask, entered_turn, entered_at: u32::from(id), border: None,
    });
    id
}

fn actions(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, state.action_player(), &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, action: Action) {
    let player = state.action_player();
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut Vec::new())
        .unwrap_or_else(|e| panic!("{action:?}: {e}"));
}

/// Plays the first offered action that `wanted` accepts.
fn choose(state: &mut GameState, wanted: impl Fn(&Action) -> bool) {
    let offered = actions(state);
    let action = *offered.iter().find(|a| wanted(a)).unwrap_or_else(|| panic!("not among {offered:?}"));
    act(state, action);
}

/// The casts offered for a Magic in player 0's hand, as (square, unit) targets.
fn targets(state: &mut GameState, name: &str) -> Vec<(Option<u8>, Option<u16>)> {
    state.players[0].hand = vec![card(name)];
    actions(state).into_iter().filter_map(|action| match action {
        Action::CastMagic { target_sq, target_unit, .. } => Some((target_sq, target_unit)),
        _ => None,
    }).collect()
}

fn cast(state: &mut GameState, name: &str, sq: Option<u8>, id: Option<u16>) {
    let offered = targets(state, name);
    let &(target_sq, target_unit) = offered.iter()
        .find(|(at, on)| (sq.is_none() || *at == sq) && (id.is_none() || *on == id))
        .unwrap_or_else(|| panic!("{name} at {sq:?} on {id:?} is not among {offered:?}"));
    let caster_id = avatar(state, 0);
    act(state, Action::CastMagic { hand_idx: 0, caster_id, target_sq, target_unit });
}

fn summon(state: &mut GameState, name: &str, sq: u8, region: Region) -> u16 {
    state.players[0].hand = vec![card(name)];
    act(state, Action::CastMinion { hand_idx: 0, sq, region });
    state.units.iter().rev().find(|unit| unit.card == card(name)).unwrap().id
}

fn summon_squares(state: &mut GameState, name: &str) -> Vec<u8> {
    state.players[0].hand = vec![card(name)];
    actions(state).into_iter().filter_map(|action| match action {
        Action::CastMinion { sq, region: Region::Surface, .. } => Some(sq),
        _ => None,
    }).collect()
}

fn abilities(state: &GameState, id: u16) -> Vec<Activation> {
    actions(state).into_iter().filter_map(|action| match action {
        Action::ActivateAbility { source_id, ability } if source_id == id => Some(ability),
        _ => None,
    }).collect()
}

const SURFACE: Region = Region::Surface;
const BELOW: Region = Region::Underground;

// --- "Nearby" and "adjacent" stay in one region, except for sites, voids and squares ---

#[test]
fn lone_wolf_ignores_allies_in_another_region() {
    let mut state = realm();
    let ally = put(&mut state, "Barrow Wight", 0, 13, BELOW);
    assert!(summon_squares(&mut state, "Lone Wolf").contains(&13));
    unit_mut(&mut state, ally).region = SURFACE;
    assert!(!summon_squares(&mut state, "Lone Wolf").contains(&13));
}

#[test]
fn queen_guinevere_targets_only_within_her_region() {
    let mut state = realm();
    let queen = put(&mut state, "Queen Guinevere", 0, 7, SURFACE);
    let ally = put(&mut state, "Barrow Wight", 0, 13, BELOW);
    unit_mut(&mut state, ally).tapped = true;
    assert!(abilities(&state, queen).is_empty());
    unit_mut(&mut state, ally).region = SURFACE;
    assert_eq!(abilities(&state, queen).len(), 1);
}

#[test]
fn bonfire_and_holy_ground_reach_only_their_own_regions() {
    let mut state = realm();
    state.sites[6] = None;
    state.sites[12] = None;
    let near = artifact(&mut state, "Flaming Sword", 1, SURFACE, None);
    let lost = artifact(&mut state, "Flaming Sword", 12, Region::Void, None);
    state.players[0].hand = vec![card("Bonfire")];
    act(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
    choose(&mut state, |a| *a == Action::ChoosePayment { pay: true });
    let left: Vec<u16> = state.artifacts.iter().map(|a| a.id).collect();
    assert!(!left.contains(&near) && left.contains(&lost));

    let mut state = realm();
    state.sites[6] = None;
    state.sites[12] = None;
    let enemy = avatar(&state, 1);
    unit_mut(&mut state, enemy).sq = 12;
    unit_mut(&mut state, enemy).region = Region::Void;
    for player in [0, 1] {
        let id = avatar(&state, player);
        unit_mut(&mut state, id).life = 10;
    }
    state.players[0].hand = vec![card("Holy Ground")];
    act(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
    assert_eq!([0, 1].map(|player| unit(&state, avatar(&state, player)).life), [13, 10]);
}

#[test]
fn a_spell_that_names_an_ally_without_targeting_reaches_every_region() {
    let mut state = realm();
    let ally = put(&mut state, "Barrow Wight", 0, 13, BELOW);
    for name in ["Blaze", "Charge", "Gigantism", "Ground Slam", "Invigorate", "Raze", "Spin Attack"] {
        assert!(targets(&mut state, name).iter().any(|&(_, id)| id == Some(ally)), "{name}");
    }
    let power = state.unit_power(&unit(&state, ally));
    cast(&mut state, "Gigantism", None, Some(ally));
    assert_eq!(state.unit_power(&unit(&state, ally)), power + 6);
}

#[test]
fn bless_and_four_fat_frogs_choose_sites_in_another_region() {
    let mut state = realm();
    let caster = avatar(&state, 0);
    unit_mut(&mut state, caster).region = Region::Void;
    state.sites[0] = None;
    cast(&mut state, "Bless", Some(1), None);
    assert!(state.sites[1].unwrap().ward);
    cast(&mut state, "Four Fat Frogs", Some(13), None);
    let frogs = state.units.iter().filter(|u| u.sq == 13 && u.region == SURFACE).count();
    assert_eq!(frogs, 4);
}

#[test]
fn sjaelstrom_leaves_auras_in_another_region() {
    for (region, left) in [(SURFACE, 0), (BELOW, 1)] {
        let mut state = realm();
        let caster = avatar(&state, 0);
        unit_mut(&mut state, caster).region = region;
        aura(&mut state, "Abundance", 0b110_0011);
        cast(&mut state, "Sjaelström", None, None);
        assert_eq!(state.auras.len(), left, "{region:?}");
    }
}

// --- "Automatons are artifacts that are minions" ---

#[test]
fn effects_that_destroy_artifacts_destroy_automatons() {
    for (name, sq) in [("Raze", None), ("Disenchant", Some(1)), ("Unravel", Some(1)), ("Blasphemy", None)] {
        let mut state = realm();
        let at = sq.unwrap_or(0);
        let golem = put(&mut state, "Clay Golem", 1, at, SURFACE);
        let troll = put(&mut state, "Cave Trolls", 1, at, SURFACE);
        cast(&mut state, name, sq, None);
        assert_eq!((alive(&state, golem), alive(&state, troll)), (false, true), "{name}");
    }
    let mut state = realm();
    let golem = put(&mut state, "Clay Golem", 1, 1, SURFACE);
    let troll = put(&mut state, "Cave Trolls", 1, 1, SURFACE);
    assert!(!targets(&mut state, "Shatter").contains(&(None, Some(troll))));
    cast(&mut state, "Shatter", None, Some(golem));
    assert!(!alive(&state, golem), "Shatter");
    let golem = put(&mut state, "Clay Golem", 1, 13, SURFACE);
    summon(&mut state, "Vandal Imp", 6, SURFACE);
    assert!(!alive(&state, golem), "Vandal Imp");
    let golem = put(&mut state, "Clay Golem", 1, 13, SURFACE);
    let wraith = put(&mut state, "Aria Wraith", 0, 8, SURFACE);
    unit_mut(&mut state, wraith).stealth = true;
    let ability = abilities(&state, wraith)[0];
    act(&mut state, Action::ActivateAbility { source_id: wraith, ability });
    assert!(!alive(&state, golem) && alive(&state, wraith), "Aria Wraith");
}

// --- Wards ---

#[test]
fn a_ward_on_the_site_stops_an_ability_that_targets_a_location_there() {
    let mut state = realm();
    let troll = put(&mut state, "Cave Trolls", 1, 7, SURFACE);
    let mut warded = Site::played(card("Valley"), 1, 7);
    warded.ward = true;
    state.sites[7] = Some(warded);
    summon(&mut state, "Hailstriker", 6, SURFACE);
    choose(&mut state, |a| matches!(a, Action::ChooseGenesisTarget { at: Some(at), .. } if at.sq == 7));
    assert_eq!((unit(&state, troll).damage, unit(&state, troll).is_disabled()), (0, false));
    assert!(!state.sites[7].unwrap().ward);

    state.sites[7].as_mut().unwrap().ward = true;
    let other = put(&mut state, "Cave Trolls", 1, 7, SURFACE);
    summon(&mut state, "Instigator Imp", 6, SURFACE);
    assert_eq!((unit(&state, troll).damage, unit(&state, other).damage), (0, 0));
    assert!(!state.sites[7].unwrap().ward);
}

#[test]
fn a_ward_takes_the_damage_of_the_spell_that_then_disables_its_minion() {
    let mut state = realm();
    let troll = put(&mut state, "Cave Trolls", 1, 0, SURFACE);
    unit_mut(&mut state, troll).ward = true;
    cast(&mut state, "Psionic Blast", None, None);
    let hit = unit(&state, troll);
    assert_eq!((hit.damage, hit.ward, hit.is_disabled()), (0, false, true), "Psionic Blast");

    let mut state = realm();
    let troll = put(&mut state, "Cave Trolls", 1, 2, SURFACE);
    unit_mut(&mut state, troll).ward = true;
    state.players[0].hand = vec![card("Frostbolt")];
    choose(&mut state, |a| matches!(a, Action::CastMagic { .. }));
    while state.has_pending_response() {
        choose(&mut state, |a| matches!(a, Action::ChooseDirection { direction } if *direction == sorcery_engine::engine::CardinalDirection::East)
            || matches!(a, Action::ChooseProjectileHit { .. }));
    }
    let hit = unit(&state, troll);
    assert_eq!((hit.damage, hit.ward, hit.is_disabled()), (0, false, true), "Frostbolt");
}

#[test]
fn seraphim_can_give_away_its_own_ward_and_an_avatars() {
    let mut state = realm();
    let seraphim = put(&mut state, "Seraphim", 0, 1, SURFACE);
    let demon = put(&mut state, "Vile Imp", 0, 1, SURFACE);
    unit_mut(&mut state, seraphim).ward = true;
    let own = avatar(&state, 0);
    unit_mut(&mut state, own).ward = true;
    act(&mut state, Action::EndTurn);
    let from = |id| Action::ChooseWard { bearer: Some(WardBearer::Unit(id)) };
    assert!(actions(&state).contains(&from(seraphim)) && actions(&state).contains(&from(own)));
    act(&mut state, from(own));
    assert!(!actions(&state).contains(&from(demon)), "Evil minions can't be Warded");
    act(&mut state, Action::ChooseWard { bearer: Some(WardBearer::Site(6)) });
    assert!(state.sites[6].unwrap().ward && !unit(&state, own).ward && unit(&state, seraphim).ward);
}

// --- A site's "here" and "there" cover its surface and its subsurface ---

#[test]
fn bottomless_pit_kills_a_minion_that_burrows_in() {
    let mut state = realm();
    site(&mut state, 7, "Bottomless Pit");
    let wight = put(&mut state, "Barrow Wight", 0, 6, BELOW);
    act(&mut state, Action::MoveUnit { unit_id: wight, dest: Loc { sq: 7, region: BELOW } });
    assert!(!alive(&state, wight));
}

#[test]
fn lord_of_destruction_reaches_below_the_site() {
    let mut state = realm();
    state.sites[8] = Some(Site::played(card("Valley"), 1, 8));
    let lord = put(&mut state, "Lord of Destruction", 0, 8, SURFACE);
    let wight = put(&mut state, "Barrow Wight", 0, 8, BELOW);
    act(&mut state, Action::AttackSite { attacker_id: lord, sq: 8 });
    if state.action_player() == 1 {
        choose(&mut state, |a| *a == Action::Defend { units: 0 });
    }
    assert!(state.sites[8].unwrap().is_rubble && !alive(&state, wight));
}

#[test]
fn asmodeus_destroys_the_auras_at_his_location() {
    let mut state = realm();
    let asmodeus = put(&mut state, "Asmodeus", 0, 6, SURFACE);
    unit_mut(&mut state, asmodeus).stealth = true;
    aura(&mut state, "Abundance", 0b110_0011);
    let away = aura(&mut state, "Abundance", 0b110_0011 << 2);
    let ability = abilities(&state, asmodeus)[0];
    act(&mut state, Action::ActivateAbility { source_id: asmodeus, ability });
    assert_eq!(state.auras.iter().map(|aura| aura.id).collect::<Vec<_>>(), [away]);
}

#[test]
fn accursed_tower_breaks_wards_below_it() {
    let mut state = realm();
    state.sites[6] = None;
    let trolls = put(&mut state, "Cave Trolls", 1, 7, BELOW);
    unit_mut(&mut state, trolls).ward = true;
    state.players[0].hand = vec![card("Accursed Tower")];
    act(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
    assert!(!unit(&state, trolls).ward);
}

// --- Oversized units occupy every one of their squares ---

/// A Mountain Giant over squares 7, 8, 12 and 13.
fn giant(state: &mut GameState, player: u8) -> u16 {
    put(state, "Mountain Giant", player, 7, SURFACE)
}

#[test]
fn nightmare_pushes_an_oversized_minion_whole() {
    let mut state = realm();
    put(&mut state, "Nightmare", 0, 13, SURFACE);
    let giant = giant(&mut state, 1);
    act(&mut state, Action::EndTurn);
    choose(&mut state, |a| matches!(a, Action::ChooseUnitStep { unit_id, dest } if *unit_id == giant && dest.sq == 6));
    assert_eq!(unit(&state, giant).sq, 6);
}

#[test]
fn harpooneers_reach_a_minion_at_their_own_water_site_and_an_oversized_one() {
    let mut state = realm();
    site(&mut state, 13, "Stream");
    let harpooneers = put(&mut state, "Ormund Harpooneers", 0, 13, SURFACE);
    let troll = put(&mut state, "Cave Trolls", 1, 13, SURFACE);
    let giant = giant(&mut state, 1);
    let mut pulls: Vec<_> = abilities(&state, harpooneers);
    pulls.sort_by_key(|pull| format!("{pull:?}"));
    assert_eq!(pulls, [Activation::PullUnit { unit_id: troll }, Activation::PullUnit { unit_id: giant }]);
    act(&mut state, Action::ActivateAbility { source_id: harpooneers, ability: Activation::PullUnit { unit_id: giant } });
    assert_eq!(unit(&state, giant).damage, 1);
}

#[test]
fn avatar_of_air_flies_an_oversized_unit_atop_his_site() {
    let mut state = realm();
    site(&mut state, 13, "Spire");
    let own = avatar(&state, 0);
    unit_mut(&mut state, own).card = card("Avatar of Air");
    unit_mut(&mut state, own).sq = 13;
    let giant = giant(&mut state, 1);
    assert!(abilities(&state, own).iter().any(|ability| {
        matches!(ability, Activation::Printed { target_unit: Some(id), .. } if *id == giant)
    }));
}

// --- Entering, leaving and moving sites ---

#[test]
fn wayfaring_pilgrim_enters_a_corner_when_summoned_there() {
    let mut state = realm();
    summon(&mut state, "Wayfaring Pilgrim", 4, SURFACE);
    assert!(state.has_pending_response());
    let cards = state.players[0].hand.len();
    choose(&mut state, |a| *a == Action::ChooseDeck { deck: Some(DeckChoice::Spellbook) });
    assert_eq!(state.players[0].hand.len(), cards + 1);
}

#[test]
fn castle_haunt_stays_with_a_site_that_moves() {
    let mut state = realm();
    site(&mut state, 7, "Observatory");
    let haunt = summon(&mut state, "Castle Haunt", 7, SURFACE);
    state.players[0].hand = vec![card("Atlas Wanderers")];
    act(&mut state, Action::CastMinion { hand_idx: 0, sq: 7, region: SURFACE });
    choose(&mut state, |a| *a == Action::ChooseSiteGenesisTarget { source_sq: 7, target_sq: 8 });
    assert!(alive(&state, haunt) && unit(&state, haunt).sq == 8);
    assert_eq!(state.sites[8].unwrap().card, card("Observatory"));
}

// --- One effect for each source ---

#[test]
fn each_scourge_zombies_in_the_cemetery_may_return() {
    let mut state = realm();
    state.players[0].cemetery = [card("Scourge Zombies"); 2].into_iter().collect();
    let mortal = put(&mut state, "Foot Soldier", 0, 7, SURFACE);
    sorcery_engine::effects::kill_minion(&mut state, mortal);
    sorcery_engine::engine::check_state_based_with::<false, _>(&mut state, &StaticScriptRegistry::build(), &mut Vec::new());
    for _ in 0..2 {
        choose(&mut state, |a| *a == Action::ChooseEntity { entity_id: Some(mortal) });
    }
    assert_eq!(state.units.iter().filter(|u| u.card == card("Scourge Zombies") && u.sq == 7 && u.tapped).count(), 2);
}

#[test]
fn a_silenced_skeleton_can_still_be_sacrificed() {
    let mut state = realm();
    state.players[0].cemetery.push(card("Bone Jumble"));
    aura(&mut state, "Silence", 0b110_0011 << 6);
    let skeleton = put(&mut state, "Skeleton", 0, 7, SURFACE);
    assert!(unit(&state, skeleton).silenced);
    let ability = abilities(&state, skeleton)[0];
    act(&mut state, Action::ActivateAbility { source_id: skeleton, ability });
    assert!(state.units.iter().any(|u| u.card == card("Bone Jumble") && u.sq == 7));
}

#[test]
fn stitched_abomination_leaves_a_protected_cemetery_alone() {
    let mut state = realm();
    state.sites[18] = Some(Site::played(card("Wormelow Tump"), 1, 18));
    for sq in [14, 17] {
        state.sites[sq] = Some(Site::played(card("Valley"), 1, sq as u8));
    }
    state.players[0].cemetery.push(card("Cave Trolls"));
    state.players[1].cemetery.push(card("Cave Trolls"));
    summon(&mut state, "Stitched Abomination", 7, SURFACE);
    let owners: Vec<u8> = actions(&state).into_iter().filter_map(|a| match a {
        Action::Stitch { card: Some((owner, _)), .. } => Some(owner),
        _ => None,
    }).collect();
    assert_eq!(owners, [0]);
}

// --- Damage ---

#[test]
fn hemogolem_deals_its_controller_what_it_was_dealt() {
    let mut state = realm();
    let golem = put(&mut state, "Hemogolem", 0, 1, SURFACE);
    let own = avatar(&state, 0);
    let life = unit(&state, own).life;
    cast(&mut state, "Zap!", None, Some(golem));
    let dealt = unit(&state, golem).damage;
    assert!(dealt > 0);
    assert_eq!(unit(&state, own).life, life - dealt);
    unit_mut(&mut state, own).life = 0;
    unit_mut(&mut state, own).deaths_door = true;
    unit_mut(&mut state, own).door_turn = 1;
    cast(&mut state, "Zap!", None, Some(golem));
    assert_eq!((state.phase, state.winner), (Phase::Over, Some(1)), "damage at Death's Door is a death blow");
}

#[test]
fn corpse_explosion_damages_the_units_below_a_site() {
    let mut state = realm();
    let wight = put(&mut state, "Barrow Wight", 1, 1, BELOW);
    state.players[1].cemetery = [card("Ancient Dragon"); 4].into_iter().collect();
    state.players[0].hand = vec![card("Corpse Explosion")];
    choose(&mut state, |a| matches!(a, Action::CastMagic { .. }));
    for _ in 0..20 {
        if !state.has_pending_response() { break; }
        choose(&mut state, |a| !matches!(a, Action::FinishSelection));
    }
    assert!(!alive(&state, wight));
}

// --- Artifacts ---

#[test]
fn man_made_ice_age_disables_a_false_idol() {
    for disabled in [false, true] {
        let mut state = realm();
        artifact(&mut state, "False Idol", 7, SURFACE, None);
        if disabled { aura(&mut state, "Man-made Ice Age", 0b110_0011 << 6); }
        let far = put(&mut state, "Foot Soldier", 0, 19, SURFACE);
        let near = put(&mut state, "Foot Soldier", 0, 2, SURFACE);
        act(&mut state, Action::MoveUnit { unit_id: far, dest: Loc { sq: 18, region: SURFACE } });
        act(&mut state, Action::MoveUnit { unit_id: near, dest: Loc { sq: 1, region: SURFACE } });
        assert_eq!(state.players[1].hand.len(), usize::from(!disabled));
    }
}

#[test]
fn spear_of_destiny_reaches_a_stealthed_minion() {
    let mut state = realm();
    let own = avatar(&state, 0);
    let spear = artifact(&mut state, "Spear of Destiny", 0, SURFACE, Some(own));
    let hidden = put(&mut state, "Lone Wolf", 1, 18, SURFACE);
    unit_mut(&mut state, hidden).stealth = true;
    assert!(abilities(&state, spear).iter().any(|ability| {
        matches!(ability, Activation::Printed { target_unit: Some(id), .. } if *id == hidden)
    }));
}

#[test]
fn a_silenced_animated_flood_stops_flooding() {
    let mut state = realm();
    let own = avatar(&state, 0);
    unit_mut(&mut state, own).card = card("Enchantress");
    let flood = aura(&mut state, "Flood", 0b110_0011 << 6);
    let victim = put(&mut state, "Cave Trolls", 1, 1, SURFACE);
    cast(&mut state, "Zap!", None, Some(victim));
    choose(&mut state, |a| *a == Action::AnimateAura { aura_id: Some(flood) });
    let flooded = |state: &GameState| state.terrain_masks().water & 0b110_0011 << 6;
    assert_ne!(flooded(&state), 0);
    aura(&mut state, "Silence", 0b110_0011 << 6);
    put(&mut state, "Cave Trolls", 1, 4, SURFACE); // Settles the new Aura.
    assert!(unit(&state, flood).silenced);
    assert_eq!(flooded(&state), 0);
}
