use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::engine::SearchPick;

fn hand(state: &mut GameState, seat: u8, name: &str) {
    state.players[usize::from(seat)].hand = vec![card(name)];
}

// The unit must fit before payment. Ownership, terrain and a summoning
// restriction can each make a location illegal independently of the others.
#[test]
fn minion_placements_match_the_controlled_surface_and_permitted_depths() {
    for seat in [0, 1] {
        for name in ["Bosk Troll", "Cave Trolls", "Coral-Reef Kelpie"] {
            let mut state = realm(seat);
            hand(&mut state, seat, name);
            state.sites[6] = Some(Site::played(card("Gnome Hollows"), seat, 6));
            state.sites[8] = None;
            for sq in [9u8, 11] {
                state.sites[usize::from(sq)].as_mut().unwrap().controller = 1 - seat;
            }
            let before = state.available_mana(seat);
            let actions = offers(&state, seat);
            for sq in 0..20 {
                for region in [
                    Region::Surface,
                    Region::Underground,
                    Region::Underwater,
                    Region::Void,
                ] {
                    let water = sq % 4 == 3;
                    let legal = !matches!(sq, 8 | 9 | 11)
                        && !(sq == 6 && card(name).def().attack.unwrap() >= 3)
                        && (region == Region::Surface
                            || region == Region::Underground && !water && name == "Cave Trolls"
                            || region == Region::Underwater
                                && water
                                && name == "Coral-Reef Kelpie");
                    let cast = Action::CastMinion {
                        hand_idx: 0,
                        sq,
                        region,
                    };
                    assert_eq!(actions.contains(&cast), legal, "{name} at {sq} {region:?}");
                    let mut branch = state.clone();
                    assert_eq!(
                        branch.apply(Player::try_from(seat).unwrap(), cast).is_ok(),
                        legal,
                        "{name} at {sq} {region:?}"
                    );
                    if legal {
                        assert!(
                            branch
                                .units
                                .iter()
                                .any(|u| u.card == card(name) && u.sq == sq && u.region == region)
                        );
                        assert_eq!(
                            branch.available_mana(seat),
                            before - u16::from(card(name).def().cost.unwrap())
                        );
                        assert!(branch.players[usize::from(seat)].hand.is_empty());
                    } else {
                        assert_eq!(branch.available_mana(seat), before);
                        assert_eq!(branch.players[usize::from(seat)].hand, [card(name)]);
                    }
                }
            }
        }
    }
}

#[test]
fn ordinary_auras_cover_each_complete_two_by_two_area_including_voids() {
    for seat in [0, 1] {
        let mut state = realm(seat);
        for sq in [4, 6, 7, 11, 12, 18, 19] {
            state.sites[sq] = None;
        }
        hand(&mut state, seat, "Entangle Terrain");
        let actions = offers(&state, seat);
        for anchor_sq in 0..20 {
            let cast = Action::CastAura {
                hand_idx: 0,
                anchor_sq,
            };
            let fits = anchor_sq % 5 != 4 && anchor_sq / 5 != 3;
            assert_eq!(actions.contains(&cast), fits, "{anchor_sq}");
            let mut branch = state.clone();
            assert_eq!(branch.apply(Player::try_from(seat).unwrap(), cast).is_ok(), fits);
            if fits {
                let mask = [0, 1, 5, 6]
                    .iter()
                    .fold(0u32, |mask, &offset| mask | (1 << (anchor_sq + offset)));
                assert_eq!(branch.auras.len(), 1);
                assert_eq!(branch.auras[0].sq_mask, mask);
                assert_eq!(branch.auras[0].controller, seat);
            }
        }
    }
}

// A card with a target, a spell without a target, and an ally who targets
// later have different declaration boundaries (Casting Magics).
#[test]
fn magic_declaration_requires_only_targets_named_by_the_spell() {
    for seat in [0, 1] {
        let mut state = realm(seat);
        let caster_id = state.players[usize::from(seat)].avatar_unit_id;
        let here = unit(&state, caster_id).sq;
        let other = put(&mut state, "Bosk Troll", 1 - seat, here + 1);
        put(&mut state, "Bosk Troll", seat, here);
        let cast = |target_unit: Option<u16>| Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: target_unit.map(|_| here + 1),
            target_unit,
        };
        for name in ["Overpower", "Joust!"] {
            let mut branch = state.clone();
            hand(&mut branch, seat, name);
            refused(&branch, seat, cast(Some(other)));
            play(&mut branch, cast(None));
            assert!(branch.has_pending_response());
        }
        hand(&mut state, seat, "Arc Lightning");
        refused(&state, seat, cast(None));
        let before = state.available_mana(seat);
        play(&mut state, cast(Some(other)));
        assert_eq!(state.available_mana(seat), before - 4);
        assert!(state.unit_index(other).is_none());
        assert_eq!(
            state.players[usize::from(seat)].cemetery.as_slice(),
            [card("Arc Lightning")]
        );
    }
}

fn untargeted(caster_id: u16) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    }
}

// Casting Magics and Target. Only a spell that says "target" can bind its
// recipient at declaration. A cast trigger can change the available choices.
#[test]
fn the_ring_resolves_before_an_untargeted_power_spells_recipient_is_chosen() {
    use sorcery_engine::effects::conjure_artifact_for;
    for (name, bonus) in [
        ("Overpower", 2),
        ("Gigantism", 6),
        ("Invigorate", 3),
        ("Gift of the Wolf", 2),
    ] {
        let mut state = realm(0);
        let caster_id = state.players[0].avatar_unit_id;
        conjure_artifact_for(
            &mut state,
            "Ring of Morrigan",
            0,
            2,
            Region::Surface,
            Some(caster_id),
        );
        let doomed = put(&mut state, "Foot Soldier", 0, 6);
        let survivor = put(&mut state, "Bosk Troll", 0, 7);
        hand(&mut state, 0, name);
        let casts: Vec<_> = offers(&state, 0)
            .into_iter()
            .filter(|a| matches!(a, Action::CastMagic { .. }))
            .collect();
        assert_eq!(casts, [untargeted(caster_id)], "{name}");
        let before = state.unit_attack(unit(&state, survivor));
        play(&mut state, untargeted(caster_id));
        play(
            &mut state,
            Action::ChooseTarget {
                target_id: Some(doomed),
            },
        );
        assert!(state.unit_index(doomed).is_none());
        assert!(!offers(&state, 0).contains(&Action::ChooseUnit { unit_id: doomed }));
        assert!(!state.players[0].cemetery.contains(&card(name)));
        play(&mut state, Action::ChooseUnit { unit_id: survivor });
        assert_eq!(state.unit_attack(unit(&state, survivor)), before + bonus);
        assert!(state.players[0].cemetery.contains(&card(name)));
    }
}

// The Book wards the chosen minion whether the cast and choice can be
// combined or a Ring interrupts between payment and the choice.
#[test]
fn the_book_wards_the_same_chosen_minion_with_and_without_an_interrupt() {
    use sorcery_engine::effects::conjure_artifact_for;
    for interrupted in [false, true] {
        for (name, ally, redeemed, can_ward) in [
            ("Gift of the Wolf", "Foot Soldier", false, true),
            ("Necropotence", "Skeleton", true, true),
            ("Necropotence", "Skeleton", false, false),
        ] {
            let mut state = realm(0);
            let caster_id = state.players[0].avatar_unit_id;
            for artifact in ["Book of Blessings", "Ring of Morrigan"] {
                if interrupted || artifact == "Book of Blessings" {
                    conjure_artifact_for(
                        &mut state,
                        artifact,
                        0,
                        2,
                        Region::Surface,
                        Some(caster_id),
                    );
                }
            }
            let chosen = put(&mut state, ally, 0, 6);
            let other = put(&mut state, ally, 0, 7);
            if redeemed {
                // An ordinary Undead cannot receive a Ward (Codex, Ward).
                put(&mut state, "Saint of Redemption", 0, 15);
            }
            let before = state.unit_attack(unit(&state, chosen));
            hand(&mut state, 0, name);
            let shortcut = Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: Some(chosen),
            };
            if interrupted {
                refused(&state, 0, shortcut);
                play(&mut state, untargeted(caster_id));
                play(&mut state, Action::ChooseTarget { target_id: None });
                assert!(!unit(&state, chosen).ward);
                play(&mut state, Action::ChooseUnit { unit_id: chosen });
            } else {
                assert!(!offers(&state, 0).contains(&untargeted(caster_id)));
                play(&mut state, shortcut);
            }
            assert!(state.unit_attack(unit(&state, chosen)) > before);
            assert_eq!(unit(&state, chosen).ward, can_ward, "{name}, interrupted={interrupted}");
            assert!(!unit(&state, other).ward);
        }
    }
}

#[test]
fn a_deferred_ally_can_act_at_each_occupied_site_from_either_hand_encoding() {
    use sorcery_engine::ecs::observation::{observe, observe_for_policy};
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::engine::{CastSource, CastTarget};
    for slot in [0, 256] {
        let mut state = realm(0);
        let caster_id = state.players[0].avatar_unit_id;
        conjure_artifact_for(
            &mut state,
            "Ring of Morrigan",
            0,
            2,
            Region::Surface,
            Some(caster_id),
        );
        let giant = put(&mut state, "Mountain Giant", 0, 6);
        state.players[0].hand = vec![card("Valley"); slot];
        state.players[0].hand.push(card("Consecrate"));
        let cast = if slot == 0 {
            untargeted(caster_id)
        } else {
            Action::CastSpell {
                source: CastSource::Hand(slot),
                caster_id,
                target: CastTarget::Magic {
                    target_sq: None,
                    target_unit: None,
                },
            }
        };
        play(&mut state, cast);
        play(&mut state, Action::ChooseTarget { target_id: None });
        let player = 0.try_into().unwrap();
        let recorded = observe(&state, player, &*REGISTRY);
        let live = observe_for_policy(&state, player, &*REGISTRY);
        let occupied = [6, 7, 11, 12];
        for sq in occupied {
            let action = Action::ChooseEntityAt {
                entity_id: giant,
                at: surface(sq),
            };
            assert!(live.visible_choices.contains(&action));
            assert!(recorded.visible_choices.contains(&action));
            #[cfg(feature = "serde")]
            for step in [cast, action] {
                let encoded = serde_json::to_value(step).unwrap();
                assert_eq!(serde_json::from_value::<Action>(encoded).unwrap(), step);
            }
            let mut branch = state.clone();
            play(&mut branch, action);
            for at in occupied {
                assert_eq!(branch.sites[at as usize].unwrap().ward, at == sq);
            }
        }
    }
}

// Codex, Copy. Orb of Ba'al Berith copies the paid spell. Each instance
// chooses on resolution and only the original leaves a physical card.
#[test]
fn the_orb_and_original_choose_allies_independently_and_only_once_per_unit() {
    use sorcery_engine::effects::conjure_artifact_for;
    for controller in [0, 1] {
        let mut state = realm(0);
        let caster = state.players[0].avatar_unit_id;
        let giant = put(&mut state, "Mountain Giant", 0, 6);
        let troll = put(&mut state, "Bosk Troll", 0, 5);
        conjure_artifact_for(
            &mut state,
            "Orb of Ba'al Berith",
            controller,
            3,
            Region::Surface,
            None,
        );
        hand(&mut state, 0, "Gigantism");
        let before = state.available_mana(0);
        play(&mut state, untargeted(caster));
        for id in [giant, troll] {
            assert!(state.players[0].cemetery.is_empty());
            let choices = offers(&state, 0);
            assert_eq!(choices.len(), 3, "{choices:?}");
            for ally in [caster, giant, troll] {
                assert!(choices.contains(&Action::ChooseUnit { unit_id: ally }));
            }
            play(&mut state, Action::ChooseUnit { unit_id: id });
            assert_eq!(unit(&state, id).temp_power, 6);
        }
        assert_eq!(state.players[0].cemetery.as_slice(), [card("Gigantism")]);
        assert_eq!(state.available_mana(0), before - 4);
        assert!(state.players.iter().all(|p| p.banished.is_empty()));
        // The Orb is spent for the turn. A quiet cast needs no second choice.
        hand(&mut state, 0, "Gigantism");
        let casts: Vec<_> = offers(&state, 0)
            .into_iter()
            .filter(|a| matches!(a, Action::CastMagic { .. }))
            .collect();
        assert_eq!(casts.len(), 3, "{casts:?}");
    }
}

// "An Evil ally strikes its site." Megamoeba is a Monster. Its first
// step leaves it occupying both its original and destination sites.
#[test]
fn desecrate_can_strike_either_site_occupied_by_megamoeba() {
    use sorcery_engine::effects::conjure_artifact_for;
    for interrupted in [false, true] {
        let mut state = realm(0);
        let caster = state.players[0].avatar_unit_id;
        let amoeba = put(&mut state, "Megamoeba", 0, 6);
        play(&mut state, Action::MoveUnit { unit_id: amoeba, dest: surface(7) });
        if interrupted {
            conjure_artifact_for(
                &mut state,
                "Ring of Morrigan",
                0,
                2,
                Region::Surface,
                Some(caster),
            );
        }
        hand(&mut state, 0, "Desecrate");
        let occupied = [6, 7];
        for sq in occupied {
            state.sites[sq].as_mut().unwrap().ward = true;
        }
        for sq in occupied {
            let mut branch = state.clone();
            if interrupted {
                play(&mut branch, untargeted(caster));
                play(&mut branch, Action::ChooseTarget { target_id: None });
                play(
                    &mut branch,
                    Action::ChooseEntityAt { entity_id: amoeba, at: surface(sq as u8) },
                );
            } else {
                play(
                    &mut branch,
                    Action::CastMagic {
                        hand_idx: 0,
                        caster_id: caster,
                        target_sq: Some(sq as u8),
                        target_unit: Some(amoeba),
                    },
                );
            }
            for at in occupied {
                assert_eq!(branch.sites[at].unwrap().ward, at != sq);
            }
        }
    }
}

// A spell with no targets may be cast without any allied minions. The
// independent "Draw a spell" instruction still has a spell to draw.
#[test]
fn an_allied_minion_choice_is_not_required_to_cast_a_cantrip() {
    for name in ["Gift of the Wolf", "Gift of the Serpent", "Power of Flight"] {
        let mut state = realm(0);
        let caster_id = state.players[0].avatar_unit_id;
        hand(&mut state, 0, name);
        state.players[0].spellbook.push(card("Zap!"));
        play(&mut state, untargeted(caster_id));
        assert_eq!(state.players[0].hand, [card("Zap!")], "{name}");
        assert_eq!(state.players[0].cemetery.as_slice(), [card(name)]);
    }
}

// Mad Dash explicitly draws a card first. Knowing which card was drawn can
// change which ally the player wants to move.
#[test]
fn mad_dash_chooses_the_ally_after_the_draw() {
    use sorcery_engine::engine::DeckChoice;
    let mut state = realm(0);
    let id = put(&mut state, "Foot Soldier", 0, 6);
    let caster_id = state.players[0].avatar_unit_id;
    hand(&mut state, 0, "Mad Dash");
    let range = state.movement_range(unit(&state, id));
    play(&mut state, untargeted(caster_id));
    play(&mut state, Action::DeclareDrawSplit { sites: 0 });
    play(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    assert_eq!(state.players[0].hand.len(), 1);
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.movement_range(unit(&state, id)), range);
    play(&mut state, Action::ChooseUnit { unit_id: id });
    assert_eq!(state.movement_range(unit(&state, id)), range + 1);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Mad Dash")]);
}

#[test]
fn spellcaster_timing_mana_and_threshold_are_checked_before_payment() {
    for seat in [0, 1] {
        let mut state = realm(seat);
        let caster = put(&mut state, "Adept Illusionist", seat, 6);
        let enemy = put(&mut state, "Bosk Troll", 1 - seat, 7);
        hand(&mut state, seat, "Arc Lightning");
        let cast = |caster_id| Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(7),
            target_unit: Some(enemy),
        };
        let mut pending = state.clone();
        play(&mut pending, Action::activate(caster, Activation::Search));
        assert!(pending.has_pending_response());
        assert!(!offers(&pending, seat).contains(&Action::ChooseFoundCard {
            card: Some(SearchPick::Hand(0))
        }));
        refused(&pending, seat, cast(caster));
        let mut start = state.clone();
        start.phase = Phase::Start;
        refused(&start, seat, cast(caster));
        refused(&state, 1 - seat, cast(caster));
        let mut silenced = state.clone();
        unit_mut(&mut silenced, caster).silenced = true;
        refused(&silenced, seat, cast(caster));
        for air in 0..=3 {
            for mana in 0..=5 {
                let mut branch = state.clone();
                for (sq, site) in branch.sites.iter_mut().enumerate() {
                    *site = Some(Site::played(
                        card(if sq < air { "Spire" } else { "Valley" }),
                        seat,
                        sq as u8,
                    ));
                }
                assert!(branch.pay_mana(seat, (branch.available_mana(seat) - mana) as u8));
                if air < 2 || mana < 4 {
                    refused(&branch, seat, cast(caster));
                } else {
                    play(&mut branch, cast(caster));
                    assert_eq!(branch.available_mana(seat), mana - 4);
                    assert!(branch.unit_index(enemy).is_none());
                }
            }
        }
    }
}

// Can't be Modified only applies in the realm. Ordinary minion discounts at
// the destination, bearer discounts and caster taxes all apply before entry.
#[test]
fn the_price_of_monks_can_change_before_they_are_in_play() {
    use sorcery_engine::effects::conjure_artifact_for;
    for flags in 0..8u8 {
        let mut state = realm(0);
        let caster = state.players[0].avatar_unit_id;
        let hamlet = flags & 1 != 0;
        let stone = flags & 2 != 0;
        let bells = flags & 4 != 0;
        if hamlet {
            state.sites[6] = Some(Site::played(card("Hamlet"), 0, 6));
        }
        if stone {
            conjure_artifact_for(
                &mut state,
                "Philosopher's Stone",
                0,
                2,
                Region::Surface,
                Some(caster),
            );
        }
        if bells {
            conjure_artifact_for(&mut state, "Maddening Bells", 1, 3, Region::Surface, None);
        }
        hand(&mut state, 0, "Monks of Kobalsa");
        let price = 4 + 2 * u16::from(bells) - u16::from(hamlet) - u16::from(stone);
        let cast = Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        };
        let spend = state.available_mana(0) - price + 1;
        assert!(state.pay_mana(0, spend.try_into().unwrap()));
        refused(&state, 0, cast);
        state.gain_mana(0, 1);
        play(&mut state, cast);
        assert_eq!(state.available_mana(0), 0);
        assert!(
            state
                .units
                .iter()
                .any(|u| u.card == card("Monks of Kobalsa"))
        );
    }
}

#[test]
fn deathspeakers_zero_price_also_waives_a_nearby_bells_tax() {
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::engine::{CastSource, CastTarget};
    for on_door in [false, true] {
        let mut state = realm(0);
        let caster_id = state.players[0].avatar_unit_id;
        let avatar = unit_mut(&mut state, caster_id);
        avatar.card = card("Deathspeaker");
        if on_door {
            avatar.deaths_door = true;
            avatar.door_turn = 4;
            avatar.life = 0;
        }
        conjure_artifact_for(&mut state, "Maddening Bells", 1, 3, Region::Surface, None);
        state.players[1].cemetery.push(card("Bosk Troll"));
        let action = Action::CastSpell {
            source: CastSource::BanishForCopy { owner: 1, index: 0 },
            caster_id,
            target: CastTarget::minion(surface(6)),
        };
        let total = state.available_mana(0);
        assert!(state.pay_mana(0, total.try_into().unwrap()));
        if !on_door {
            let price = card("Bosk Troll").def().cost.unwrap() + 2;
            state.gain_mana(0, price - 1);
            refused(&state, 0, action);
            state.gain_mana(0, 1);
        }
        play(&mut state, action);
        assert_eq!(state.available_mana(0), 0);
        assert!(state.players[1].cemetery.is_empty());
        assert_eq!(state.players[1].banished.as_slice(), &[card("Bosk Troll")]);
    }
}

// The only spell is on either side of the old eight-bit slot boundary.
// Check the card that actually leaves the hand, including X and targeted casts.
#[test]
fn a_spell_at_any_hand_offset_can_be_cast_without_substituting_another_card() {
    let mut missing = Vec::new();
    for spell in [
        "Bosk Troll",
        "Flood",
        "Ruby Core",
        "Zap!",
        "Assorted Animals",
        "Windblast",
    ] {
        for slot in [0, 255, 256, 257] {
            let mut state = realm(0);
            put(&mut state, "Foot Soldier", 1, 3);
            state.players[0].hand = vec![card("Valley"); 258];
            state.players[0].hand[slot] = card(spell);
            let playable = offers(&state, 0).into_iter().any(|action| {
                let mut branch = state.clone();
                branch.apply(Player::P0, action).is_ok()
                    && branch.players[0].hand.len() == 257
                    && branch.players[0].hand.iter().all(|&c| c == card("Valley"))
            });
            if !playable {
                missing.push((spell, slot));
            }
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
}

// Casting Spells and Hand. The same card and caster require the same choices
// wherever the spell sits in the hand. Exercise both public encodings, including
// X, targeting, orientation, optional costs and alternate placements.
#[test]
fn moving_a_spell_in_hand_preserves_every_declaration_detail() {
    use sorcery_engine::cards::CardType;
    use sorcery_engine::engine::{CastSource, CastTarget, offered_spell};

    let mut state = realm(0);
    put(&mut state, "Foot Soldier", 1, 3);
    let avatar = state.players[0].avatar_unit_id;
    unit_mut(&mut state, avatar).tapped = true;
    state.players[0].hand = vec![card("Valley"); 257];
    let mut rejected = std::collections::BTreeMap::new();
    let mut declarations = |spell, slot: usize| {
        state.players[0].hand[slot] = spell;
        let mut choices = Vec::new();
        for action in offers(&state, 0) {
            if offered_spell(&state, 0, action) != Some(spell) {
                continue;
            }
            use Action::*;
            let choice = match action {
                CastMinion { sq, region, .. } => (avatar, CastTarget::minion(Loc { sq, region })),
                CastMinionWithCaster {
                    caster_id,
                    sq,
                    region,
                    ..
                } => (caster_id, CastTarget::minion(Loc { sq, region })),
                CastArtifact { sq, region, .. } => {
                    (avatar, CastTarget::Artifact(Loc { sq, region }))
                }
                CastCarriedArtifact { unit_id, .. } => {
                    (avatar, CastTarget::CarriedArtifact { unit_id })
                }
                CastFacingArtifact { sq, direction, .. } => {
                    (avatar, CastTarget::FacingArtifact { sq, direction })
                }
                CastAura { anchor_sq, .. } => (avatar, CastTarget::Aura { anchor_sq }),
                CastBorderAura { border, .. } => (avatar, CastTarget::BorderAura(border)),
                CastMagic {
                    caster_id,
                    target_sq,
                    target_unit,
                    ..
                } => (
                    caster_id,
                    CastTarget::Magic {
                        target_sq,
                        target_unit,
                    },
                ),
                CastMagicWithX { caster_id, x, .. } => (caster_id, CastTarget::MagicWithX { x }),
                CastSpell {
                    source: CastSource::Hand(index),
                    caster_id,
                    target,
                } => {
                    assert_eq!(index, slot);
                    (caster_id, target)
                }
                _ => panic!("unexpected source for {}: {action:?}", spell.def().name),
            };
            if let Err(error) = state.clone().apply(Player::P0, action) {
                rejected
                    .entry((spell.def().name, slot))
                    .or_insert((action, error));
            }
            choices.push(choice);
        }
        state.players[0].hand[slot] = card("Valley");
        choices
    };

    let mut differences = Vec::new();
    let mut exercised = Vec::new();
    for def in sorcery_engine::generated_cards::CARDS {
        if def.is_token || matches!(def.card_type, CardType::Site | CardType::Avatar) {
            continue;
        }
        let spell = CardId(def.id);
        let compact = declarations(spell, 255);
        let mut wide = declarations(spell, 256);
        if !compact.is_empty() && !exercised.contains(&def.card_type) {
            exercised.push(def.card_type);
        }
        for choice in compact {
            if let Some(i) = wide.iter().position(|&other| other == choice) {
                wide.swap_remove(i);
            } else {
                differences.push((def.name, "lost", choice));
                break;
            }
        }
        if let Some(&extra) = wide.first() {
            differences.push((def.name, "gained", extra));
        }
    }
    assert_eq!(exercised.len(), 4);
    assert!(rejected.is_empty(), "{rejected:#?}");
    assert!(differences.is_empty(), "{differences:?}");
}
