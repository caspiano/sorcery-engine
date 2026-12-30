use sorcery_engine::session::Player;
use sorcery_engine::engine::Placement;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{ScriptRegistry, SiteMovementHook, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> (GameState, u16) {
    let deck = || DeckSpec {
        collection: vec![],
        avatar: card("Avatar of Earth"),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Spire"), u8::from(sq >= 3), sq as u8));
    }
    let wizard = summon_token_at(&mut state, "Apprentice Wizard", 0, 16, Region::Surface).unwrap();
    let index = state.unit_index(wizard).unwrap();
    state.units[index].stealth = true;
    let avatar = state.unit_index(state.players[0].avatar_unit_id).unwrap();
    state.units[avatar].sq = 2;
    let bells = state.alloc_id();
    let chains = state.alloc_id();
    for (id, name, sq) in [
        (bells, "Maddening Bells", 3),
        (chains, "Chains of Prometheus", 19),
    ] {
        state.artifacts.push(Artifact {
            id,
            card: card(name),
            owner: 1,
            controller: 1,
            sq,
            region: Region::Surface,
            carried_by: None,
            tapped: false,
            facing: 0,
        });
    }
    state.players[0].hand.push(card("Apprentice Wizard"));
    state.players[0].spellbook.push(card("Bone Spear"));
    (state, wizard)
}

struct Arrival;

impl ScriptRegistry for Arrival {
    fn site_movement(&self, site: CardId) -> Option<SiteMovementHook> {
        fn entered(state: &mut GameState, _: Site, id: u16, from: Option<Loc>, _: Loc, _: bool) {
            if from.is_none()
                && state.units[state.unit_index(id).unwrap()].card == card("Apprentice Wizard")
            {
                state.gain_mana(0, 1);
            }
        }
        matches!(site.def().name, "Spire" | "Boneyard").then_some(entered)
    }
}

fn act(state: &mut GameState, player: u8, action: Action) -> Result<(), &'static str> {
    apply_action_with::<true, _>(state, player, action, &Arrival, &mut Vec::new())
}

fn cast(caster_id: u16, sq: u8) -> Action {
    Action::CastMinionWithCaster {
        hand_idx: 0,
        caster_id,
        sq,
        region: Region::Surface,
    }
}

fn order_wizard_genesis(state: &GameState) -> Action {
    let unit_id = state
        .units
        .iter()
        .find(|unit| unit.card == card("Apprentice Wizard") && unit.sq == 1)
        .unwrap()
        .id;
    Action::OrderGenesis { unit_id }
}

#[test]
fn hand_minion_quotes_the_selected_caster_and_resumes_arrival_after_chains() {
    let [first, replay] = [(); 2].map(|()| {
        let (mut state, wizard) = realm();
        let strongest = [4, 5]
            .map(|sq| summon_token_at(&mut state, "Hellhounds", 0, sq, Region::Surface).unwrap());
        let avatar_cast = Action::CastMinion {
            hand_idx: 0,
            sq: 1,
            region: Region::Surface,
        };
        let spellcaster_cast = cast(wizard, 1);
        let offers = expand_actions_with(&state, 0, &Arrival);
        assert_eq!(state.available_mana(0), 3);
        assert!(offers.contains(&spellcaster_cast));
        assert!(!offers.contains(&avatar_cast));
        let before = format!("{state:?}");
        assert_eq!(act(&mut state, 0, avatar_cast), Err("not enough mana"));
        assert_eq!(
            act(&mut state, 0, cast(wizard, 6)),
            Err("illegal summoning location")
        );
        assert_eq!(
            act(&mut state, 0, cast(strongest[0], 1)),
            Err("illegal minion caster")
        );
        assert_eq!(format!("{state:?}"), before);

        let observed = observe_for_policy(&state, 0u8.try_into().unwrap(), &Arrival);
        assert!(observed.visible_choices.contains(&spellcaster_cast));
        assert!(!observed.visible_choices.contains(&avatar_cast));
        let opponent = observe_for_policy(&state, 1u8.try_into().unwrap(), &Arrival);
        assert!(!opponent.visible_choices.contains(&spellcaster_cast));
        let mut hidden = state.clone();
        hidden.players[1].hand.push(card("Firebolts"));
        state.players[1].hand.push(card("Bury"));
        assert_eq!(
            observe_for_policy(&state, 0u8.try_into().unwrap(), &Arrival),
            observe_for_policy(&hidden, 0u8.try_into().unwrap(), &Arrival),
        );

        let mut funded = state.clone();
        funded.gain_mana(0, 2);
        let funded_offers = expand_actions_with(&funded, 0, &Arrival);
        assert!(funded_offers.contains(&avatar_cast) && funded_offers.contains(&spellcaster_cast));
        act(&mut funded, 0, avatar_cast).unwrap();
        assert_eq!(funded.available_mana(0), 0);
        let funded_genesis = order_wizard_genesis(&funded);
        act(&mut funded, 0, funded_genesis).unwrap();
        act(&mut funded, 0, Action::ChooseUnit { unit_id: strongest[0] }).unwrap();
        assert!(!funded.has_pending_response());
        assert!(funded.units[funded.unit_index(wizard).unwrap()].stealth);

        let mut boundaries = Vec::new();
        let mut record = |state: &mut GameState, player, action| {
            #[cfg(feature = "serde")]
            {
                let step = sorcery_engine::ecs::snapshot::attempt_for_parity(
                    state,
                    boundaries.len() + 1,
                    player,
                    action,
                    &Arrival,
                );
                assert_eq!(step["result"]["variant"], "Advanced");
                boundaries.push(step.to_string());
            }
            #[cfg(not(feature = "serde"))]
            {
                act(state, player, action).unwrap();
                boundaries.push(format!("{:?}", expand_actions_with(state, 0, &Arrival)));
            }
        };
        record(&mut state, 0, spellcaster_cast);
        assert_eq!(state.available_mana(0), 0);
        // Codex, Stealth. The caster keeps the mark until the entire
        // spell and its triggered abilities have left the Storyline.
        assert!(state.units[state.unit_index(wizard).unwrap()].stealth);
        let genesis = order_wizard_genesis(&state);
        record(&mut state, 0, genesis);
        assert!(state.units[state.unit_index(wizard).unwrap()].stealth);
        assert_eq!(state.players[0].hand.as_slice(), [card("Bone Spear")]);
        assert!(state.players[0].spellbook.is_empty());
        assert!(
            state
                .units
                .iter()
                .any(|unit| unit.card == card("Apprentice Wizard") && unit.sq == 1)
        );
        let choose = strongest.map(|unit_id| Action::ChooseUnit { unit_id });
        assert_eq!(expand_actions_with(&state, 0, &Arrival), choose);
        let waiting = format!("{state:?}");
        assert!(act(&mut state, 1, choose[0]).is_err());
        assert_eq!(format!("{state:?}"), waiting);
        record(&mut state, 0, choose[0]);
        assert_eq!(state.available_mana(0), 1);
        assert!(!state.has_pending_response());
        assert!(!state.units[state.unit_index(wizard).unwrap()].stealth);
        assert!(act(&mut state, 0, choose[0]).is_err());
        assert_eq!(state.available_mana(0), 1);
        boundaries
    });
    assert_eq!(first, replay);
}

#[test]
fn boneyard_summon_does_not_charge_a_caster_and_still_runs_genesis_and_arrival() {
    let (mut state, wizard) = realm();
    let strongest = [4, 5]
        .map(|sq| summon_token_at(&mut state, "Hellhounds", 0, sq, Region::Surface).unwrap());
    state.sites[1] = None;
    state.players[0].hand[0] = card("Boneyard");
    state.players[0].cemetery.push(card("Apprentice Wizard"));
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 1 }).unwrap();
    let mana = state.available_mana(0);
    let avatar_stealth = state.avatar_of(0).unwrap().stealth;
    act(
        &mut state,
        0,
        Action::ChoosePlacement {
            placement: Some(Placement::Cemetery { index: 0, region: Region::Surface }),
        },
    )
    .unwrap();
    assert_eq!(state.available_mana(0), mana);
    assert_eq!(state.avatar_of(0).unwrap().stealth, avatar_stealth);
    assert!(state.units[state.unit_index(wizard).unwrap()].stealth);
    let genesis = order_wizard_genesis(&state);
    act(&mut state, 0, genesis).unwrap();
    assert_eq!(state.players[0].hand.as_slice(), [card("Bone Spear")]);
    let choose = strongest.map(|unit_id| Action::ChooseUnit { unit_id });
    assert_eq!(expand_actions_with(&state, 0, &Arrival), choose);
    act(&mut state, 0, choose[0]).unwrap();
    assert_eq!(state.available_mana(0), mana + 1);
    assert!(!state.has_pending_response());
}

#[test]
fn printed_caster_limits_and_large_hand_indices_are_validated_before_payment() {
    let (mut state, wizard) = realm();
    let skull = summon_token_at(&mut state, "Flaming Skull", 0, 17, Region::Surface).unwrap();
    let earl = summon_token_at(
        &mut state,
        "Earl of the Ivory Towers",
        0,
        18,
        Region::Surface,
    )
    .unwrap();
    let avatar = state.players[0].avatar_unit_id;
    for restricted in [skull, earl] {
        let action = cast(restricted, 1);
        assert!(!expand_actions_with(&state, 0, &Arrival).contains(&action));
        assert_eq!(act(&mut state, 0, action), Err("illegal minion caster"));
        assert_eq!(state.available_mana(0), 3);
        assert_eq!(
            state.players[0].hand.as_slice(),
            [card("Apprentice Wizard")]
        );
    }

    state.gain_mana(0, 2);
    state.players[0].hand.resize(256, card("Bone Spear"));
    state.players[0].hand[0] = card("Bone Spear");
    state.players[0].hand.push(card("Apprentice Wizard"));
    let chosen = |caster_id| Action::CastMinionWithCaster {
        hand_idx: 256,
        caster_id,
        sq: 1,
        region: Region::Surface,
    };
    let offers = expand_actions_with(&state, 0, &Arrival);
    assert!(offers.contains(&chosen(avatar)));
    assert!(offers.contains(&chosen(wizard)));
    assert!(!offers.contains(&Action::CastMinion {
        hand_idx: 0,
        sq: 1,
        region: Region::Surface
    }));
    act(&mut state, 0, chosen(wizard)).unwrap();
    let genesis = order_wizard_genesis(&state);
    act(&mut state, 0, genesis).unwrap();
    assert_eq!(
        state.players[0].hand.as_slice(),
        vec![card("Bone Spear"); 257]
    );
}

#[test]
fn printed_token_faces_cannot_be_cast_as_hand_minions() {
    let (mut state, wizard) = realm();
    let tokens = [
        "Bruin",
        "Skeleton",
        "Foot Soldier (English)",
        "Frog (Green)",
    ]
    .map(card);
    assert!(tokens.iter().all(|token| token.def().is_token));
    state.players[0].hand.clear();
    state.players[0].hand.extend(tokens);
    let before = state.players[0].hand.clone();

    assert!(
        !expand_actions_with(&state, 0, &sorcery_engine::effects::NoopRegistry)
            .iter()
            .any(|action| matches!(
                action,
                Action::CastMinion { .. } | Action::CastMinionWithCaster { .. }
            ))
    );
    for hand_idx in 0..tokens.len() {
        for action in [
            Action::CastMinion {
                hand_idx: hand_idx as u8,
                sq: 2,
                region: Region::Surface,
            },
            Action::CastMinionWithCaster {
                hand_idx,
                caster_id: wizard,
                sq: 2,
                region: Region::Surface,
            },
        ] {
            assert!(
                apply_action_with::<false, _>(
                    &mut state,
                    0,
                    action,
                    &sorcery_engine::effects::NoopRegistry,
                    &mut Vec::new()
                )
                .is_err()
            );
        }
    }
    assert_eq!(state.players[0].hand, before);
    for name in ["Bruin", "Skeleton"] {
        let id = summon_token_at(&mut state, name, 0, 2, Region::Surface).unwrap();
        sorcery_engine::effects::deal_damage_to_unit_id(&mut state, id, 10);
        sorcery_engine::engine::check_state_based(&mut state);
        assert!(state.unit_index(id).is_none());
        assert!(!state.players[0].cemetery.contains(&card(name)));
    }
}

#[test]
fn spellcasters_offer_and_resolve_only_permitted_minion_elements() {
    use sorcery_engine::StaticScriptRegistry;

    let registry = StaticScriptRegistry::build();
    let spells = [
        "Cloud Spirit",
        "Field Laborers",
        "Wild Fanatic",
        "Serava Townsfolk",
    ];
    let all = [true; 4];
    for (name, allowed) in [
        ("Apprentice Wizard", all),
        ("Fenvale Muse", all),
        ("Hauntless Head", all),
        ("Morgana le Fay", all),
        ("The Faerie Queene", all),
        ("Wicked Witch", all),
        ("Lava Salamander", [false, false, true, false]),
        ("Algor Omphalos", [false, true, false, true]),
        ("Char Omphalos", [true, false, true, false]),
        ("Dank Omphalos", [true, false, false, true]),
        ("Torrid Omphalos", [false, true, true, false]),
        ("Bosk Troll", [false; 4]),
    ] {
        let (mut base, wizard) = realm();
        base.artifacts.clear();
        for (sq, site) in ["Valley", "Valley", "Spire", "Spire", "Bonfire", "Pond"]
            .iter()
            .enumerate()
        {
            base.sites[sq] = Some(Site::played(card(site), 0, sq as u8));
        }
        base.gain_mana(0, 10);
        let caster = if card(name).def().card_type == sorcery_engine::cards::CardType::Artifact {
            let id = base.alloc_id();
            base.artifacts.push(Artifact {
                id,
                card: card(name),
                owner: 0,
                controller: 0,
                sq: 1,
                region: Region::Surface,
                carried_by: None,
                tapped: false,
                facing: 0,
            });
            id
        } else if name == "Apprentice Wizard" {
            wizard
        } else {
            summon_token_at(&mut base, name, 0, 1, Region::Surface).unwrap()
        };
        for (spell, legal) in spells.into_iter().zip(allowed) {
            let mut state = base.clone();
            state.players[0].hand[0] = card(spell);
            let action = cast(caster, 1);
            let offers = expand_actions_with(&state, 0, &registry);
            assert!(offers.contains(&cast(wizard, 1)), "control for {spell}");
            assert_eq!(offers.contains(&action), legal, "{name} casting {spell}");
            let before = state.available_mana(0);
            let result = state.apply(Player::P0, action);
            if legal {
                result.unwrap();
                assert!(state.players[0].hand.is_empty());
                assert!(state.available_mana(0) < before);
                assert!(
                    state
                        .units
                        .iter()
                        .any(|u| u.card == card(spell) && u.sq == 1)
                );
            } else {
                assert_eq!(
                    result,
                    Err(sorcery_engine::game::ActionError::RuleViolation("illegal minion caster")),
                    "{name} casting {spell}"
                );
                assert_eq!(state.players[0].hand, [card(spell)]);
                assert_eq!(state.available_mana(0), before);
            }
        }
    }
}
