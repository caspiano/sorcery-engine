//! A catalogue-wide transaction check. A constrained card with no offer on this
//! board still needs its specific registered scenario.
use sorcery_engine::{
    actions::expand_actions_with,
    cards::{CardId, CardType, Keywords, card_by_name},
    effects::{conjure_artifact_for, summon_token_at},
    engine::{Action, DeckSpec, apply_action_with, create_game_in_format},
    generated_cards::CARDS,
    grid::Region,
    state::{GameFormat, Phase, Site},
};
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::session::{Choice, Session, SubmitError};

fn check_projection(session: &Session, name: &str, failures: &mut Vec<String>) {
    let state = session.state();
    for seat in [0u8, 1] {
        let viewer = seat.try_into().unwrap();
        let view = session.observe(viewer);
        let eligible = match state.phase {
            Phase::Over => false,
            Phase::Mulligan => !state.players[seat as usize].kept_hand,
            _ => state.action_player() == seat,
        };
        assert_eq!(session.decision(viewer).is_some(), eligible, "{name} seat {seat}");
        assert_eq!(view.viewer, viewer, "{name}");
        assert_eq!(view.hand, state.players[seat as usize].hand, "{name} seat {seat}");
        for (public, player) in view.players.iter().zip(&state.players) {
            assert_eq!(public.hand_count, player.hand.len(), "{name}");
            assert_eq!(public.atlas_count, player.atlas.len(), "{name}");
            assert_eq!(public.spellbook_count, player.spellbook.len(), "{name}");
        }
        if !eligible {
            assert!(view.visible_choices.is_empty() && view.stolen_choices.is_empty(), "{name}");
            continue;
        }
        let request = session.decision(viewer).unwrap();
        let missing = session.unrepresented_actions(&request).unwrap();
        if !missing.is_empty() || !request.is_supported() {
            failures.push(format!(
                "{name} viewer {viewer:?}: {} missing, first {:?}",
                missing.len(), missing.first()
            ));
        }
    }
}

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

#[test]
fn catalog_transactions() {
    let registry = StaticScriptRegistry::build();
    let deck = || DeckSpec {
        avatar: card("Elementalist"),
        atlas: vec![card("Valley"); 10],
        spellbook: vec![card("Zap!"); 10],
        collection: vec![],
    };
    let mut failures = Vec::new();
    for (index, def) in CARDS.iter().enumerate() {
        let id = CardId(def.id);
        assert_eq!(def.id as usize, index);
        assert_eq!(card_by_name(def.name), Some(id), "{}", def.name);
        let mut own = deck();
        if def.card_type == CardType::Avatar {
            own.avatar = id;
        }
        let mut s = create_game_in_format([own, deck()], 17, 0, GameFormat::Constructed);
        s.phase = Phase::Main;
        s.turn = 3;
        s.players[0].hand.clear();
        s.gain_mana(0, 30);
        for (sq, slot) in s.sites.iter_mut().enumerate() {
            if sq == 1 || sq == 2 || sq == 6 {
                continue;
            }
            let name = ["Pond", "Observatory", "Active Volcano", "Valley"][sq % 4];
            *slot = Some(Site::played(card(name), u8::from(sq == 19), sq as u8));
        }
        let avatar = s.unit_index(s.players[0].avatar_unit_id).unwrap();
        assert_eq!(
            s.units[avatar].card,
            if def.card_type == CardType::Avatar {
                id
            } else {
                card("Elementalist")
            }
        );
        s.units[avatar].sq = 0;
        s.units[avatar].tapped = false;
        let kind = match def.card_type {
            CardType::Avatar => "avatar",
            CardType::Minion if def.is_token => {
                let uid = summon_token_at(&mut s, def.name, 0, 0, Region::Surface).unwrap();
                let u = &s.units[s.unit_index(uid).unwrap()];
                assert_eq!(u.card, id);
                assert_eq!(
                    s.unit_attack(u),
                    i16::from(def.attack.unwrap_or(0)),
                    "{}",
                    def.name
                );
                if def.name == "Spirit" {
                    let kw = s.unit_keywords(u);
                    assert!(kw.has(Keywords::AIRBORNE) && kw.has(Keywords::VOIDWALK));
                }
                "token"
            }
            CardType::Artifact if def.is_token => {
                conjure_artifact_for(&mut s, def.name, 0, 0, Region::Surface, None);
                assert!(s.artifacts.iter().any(|a| a.card == id));
                "token"
            }
            _ => {
                summon_token_at(&mut s, "Skeleton", 0, 0, Region::Surface).unwrap();
                summon_token_at(&mut s, "Foot Soldier", 1, 5, Region::Surface).unwrap();
                conjure_artifact_for(&mut s, "Treasure", 1, 5, Region::Surface, None);
                s.players[0].hand.push(id);
                "hand"
            }
        };
        let actions = expand_actions_with(&s, 0, &registry);
        assert_eq!(
            actions,
            expand_actions_with(&s, 0, &registry),
            "{}",
            def.name
        );
        assert!(!actions.is_empty(), "{}", def.name);
        let host = Session::from_study_state(s.clone());
        check_projection(&host, def.name, &mut failures);
        // The hand of the other seat is private in this initial board.
        // Change its identity without changing the number or kind of backs.
        for seat in [0u8, 1] {
            let project = |hidden| {
                let mut twin = s.clone();
                twin.players[usize::from(1 - seat)].hand.push(card(hidden));
                Session::from_study_state(twin).observe(seat.try_into().unwrap())
            };
            assert_eq!(project("Zap!"), project("Arc Lightning"), "{} seat {seat}", def.name);
        }
        let mut count = 0;
        for action in actions.into_iter().filter(|&a| {
            matches!(a, Action::AvatarPlaySite { hand_idx: 0, .. })
                || sorcery_engine::engine::offered_spell(&s, 0, a) == Some(id)
        }) {
            let mut branch = s.clone();
            if let Err(e) =
                apply_action_with::<false, _>(&mut branch, 0, action, &registry, &mut Vec::new())
            {
                failures.push(format!("{} {action:?}: {e}", def.name));
                continue;
            }
            let mut host = Session::from_study_state(s.clone());
            let viewer = 0u8.try_into().unwrap();
            let decision = host.decision(viewer).unwrap();
            let Some(index) = decision.observation().visible_choices.iter().position(|a| *a == action)
            else {
                failures.push(format!("{} absent from hosted choices: {action:?}", def.name));
                continue;
            };
            let choice = Choice::Visible(index);
            let opponent = 1u8.try_into().unwrap();
            assert_eq!(host.submit(opponent, &decision, choice), Err(SubmitError::WrongViewer));
            host.submit(viewer, &decision, choice).unwrap();
            assert_eq!(host.submit(viewer, &decision, choice), Err(SubmitError::Stale));
            #[cfg(feature = "ecs-replay")]
            {
                use sorcery_engine::ecs::snapshot::capture;
                assert_eq!(capture(&branch), capture(host.state()), "{} {action:?}", def.name);
            }
            check_projection(&host, def.name, &mut failures);
            count += 1;
        }
        println!("catalogue\t{}\t{kind}\t{count}", def.name);
    }
    assert!(
        failures.is_empty(),
        "{} rejected offers: {:?}",
        failures.len(),
        &failures[..failures.len().min(10)]
    );
}

#[test]
fn cards_without_rules_text_supply_printed_stats_or_resources() {
    let names = include_str!("base-cards.txt");
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 10],
        spellbook: vec![card("Zap!"); 10],
        collection: vec![],
    };
    let base = create_game_in_format([deck(), deck()], 17, 0, GameFormat::Constructed);
    for name in names.lines() {
        let def = card(name).def();
        let mut s = base.clone();
        s.phase = Phase::Main;
        s.sites.fill(None);
        let id = CardId(def.id);
        match def.card_type {
            CardType::Minion => {
                s.sites[7] = Some(Site::played(card("Valley"), 0, 7));
                let uid = summon_token_at(&mut s, def.name, 0, 7, Region::Surface).unwrap();
                let u = &s.units[s.unit_index(uid).unwrap()];
                assert_eq!(u.card, id);
                assert_eq!(
                    s.effective_stats(u),
                    (
                        i16::from(def.attack.unwrap()),
                        i16::from(def.defence.unwrap())
                    ),
                    "{}",
                    def.name
                );
            }
            CardType::Site => {
                s.sites[7] = Some(Site::played(id, 0, 7));
                assert_eq!(s.source_mana(0), 1, "{}", def.name);
                assert_eq!(s.source_mana(1), 0);
                assert_eq!(s.thresholds_of(0), def.thresholds, "{}", def.name);
                assert_eq!(s.thresholds_of(1), Default::default());
            }
            _ => panic!("{} needs an explicit rules scenario", def.name),
        }
    }
}
