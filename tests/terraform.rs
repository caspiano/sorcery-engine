use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Element, card_by_name};
use sorcery_engine::ecs::observation::{Observation, observe_for_policy};
use sorcery_engine::effects::{NoopRegistry, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn setup(player: u8) -> GameState {
    let deck = || DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        player,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), player, sq as u8));
    }
    let caster = state.players[usize::from(player)].avatar_unit_id;
    let slot = state.unit_index(caster).unwrap();
    state.units[slot].sq = 7;
    state.players[usize::from(player)]
        .hand
        .push(card("Terraform"));
    state
}

fn cast(state: &GameState, player: u8) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[usize::from(player)].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    }
}

fn apply(state: &mut GameState, player: u8, action: Action) -> Result<Vec<TraceHit>, &'static str> {
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, &NoopRegistry, &mut trace)?;
    Ok(trace)
}

fn view(state: &GameState, player: u8) -> Observation {
    observe_for_policy(state, player.try_into().unwrap(), &NoopRegistry)
}

#[test]
fn terraform_replaces_each_controllers_sites_with_hidden_atlas_traps() {
    let worlds = ["Volcanic Eruption", "Combusting Busts"].map(|trap| {
        let mut state = setup(0);
        state.sites[7] = Some(Site::played(card("Steppe"), 1, 7));
        let mut old = Site::played(card("Sulfur Vents"), 0, 12);
        old.controller = 1;
        state.sites[12] = Some(old);
        state.sites[17] = None;
        state.players[0].atlas.push(card(trap));
        state.players[1]
            .atlas
            .extend([card("Deep Snow"), card("Spire")]);
        let resident =
            summon_token_at(&mut state, "Bosk Troll", 0, 12, Region::Surface).unwrap();
        let spell = cast(&state, 0);
        assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&spell));
        let Action::CastMagic {
            hand_idx,
            caster_id,
            ..
        } = spell
        else {
            unreachable!()
        };
        assert!(
            apply(
                &mut state,
                0,
                Action::CastMagic {
                    hand_idx,
                    caster_id,
                    target_sq: Some(2),
                    target_unit: None,
                }
            )
            .is_err()
        );
        assert_eq!(state.players[0].hand.as_slice(), [card("Terraform")]);

        let trace = apply(&mut state, 0, spell).unwrap();
        assert!(
            !trace
                .iter()
                .any(|hit| hit.card == card(trap) || hit.card == card("Deep Snow"))
        );
        assert_eq!(state.sites[2].unwrap().face_down, Some(card(trap)));
        assert_eq!(state.sites[2].unwrap().card, card("Wasteland"));
        assert_eq!(state.sites[7].unwrap().card, card("Spire"));
        assert_eq!(state.sites[12].unwrap().face_down, Some(card("Deep Snow")));
        assert_eq!(state.sites[12].unwrap().owner, 1);
        assert!(state.sites[17].is_none());
        assert_eq!(state.units[state.unit_index(resident).unwrap()].sq, 12);
        assert_eq!(
            state.players[0].banished.as_slice(),
            [card("Valley"), card("Sulfur Vents")]
        );
        assert_eq!(state.players[1].banished.as_slice(), [card("Steppe")]);
        assert!(state.players.iter().all(|player| player.atlas.is_empty()));
        assert_eq!(state.players[0].cemetery.as_slice(), [card("Terraform")]);
        let observer = view(&state, 1);
        assert_eq!(observer.sites[2].unwrap().known_trap, None);
        assert!(observer.sites[2].unwrap().face_down);
        observer
    });
    assert_eq!(worlds[0], worlds[1]);
}

#[test]
fn terraform_waits_for_each_genesis_and_stops_the_column_on_deckout() {
    let mut state = setup(0);
    for sq in [2, 7, 12] {
        state.sites[sq] = Some(Site::played(card("Steppe"), 1, sq as u8));
    }
    state.players[1].atlas.extend([
        card("Spire"),
        card("Wizard's Den"),
        card("Valley of Delight"),
    ]);
    let spell = cast(&state, 0);
    apply(&mut state, 0, spell).unwrap();
    assert_eq!(state.sites[2].unwrap().card, card("Valley of Delight"));
    assert_eq!(state.sites[7].unwrap().card, card("Steppe"));
    assert_eq!(state.action_player(), 1);
    let affinity = Action::ChooseSiteAffinity {
        sq: 2,
        element: Element::Air,
    };
    assert!(apply(&mut state, 0, affinity).is_err());
    assert!(state.players[0].cemetery.is_empty());
    let mut terminal = state.clone();
    apply(&mut terminal, 1, affinity).unwrap();
    assert_eq!(terminal.winner, Some(0));
    assert_eq!(terminal.sites[7].unwrap().card, card("Wizard's Den"));
    assert_eq!(terminal.sites[12].unwrap().card, card("Steppe"));
    assert_eq!(terminal.players[1].atlas.as_slice(), [card("Spire")]);
    assert_eq!(terminal.players[0].cemetery.as_slice(), [card("Terraform")]);
    assert!(!terminal.has_pending_response());

    state.players[1].spellbook.push(card("Zap!"));
    apply(&mut state, 1, affinity).unwrap();
    assert_eq!(state.sites[2].unwrap().chosen_affinity, Some(Element::Air));
    assert_eq!(state.sites[12].unwrap().card, card("Spire"));
    assert_eq!(state.players[1].hand.as_slice(), [card("Zap!")]);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Terraform")]);
    assert!(!state.has_pending_response());
}

#[test]
fn terraform_follows_the_second_seats_column_and_lets_the_mirror_owner_choose() {
    let mut state = setup(1);
    state.sites[17] = Some(Site::played(card("Valley"), 0, 17));
    state.sites[16] = Some(Site::played(card("Spike Trap"), 0, 16));
    state.players[0].atlas.push(card("Mirror Realm"));
    state.players[1]
        .atlas
        .extend([card("Edge of the World"), card("Spire")]);
    let spell = cast(&state, 1);
    apply(&mut state, 1, spell).unwrap();
    assert_eq!(state.action_player(), 0);
    assert_eq!(state.sites[12].unwrap().card, card("Valley"));
    assert_eq!(state.sites[17].unwrap().card, card("Valley"));
    let choose = Action::ChooseSquare { sq: Some(16) };
    assert!(view(&state, 0).visible_choices.contains(&choose));
    assert!(view(&state, 1).visible_choices.is_empty());
    assert!(apply(&mut state, 1, choose).is_err());
    assert!(apply(&mut state, 0, Action::ChooseSquare { sq: Some(2) }).is_err());
    apply(&mut state, 0, choose).unwrap();

    let mirror = state.sites[17].unwrap();
    assert_eq!(mirror.card, card("Valley"));
    assert_eq!(mirror.physical_card(), card("Mirror Realm"));
    assert!(mirror.face_down.is_none());
    assert_eq!(state.sites[12].unwrap().card, card("Spire"));
    assert_eq!(state.sites[7].unwrap().card, card("Valley"));
    assert_eq!(
        state.players[1].atlas.as_slice(),
        [card("Edge of the World")]
    );
    assert_eq!(state.players[1].cemetery.as_slice(), [card("Terraform")]);
}

#[test]
fn terraform_resumes_the_column_after_trappers_rest_finishes_a_volley() {
    let mut state = setup(0);
    let mut eruption = Site::played(card("Volcanic Eruption"), 1, 3);
    eruption.card = eruption.face_down.take().unwrap();
    state.sites[3] = Some(eruption);
    state.players[0]
        .atlas
        .extend([card("Pond"), card("Trapper's Rest")]);
    let spell = cast(&state, 0);
    apply(&mut state, 0, spell).unwrap();
    assert_eq!(state.sites[2].unwrap().card, card("Trapper's Rest"));
    assert_eq!(state.sites[7].unwrap().card, card("Valley"));
    let spring = Action::SpringTrap {
        sq: 3,
        target_sq: None,
        target_unit: None,
    };
    assert!(view(&state, 0).visible_choices.contains(&spring));
    apply(&mut state, 0, spring).unwrap();
    for direction in [
        CardinalDirection::East,
        CardinalDirection::West,
        CardinalDirection::North,
    ] {
        assert_eq!(state.sites[7].unwrap().card, card("Valley"));
        assert!(state.players[0].cemetery.is_empty());
        apply(
            &mut state,
            0,
            Action::ChooseTrapProjectile {
                direction,
                region: Region::Underground,
            },
        )
        .unwrap();
    }
    assert_eq!(state.sites[7].unwrap().card, card("Pond"));
    assert_eq!(state.sites[3].unwrap().controller, 1);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Terraform")]);
    assert!(!state.has_pending_response());
}
