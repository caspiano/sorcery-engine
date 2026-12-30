use sorcery_engine::session::Player;
use sorcery_engine::engine::Activation;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::{
    EffectCtx, HookFn, ScriptRegistry, deal_damage_to_unit_id, summon_token_at,
};
use sorcery_engine::engine::{Action, DeckChoice, DeckSpec, Penalty, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn realm() -> GameState {
    realm_with_driver()
}

fn realm_with_driver() -> GameState {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Earth").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()], 1, 0, GameFormat::Constructed,     );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    state
}
fn noop(_: &mut GameState, _: &EffectCtx) {}
struct Deathrites;
impl ScriptRegistry for Deathrites {
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        matches!(card.def().name, "Field Laborers" | "Apprentice Wizard").then_some(noop)
    }
}
fn act<R: ScriptRegistry>(state: &mut GameState, player: u8, action: Action, registry: &R) {
    apply_action_with::<false, _>(state, player, action, registry, &mut Vec::new()).unwrap();
}

#[test]
fn lance_enters_carried_and_kills_before_normal_retaliation() {
    let mut state = realm();
    let knight = card_by_name("Blue Knight").unwrap();
    let lance = card_by_name("Lance").unwrap();
    state.players[0].hand.push(knight);
    state.sites[0] = Some(Site::played(card_by_name("Spire").unwrap(), 0, 0));
    state.sites[1] = Some(Site::played(card_by_name("Stream").unwrap(), 0, 1));
    let registry = sorcery_engine::StaticScriptRegistry::build();
    act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 2, region: Region::Surface }, &registry);
    let attacker = state.units.iter().find(|unit| unit.card == knight).unwrap().id;
    let token = state.artifacts.iter().find(|artifact| artifact.card == lance).expect("entry grants a Lance");
    assert_eq!(token.carried_by, Some(attacker));
    assert!(token.card.def().is_token);
    let target = summon_token_at(&mut state, "Bosk Troll", 1, 2, Region::Surface).unwrap();
    state.turn += 1;
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: target }, &registry);
    assert!(state.unit_index(target).is_none());
    assert_eq!(state.units[state.unit_index(attacker).unwrap()].damage, 0);
    assert!(!state.artifacts.iter().any(|artifact| artifact.card == lance));
    assert!(!state.players[0].cemetery.contains(&lance));
}

#[test]
fn stacked_lances_add_damage_once_and_do_not_break_against_sites() {
    use sorcery_engine::state::Artifact;
    let mut state = realm();
    let lance = card_by_name("Lance").unwrap();
    let attacker = summon_token_at(&mut state, "Blue Knight", 0, 2, Region::Surface).unwrap();
    let additional = state.alloc_id();
    state.artifacts.push(Artifact {
        id: additional, card: lance, owner: 0, controller: 0, sq: 2, region: Region::Surface,
        carried_by: Some(attacker), tapped: false, facing: 0,
    });
    state.turn += 1;
    state.sites[2].as_mut().unwrap().controller = 1;
    let mut site = state.clone();
    let life = site.avatar_of(1).unwrap().life;
    act(&mut site, 0, Action::AttackSite { attacker_id: attacker, sq: 2 }, &Deathrites);
    assert_eq!(site.avatar_of(1).unwrap().life, life - 3);
    assert_eq!(site.artifacts.iter().filter(|artifact| artifact.card == lance).count(), 2);

    let defender = summon_token_at(&mut state, "Greater Blood Demon", 1, 2, Region::Surface).unwrap();
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: defender }, &Deathrites);
    assert_eq!(state.units[state.unit_index(defender).expect("the attacker strikes only once")].damage, 5);
    assert!(state.unit_index(attacker).is_none());
    assert!(!state.artifacts.iter().any(|artifact| artifact.card == lance));
}

#[test]
fn defending_lance_strikes_first_and_cannot_strike_again_after_ward() {
    let mut state = realm();
    let lance = card_by_name("Lance").unwrap();
    let attacker = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let defender = summon_token_at(&mut state, "Blue Knight", 1, 2, Region::Surface).unwrap();
    state.turn += 1;
    let attack = Action::AttackUnit { attacker_id: attacker, target_id: defender };
    let mut warded = state.clone();
    let attacker_index = warded.unit_index(attacker).unwrap();
    warded.units[attacker_index].ward = true;
    act(&mut warded, 0, attack, &Deathrites);
    assert!(warded.unit_index(defender).is_none());
    let survivor = &warded.units[warded.unit_index(attacker).expect("the defender already struck")];
    assert_eq!(survivor.damage, 0);
    assert!(!survivor.ward);
    assert!(!warded.artifacts.iter().any(|artifact| artifact.card == lance));

    act(&mut state, 0, attack, &Deathrites);
    assert!(state.unit_index(attacker).is_none());
    assert_eq!(state.units[state.unit_index(defender).unwrap()].damage, 0);
    assert!(!state.artifacts.iter().any(|artifact| artifact.card == lance));
}

#[test]
fn arbalest_modifies_each_recipient_after_the_strike_is_split() {
    use sorcery_engine::state::Artifact;
    let mut state = realm();
    let attacker = summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let original = summon_token_at(&mut state, "Atlas Wanderers", 1, 2, Region::Surface).unwrap();
    let defender = summon_token_at(&mut state, "Apprentice Wizard", 1, 2, Region::Surface).unwrap();
    let original_index = state.unit_index(original).unwrap();
    state.units[original_index].power_mod = 4;
    let arbalest = state.alloc_id();
    state.artifacts.push(Artifact {
        id: arbalest, card: card_by_name("Peacemaker Arbalest").unwrap(), owner: 0, controller: 0,
        sq: 2, region: Region::Surface, carried_by: Some(attacker), tapped: false, facing: 0,
    });
    state.turn += 1;
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: original }, &Deathrites);
    let mask = 1u64 << state.unit_index(defender).unwrap();
    act(&mut state, 1, Action::Defend { units: mask }, &Deathrites);
    act(&mut state, 1, Action::StayInFight { stay: true }, &Deathrites);
    let assign = Action::AllocateDamage { target_id: original, amount: 6 };
    assert!(expand_actions_with(&state, 0, &Deathrites).contains(&assign));
    act(&mut state, 0, assign, &Deathrites);
    assert_eq!(state.units[state.unit_index(original).unwrap()].damage, 6);
    assert!(state.unit_index(defender).is_none(), "the spellcaster takes the +1 bonus on its zero share");
}

#[test]
fn arbalest_counts_a_lance_held_during_simultaneous_first_strikes() {
    use sorcery_engine::state::Artifact;
    let mut state = realm();
    let attacker = summon_token_at(&mut state, "White Knight", 0, 2, Region::Surface).unwrap();
    let defender = summon_token_at(&mut state, "White Knight", 1, 2, Region::Surface).unwrap();
    state.turn += 1;
    for (name, owner, bearer) in [
        ("Lance", 0, attacker),
        ("Peacemaker Arbalest", 0, attacker),
        ("Lance", 1, defender),
    ] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id, card: card_by_name(name).unwrap(), owner, controller: owner, sq: 2,
            region: Region::Surface, carried_by: Some(bearer), tapped: false, facing: 0,
        });
    }
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: defender }, &Deathrites);
    assert!(state.unit_index(defender).is_none());
    assert_eq!(state.units[state.unit_index(attacker).unwrap()].damage, 4);
    assert!(!state.artifacts.iter().any(|item| item.card.def().name == "Lance"));
}

#[test]
fn three_foot_soldiers_are_prevented_by_maidens_and_by_turtles() {
    for name in ["Shield Maidens", "Tufted Turtles"] {
        let mut state = realm();
        let attacker = summon_token_at(&mut state, name, 0, 2, Region::Surface).unwrap();
        let defenders = [0; 3].map(|_| summon_token_at(&mut state, "Foot Soldier", 1, 2, Region::Surface).unwrap());
        state.turn += 1;
        act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: defenders[0] }, &Deathrites);
        let mask = defenders[1..].iter().fold(0, |mask, id| mask | (1 << state.unit_index(*id).unwrap()));
        act(&mut state, 1, Action::Defend { units: mask }, &Deathrites);
        act(&mut state, 1, Action::StayInFight { stay: true }, &Deathrites);
        act(&mut state, 0, Action::AllocateDamage { target_id: defenders[0], amount: 2 }, &Deathrites);
        let index = state.unit_index(attacker).expect("the aggregate Foot Soldier damage was prevented");
        assert_eq!(state.units[index].damage, 0);
        let zap = card_by_name("Zap!").unwrap();
        sorcery_engine::effects::deal_damage_from(&mut state, zap, [(attacker, 1)]);
        assert_eq!(state.units[index].damage, i16::from(name == "Tufted Turtles"));
        state.turn += 1;
        sorcery_engine::effects::deal_damage_from(&mut state, zap, [(attacker, 1)]);
        assert_eq!(state.units[index].damage, i16::from(name == "Tufted Turtles"));
    }
}

#[test]
fn ironclad_reduces_direct_strikes_but_loses_full_life_from_a_site_strike() {
    let mut direct = realm();
    let attacker = summon_token_at(&mut direct, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    direct.turn += 1;
    let target = direct.players[1].avatar_unit_id;
    let index = direct.unit_index(target).unwrap();
    direct.units[index].card = card_by_name("Ironclad").unwrap();
    direct.sites[2].as_mut().unwrap().controller = 1;
    let life = direct.units[index].life;

    let mut site = direct.clone();
    site.units[index].sq = 19;
    act(&mut site, 0, Action::AttackSite { attacker_id: attacker, sq: 2 }, &Deathrites);
    assert_eq!(site.avatar_of(1).unwrap().life, life - 3);

    direct.units[index].sq = 2;
    act(&mut direct, 0, Action::AttackUnit { attacker_id: attacker, target_id: target }, &Deathrites);
    assert_eq!(direct.avatar_of(1).unwrap().life, life - 1);
}

#[test]
fn ironclad_reduces_each_simultaneous_foot_soldier_strike() {
    use sorcery_engine::engine::DamagePrevention;
    let mut state = realm();
    let attacker = state.players[0].avatar_unit_id;
    let index = state.unit_index(attacker).unwrap();
    state.units[index].card = card_by_name("Ironclad").unwrap();
    state.units[index].sq = 2;
    state.units[index].ward = true;
    let life = state.units[index].life;
    let defenders = [0; 3].map(|_| summon_token_at(&mut state, "Foot Soldier", 1, 2, Region::Surface).unwrap());
    state.turn += 1;
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: defenders[0] }, &Deathrites);
    let mask = defenders[1..].iter().fold(0, |mask, id| mask | (1 << state.unit_index(*id).unwrap()));
    act(&mut state, 1, Action::Defend { units: mask }, &Deathrites);
    act(&mut state, 1, Action::StayInFight { stay: true }, &Deathrites);
    act(&mut state, 0, Action::AllocateDamage { target_id: defenders[0], amount: 1 }, &Deathrites);
    let choices = [DamagePrevention::Ward, DamagePrevention::Reduction]
        .map(|effect| Action::ChooseDamagePrevention { unit_id: attacker, effect });
    assert_eq!(expand_actions_with(&state, 0, &Deathrites), choices);
    for (choice, preserves_ward) in [(choices[0], false), (choices[1], true)] {
        let mut branch = state.clone();
        act(&mut branch, 0, choice, &Deathrites);
        let avatar = branch.avatar_of(0).unwrap();
        assert_eq!(avatar.life, life);
        assert_eq!(avatar.ward, preserves_ward);
    }
}

#[test]
fn ironclad_prevents_a_death_blow_before_consuming_ward() {
    let mut state = realm();
    let target = state.players[1].avatar_unit_id;
    let index = state.unit_index(target).unwrap();
    let avatar = &mut state.realm.units[index];
    avatar.card = card_by_name("Ironclad").unwrap();
    avatar.life = 0;
    avatar.deaths_door = true;
    avatar.door_turn = state.turn - 1;
    avatar.ward = true;

    let source = card_by_name("Abyssal Assault").unwrap();
    sorcery_engine::effects::deal_damage_from(&mut state, source, [(target, 1), (target, 2)]);
    let prevent = |effect| Action::ChooseDamagePrevention { unit_id: target, effect };
    use sorcery_engine::engine::DamagePrevention;
    let mut spend = state.clone();
    spend.apply(Player::P1, prevent(DamagePrevention::Ward)).unwrap();
    assert!(!spend.avatar_of(1).unwrap().ward);
    assert_eq!(spend.phase, Phase::Main);
    state.apply(Player::P1, prevent(DamagePrevention::Reduction)).unwrap();
    assert!(state.avatar_of(1).unwrap().ward);
    assert_eq!(state.phase, Phase::Main);
    sorcery_engine::effects::deal_damage_from(&mut state, source, [(target, 3)]);
    assert!(!state.avatar_of(1).unwrap().ward);
    assert_eq!(state.phase, Phase::Main);
    sorcery_engine::effects::deal_damage_from(&mut state, source, [(target, 3)]);
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(0));
}

#[test]
fn ironclad_prevents_briar_patch_damage_before_consuming_ward() {
    let mut state = realm();
    let mover = state.players[0].avatar_unit_id;
    let index = state.unit_index(mover).unwrap();
    state.units[index].card = card_by_name("Ironclad").unwrap();
    state.units[index].sq = 2;
    state.units[index].ward = true;
    state.sites[3] = Some(Site::played(card_by_name("Briar Patch").unwrap(), 1, 3));
    let life = state.units[index].life;

    act(
        &mut state, 0,
        Action::MoveUnit { unit_id: mover, dest: Loc { sq: 3, region: Region::Surface } },
        &sorcery_engine::StaticScriptRegistry::build(),
    );
    let avatar = state.avatar_of(0).unwrap();
    assert_eq!(avatar.sq, 3);
    assert_eq!(avatar.life, life);
    assert!(avatar.ward);
}

#[test]
fn shellycoat_reduces_magic_and_strikes_before_ward() {
    use sorcery_engine::engine::DamagePrevention;
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let card = |name| card_by_name(name).unwrap();
    let mut state = realm_with_driver();
    state.sites[2] = Some(Site::played(card("Spire"), 0, 2));
    let target = summon_token_at(&mut state, "Shellycoat", 1, 7, Region::Surface).unwrap();
    let attacker = summon_token_at(&mut state, "Field Laborers", 0, 7, Region::Surface).unwrap();
    state.turn += 1;
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card("Zap!"));
    let target_index = state.unit_index(target).unwrap();
    state.units[target_index].ward = true;
    let zap = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: Some(7),
        target_unit: Some(target),
    };
    let mut friendly = state.clone();
    friendly.units[target_index].controller = 0;
    assert!(expand_actions_with(&friendly, 0, &registry).contains(&zap));
    act(&mut friendly, 0, zap, &registry);
    let choices = [DamagePrevention::Ward, DamagePrevention::Reduction]
        .map(|effect| Action::ChooseDamagePrevention { unit_id: target, effect });
    assert_eq!(expand_actions_with(&friendly, 0, &registry), choices);
    for (choice, preserves_ward) in [(choices[0], false), (choices[1], true)] {
        let mut branch = friendly.clone();
        act(&mut branch, 0, choice, &registry);
        assert_eq!(branch.units[target_index].ward, preserves_ward, "Frames");
        assert_eq!(branch.units[target_index].damage, 0);
    }

    let strike = Action::AttackUnit { attacker_id: attacker, target_id: target };
    let mut unwarded = state.clone();
    unwarded.units[target_index].ward = false;
    act(&mut unwarded, 0, strike, &registry);
    assert_eq!(unwarded.units[unwarded.unit_index(target).unwrap()].damage, 1);

    act(&mut state, 0, strike, &registry);
    let survivor = &state.units[state.unit_index(target).unwrap()];
    assert_eq!(survivor.damage, 0);
    assert!(!survivor.ward);
}

#[test]
fn witch_curse_causes_life_loss_without_delivering_a_death_blow() {
    let mut state = realm();
    let caster = state.players[0].avatar_unit_id;
    let index = state.unit_index(caster).unwrap();
    state.units[index].card = card_by_name("Witch").unwrap();
    let target = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[target].card = card_by_name("Ironclad").unwrap();
    state.units[target].life = 2;
    state.units[target].ward = true;
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let curse = Action::activate(caster, Activation::ApplyPenalty { target_id: state.units[target].id, penalty: Penalty::LifeLoss });

    act(&mut state, 0, curse, &registry);
    let avatar = state.avatar_of(1).unwrap();
    assert_eq!(avatar.life, 2);
    assert!(!avatar.ward);
    state.units[index].tapped = false;
    act(&mut state, 0, curse, &registry);
    let avatar = state.avatar_of(1).unwrap();
    assert!(avatar.deaths_door);
    state.turn += 2;
    state.units[index].tapped = false;
    act(&mut state, 0, curse, &registry);
    assert_eq!(state.phase, Phase::Main);
    assert_eq!(state.winner, None);
}

#[test]
fn witch_curses_select_both_avatars_and_spell_tax_applies_only_next_turn() {
    let mut state = realm();
    let witch = state.players[0].avatar_unit_id;
    let enemy = state.players[1].avatar_unit_id;
    let witch_index = state.unit_index(witch).unwrap();
    state.units[witch_index].card = card_by_name("Witch").unwrap();
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let curse = |target_id, penalty| Action::activate(witch, Activation::ApplyPenalty { target_id, penalty });
    let legal = expand_actions_with(&state, 0, &registry);
    for target in [witch, enemy] {
        for mode in [Penalty::LifeLoss, Penalty::SpellCost, Penalty::Power] {
            assert!(legal.contains(&curse(target, mode)));
        }
    }
    let mut different_region = state.clone();
    let enemy_index = different_region.unit_index(enemy).unwrap();
    different_region.units[enemy_index].region = Region::Underwater;
    let invalid = curse(enemy, Penalty::LifeLoss);
    assert!(!expand_actions_with(&different_region, 0, &registry).contains(&invalid));
    assert!(apply_action_with::<false, _>(&mut different_region, 0, invalid, &registry, &mut Vec::new()).is_err());
    assert!(!different_region.avatar_of(0).unwrap().tapped);

    let spell = card_by_name("Zap!").unwrap();
    state.players[0].hand.push(spell);
    state.players[0].spellbook.push(spell);
    act(&mut state, 0, curse(witch, Penalty::SpellCost), &registry);
    assert!(state.avatar_of(0).unwrap().tapped);
    assert!(apply_action_with::<false, _>(&mut state, 0, curse(enemy, Penalty::SpellCost), &registry, &mut Vec::new()).is_err());

    // Zap costs one mana. The self-curse does not raise costs on this turn.
    let zap_is_legal = |state: &GameState| expand_actions_with(state, 0, &registry)
        .iter().any(|action| matches!(action, Action::CastMagic { hand_idx: 0, .. }));
    for site in state.sites.iter_mut().flatten() {
        site.controller = 1;
    }
    state.sites[0] = Some(Site::played(card_by_name("Spire").unwrap(), 0, 0));
    assert_eq!(state.available_mana(0), 1);
    assert!(zap_is_legal(&state));
    state.players[1].spellbook.extend([spell; 2]);
    let draw = Action::DrawChoice { deck: DeckChoice::Spellbook };
    for _ in 0..2 {
        act(&mut state, 0, Action::EndTurn, &registry);
        act(&mut state, 1, draw, &registry);
        act(&mut state, 1, Action::EndTurn, &registry);
        state.players[0].spellbook.push(spell);
        act(&mut state, 0, draw, &registry);
        if state.turn == 5 {
            assert!(!zap_is_legal(&state));
            let cast = Action::CastMagic {
                hand_idx: 0, caster_id: witch, target_sq: Some(state.avatar_of(1).unwrap().sq), target_unit: Some(enemy),
            };
            let error = apply_action_with::<false, _>(&mut state, 0, cast, &registry, &mut Vec::new());
            assert_eq!(error, Err("not enough mana"));
            let mut affordable = state.clone();
            affordable.gain_mana(0, 1);
            assert!(expand_actions_with(&affordable, 0, &registry).contains(&cast));
            act(&mut affordable, 0, cast, &registry);
            assert_eq!(affordable.available_mana(0), 0);
        }
    }
    assert!(zap_is_legal(&state));
}

#[test]
fn witch_power_curses_stack_and_expire_at_the_witch_players_next_start() {
    let mut state = realm();
    let witch = state.players[0].avatar_unit_id;
    let target = state.players[1].avatar_unit_id;
    let index = state.unit_index(witch).unwrap();
    state.units[index].card = card_by_name("Witch").unwrap();
    let target_index = state.unit_index(target).unwrap();
    state.units[target_index].power_mod = 7;
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let action = Action::activate(witch, Activation::ApplyPenalty { target_id: target, penalty: Penalty::Power });
    let attack = |state: &GameState| state.unit_attack(state.avatar_of(1).unwrap());
    let original = attack(&state);
    act(&mut state, 0, action, &registry);
    assert_eq!(attack(&state), original - 3);
    state.units[index].tapped = false;
    act(&mut state, 0, action, &registry);
    assert_eq!(attack(&state.clone()), original - 6);
    for player in &mut state.players {
        player.atlas.push(card_by_name("Valley").unwrap());
    }
    act(&mut state, 0, Action::EndTurn, &registry);
    assert_eq!(attack(&state), original - 6);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Atlas }, &registry);
    act(&mut state, 1, Action::EndTurn, &registry);
    assert_eq!(attack(&state), original);
}

#[test]
fn ward_prevents_all_simultaneous_contributions_to_one_unit() {
    let mut state = realm();
    let unit = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let index = state.unit_index(unit).unwrap();
    state.units[index].ward = true;
    let source = card_by_name("Abyssal Assault").unwrap();
    sorcery_engine::effects::deal_damage_from(&mut state, source, [(unit, 1), (unit, 1)]);
    assert!(!state.units[index].ward);
    assert_eq!(state.units[index].damage, 0);
}

#[test]
fn simultaneous_avatar_death_blows_draw_but_ward_and_first_strike_change_the_result() {
    for (ward, first_strike, reached_door_this_turn, winner) in [
        (false, false, false, None),
        (true, false, false, Some(1)),
        (false, true, false, Some(0)),
        (false, false, true, Some(1)),
    ] {
        let mut state = realm();
        let [attacker, defender] = state.players.each_ref().map(|player| player.avatar_unit_id);
        for id in [attacker, defender] {
            let index = state.unit_index(id).unwrap();
            let unit = &mut state.realm.units[index];
            unit.sq = 2;
            unit.life = 0;
            unit.deaths_door = true;
            unit.door_turn = state.turn - 1;
        }
        let index = state.unit_index(defender).unwrap();
        state.units[index].ward = ward;
        if reached_door_this_turn {
            state.units[index].door_turn = state.turn;
        }
        if first_strike {
            let index = state.unit_index(attacker).unwrap();
            state.units[index].extra_keywords.0 |= Keywords::STRIKE_FIRST;
        }
        act(
            &mut state,
            0,
            Action::AttackUnit {
                attacker_id: attacker,
                target_id: defender,
            },
            &Deathrites,
        );
        assert_eq!(state.phase, Phase::Over);
        assert_eq!(state.winner, winner);
        assert!(!state.decked_out);
        assert!(!state.has_pending_response());
    }
}

#[test]
fn minor_explosion_applies_both_death_blows_at_one_location() {
    let mut state = realm();
    for sq in [1, 3, 4] {
        state.sites[sq] = Some(Site::played(
            card_by_name("Active Volcano").unwrap(),
            0,
            sq as u8,
        ));
    }
    state.sites[2] = Some(Site::played(card_by_name("Pond").unwrap(), 0, 2));
    state.players[0]
        .hand
        .push(card_by_name("Minor Explosion").unwrap());
    let [caster_id, enemy] = state.players.each_ref().map(|player| player.avatar_unit_id);
    for id in [caster_id, enemy] {
        let index = state.unit_index(id).unwrap();
        let unit = &mut state.realm.units[index];
        unit.sq = 2;
        unit.life = 0;
        unit.deaths_door = true;
        unit.door_turn = state.turn - 1;
    }
    let swimmer =
        summon_token_at(&mut state, "Coral-Reef Kelpie", 1, 2, Region::Underwater).unwrap();
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(19),
                target_unit: None,
            },
            &sorcery_engine::StaticScriptRegistry::build(),
            &mut Vec::new()
        )
        .is_err()
    );
    act(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(2),
            target_unit: None,
        },
        &sorcery_engine::StaticScriptRegistry::build(),
    );

    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, None);
    assert!(!state.decked_out);
    assert_eq!(state.units[state.unit_index(swimmer).unwrap()].damage, 0);
}

#[test]
fn minor_explosion_respects_fire_immunity_and_printed_ability_loss() {
    let mut state = realm();
    let registry = sorcery_engine::StaticScriptRegistry::build();
    state.sites[2] = Some(Site::played(card_by_name("River of Flame").unwrap(), 0, 2));
    state.sites[1] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 0, 1));
    state.players[0].hand.push(card_by_name("Minor Explosion").unwrap());
    let phoenix = summon_token_at(&mut state, "Askelon Phoenix", 1, 3, Region::Surface).unwrap();
    let ignis = summon_token_at(&mut state, "Ignis Rex", 1, 3, Region::Surface).unwrap();
    let silenced = summon_token_at(&mut state, "Askelon Phoenix", 1, 3, Region::Surface).unwrap();
    let silenced_index = state.unit_index(silenced).unwrap();
    state.units[silenced_index].silenced = true;
    act(&mut state, 0, Action::CastSiteMagic {
        hand_idx: 0, sq: 2, region: Region::Surface, target_sq: Some(3),
    }, &registry);
    let phoenix = &state.units[state.unit_index(phoenix).unwrap()];
    assert_eq!(phoenix.damage, 0);
    assert_eq!(state.unit_attack(phoenix), 5);
    assert_eq!(state.units[state.unit_index(ignis).unwrap()].damage, 0);
    assert_eq!(state.units[silenced_index].damage, 3);
}

#[test]
fn phoenix_replaces_each_fire_defenders_strike_and_takes_other_damage() {
    let mut state = realm();
    let attacker = summon_token_at(&mut state, "Askelon Phoenix", 0, 2, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Askelon Phoenix", 1, 2, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Ignis Rex", 1, 2, Region::Surface).unwrap();
    let third = summon_token_at(&mut state, "Gyre Hippogriffs", 1, 2, Region::Surface).unwrap();
    state.turn += 1;
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: first }, &Deathrites);
    let defenders = [second, third].into_iter().fold(0, |mask, id| mask | (1 << state.unit_index(id).unwrap()));
    act(&mut state, 1, Action::Defend { units: defenders }, &Deathrites);
    act(&mut state, 1, Action::StayInFight { stay: true }, &Deathrites);
    act(&mut state, 0, Action::AllocateDamage { target_id: first, amount: 4 }, &Deathrites);
    let attacker = &state.units[state.unit_index(attacker).expect("Phoenix survives the two Fire strikes")];
    let defender = &state.units[state.unit_index(first).expect("Phoenix survives the Fire attack")];
    assert_eq!(attacker.damage, 3);
    assert_eq!(state.unit_attack(attacker), 6);
    assert_eq!(defender.damage, 0);
    assert_eq!(state.unit_attack(defender), 5);
}

#[test]
fn river_of_flame_casts_minor_explosion_only_at_a_location_in_its_chosen_region() {
    let mut state = realm();
    let registry = sorcery_engine::StaticScriptRegistry::build();
    state.sites[2] = Some(Site::played(card_by_name("River of Flame").unwrap(), 0, 2));
    state.sites[3] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 0, 3));
    state.players[0]
        .hand
        .push(card_by_name("Minor Explosion").unwrap());
    let buried = summon_token_at(&mut state, "Root Spider", 1, 3, Region::Underground).unwrap();
    let surface = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    let cast = |target_sq| Action::CastSiteMagic {
        hand_idx: 0,
        sq: 2,
        region: Region::Underground,
        target_sq,
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast(Some(3))));
    for target in [None, Some(19)] {
        assert!(
            apply_action_with::<false, _>(&mut state, 0, cast(target), &registry, &mut Vec::new())
                .is_err()
        );
    }
    assert_eq!(state.players[0].hand.len(), 1);
    act(&mut state, 0, cast(Some(3)), &registry);
    assert!(state.unit_index(buried).is_none());
    assert_eq!(state.units[state.unit_index(surface).unwrap()].damage, 0);
}

#[test]
fn normal_strikes_wait_for_simultaneous_first_strike_deathrites() {
    let [first, replay] = [first_strike(), first_strike()];
    assert_eq!(first, replay);
}

fn first_strike() -> Vec<String> {
    let mut state = realm_with_driver();
    let attacker =
        summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    let defender = summon_token_at(&mut state, "Apprentice Wizard", 1, 2, Region::Surface).unwrap();
    let survivor = summon_token_at(&mut state, "Bosk Troll", 1, 2, Region::Surface).unwrap();
    let retaliation = state.unit_attack(&state.units[state.unit_index(survivor).unwrap()]);
    let index = state.unit_index(attacker).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::STRIKE_FIRST;
    state.turn += 1;
    let mut history = Vec::new();
    let mut attempt = |state: &mut GameState, player, action| {
        #[cfg(feature = "serde")]
        {
            let record = sorcery_engine::ecs::snapshot::attempt_for_parity(
                state, history.len() + 1, player, action, &Deathrites,
            );
            assert_eq!(record["result"]["variant"], "Advanced", "{action:?}: {}", record["result"]);
            history.push(record.to_string());
        }
        #[cfg(not(feature = "serde"))]
        {
            let mut trace = Vec::new();
            apply_action_with::<true, _>(state, player, action, &Deathrites, &mut trace).unwrap();
            let offers = [0, 1].map(|seat| expand_actions_with(state, seat, &Deathrites));
            history.push(format!("{trace:?} {offers:?}"));
        }
    };
    attempt(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: target,
        },
    );
    #[cfg(feature = "serde")]
    let before = sorcery_engine::ecs::snapshot::capture(&state);
    let mask = (1u64 << state.unit_index(defender).unwrap()) | (1u64 << state.unit_index(survivor).unwrap());
    attempt(&mut state, 1, Action::Defend { units: mask });
    attempt(
        &mut state,
        1,
        Action::StayInFight { stay: true },
    );
    for (target_id, amount) in [(target, 2), (defender, 3)] {
        attempt(&mut state, 0, Action::AllocateDamage { target_id, amount });
    }
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.units[state.unit_index(attacker).unwrap()].damage, 0);
    assert!(state.players[1].cemetery.is_empty());
    #[cfg(feature = "serde")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let death = &snapshot["death_flow"]["frames"]["driver"];
        let stack = death["stack"].as_array().unwrap();
        assert_eq!(stack.len(), 3);
        assert_eq!(stack[0]["id"], before["battle"]["combat_frame"]["id"]);
        assert_eq!(stack[0]["payload"]["fields"]["fields"]["variant"], "NormalStrike");
        assert_eq!(stack[1]["payload"]["variant"], "Settlement");
        assert_eq!(death["decision"]["owner"], stack[2]["id"]);
    }
    attempt(&mut state, 1, Action::OrderDeathrite { unit_id: defender });
    assert!(state.unit_index(target).is_none() && state.unit_index(defender).is_none());
    assert_eq!(state.units[state.unit_index(attacker).unwrap()].damage, retaliation);
    assert_eq!(state.units[state.unit_index(survivor).unwrap()].damage, 1);
    assert!(!state.has_pending_response());
    history
}

#[test]
fn declining_more_interceptors_closes_the_group_even_after_nested_deathrites() {
    struct Nested;
    fn kill_allies(state: &mut GameState, _: &EffectCtx) {
        let ids: Vec<_> = state
            .units
            .iter()
            .filter(|unit| unit.card.def().name == "Field Laborers")
            .map(|unit| unit.id)
            .collect();
        for id in ids {
            deal_damage_to_unit_id(state, id, 30);
        }
    }
    impl ScriptRegistry for Nested {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Apprentice Wizard" => Some(kill_allies),
                "Field Laborers" => Some(noop),
                _ => None,
            }
        }
    }
    let mut state = realm();
    let mover = summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Apprentice Wizard", 1, 3, Region::Surface).unwrap();
    let a = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let b = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let remaining = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    state.turn += 1;
    act(
        &mut state,
        0,
        Action::MoveUnit {
            unit_id: mover,
            dest: Loc {
                sq: 3,
                region: Region::Surface,
            },
        },
        &Nested,
    );
    act(
        &mut state,
        0,
        Action::ChooseMoveAttack { attacker_id: mover, target: None },
        &Nested,
    );
    act(
        &mut state,
        1,
        Action::Intercept {
            unit_id: Some(first),
        },
        &Nested,
    );
    assert!(state.unit_index(first).is_some());
    assert!(expand_actions_with(&state, 1, &Nested).contains(&Action::Intercept {
        unit_id: Some(remaining)
    }));
    act(&mut state, 1, Action::Intercept { unit_id: None }, &Nested);
    assert!(state.has_pending_response());
    assert!(!state.is_combat_pending());
    assert!(state.unit_index(a).is_some() && state.unit_index(b).is_some());
    act(
        &mut state,
        1,
        Action::OrderDeathrite { unit_id: a },
        &Nested,
    );
    assert!(state.unit_index(a).is_none() && state.unit_index(b).is_none());
    assert!(!state.units[state.unit_index(remaining).unwrap()].tapped);
    assert_eq!(state.action_player(), 0);
    assert!(state.pending_intercept().is_none());
    assert!(!state.has_pending_response());
}

#[test]
fn a_first_strike_kill_and_nested_deathrites_prevent_the_dead_attackers_strike() {
    struct Nested;
    fn kill_allies(state: &mut GameState, _: &EffectCtx) {
        let ids: Vec<_> = state
            .units
            .iter()
            .filter(|unit| unit.card.def().name == "Field Laborers")
            .map(|unit| unit.id)
            .collect();
        for id in ids {
            deal_damage_to_unit_id(state, id, 30);
        }
    }
    impl ScriptRegistry for Nested {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Apprentice Wizard" => Some(kill_allies),
                "Field Laborers" => Some(noop),
                _ => None,
            }
        }
    }
    let mut state = realm();
    let attacker = summon_token_at(&mut state, "Apprentice Wizard", 0, 2, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Bosk Troll", 1, 2, Region::Surface).unwrap();
    let a = summon_token_at(&mut state, "Field Laborers", 0, 3, Region::Surface).unwrap();
    let b = summon_token_at(&mut state, "Field Laborers", 0, 4, Region::Surface).unwrap();
    let index = state.unit_index(target).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::STRIKE_FIRST;
    state.turn += 1;
    act(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: target,
        },
        &Nested,
    );
    assert!(state.has_pending_response());
    assert_eq!(state.action_player(), 0);
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 0);
    act(
        &mut state,
        0,
        Action::OrderDeathrite { unit_id: a },
        &Nested,
    );
    assert!(state.unit_index(attacker).is_none());
    assert!(state.unit_index(a).is_none() && state.unit_index(b).is_none());
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 0);
    assert!(!state.has_pending_response());
}

#[test]
fn printed_lances_enter_attached_to_their_controller_for_each_occurrence() {
    let lance = card_by_name("Lance").unwrap();
    for name in [
        "Blue Knight", "Dame Britomart", "Purple Knight", "Reckless Squire",
        "Shameless Squire", "Sir Balin", "Sir Gaheris", "Sir Lancelot",
        "Sir Pellinore", "Sir Priamus", "Sir Yvain", "Thankless Squire",
        "Verdant Knight", "Weightless Squire", "Yellow Knight", "Foot Soldier",
    ] {
        let expected = match name {
            "Foot Soldier" => 0,
            "Thankless Squire" => 3,
            _ => 1,
        };
        for player in [0, 1] {
            let mut state = realm();
            let id = summon_token_at(&mut state, name, player, 2, Region::Surface).unwrap();
            let mut count = 0;
            for token in state.artifacts.iter().filter(|a| a.card == lance) {
                assert_eq!(token.carried_by, Some(id), "{name}");
                assert_eq!((token.owner, token.controller), (player, player), "{name}");
                assert_eq!((token.sq, token.region), (2, Region::Surface), "{name}");
                count += 1;
            }
            assert_eq!(count, expected, "{name}");
        }
    }
}
