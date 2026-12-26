use self::core::ops::{
    AvatarAction, AvatarActivation, AvatarCastMode, Burst, Grid, MapBonus, MarkedReward,
    PlunderRule, RandomEvent, Resurrection, RiftAction, SpecialAction, SummonModifier, TrapRule,
};
use super::*;

pub(super) fn project(
    t: &mut Vec<Term>,
    c: &Card,
    key: &str,
    binding: &str,
    source: Option<&Bound>,
) -> Option<bool> {
    use unit_core::rule;
    match binding {
        "avatar_action" => avatar_action(t, rule(c, key, core::AVATAR_ACTION)?),
        "avatar_activation" => avatar_activation(t, rule(c, key, core::AVATAR_ACTIVATION)?),
        "avatar_cast_mode" => avatar_cast(t, rule(c, key, core::AVATAR_CAST_MODE)?),
        "avatar_site_action" => site_action(
            t,
            core::site_action(c)
                .or_else(|| matches!(source, Some(Bound::TapSite)).then_some(true))?,
        ),
        "marked_cast_policy" => {
            let Some(Bound::MarkedCast(squares, discount)) = source else {
                return None;
            };
            marked_cast(t, key, *squares, *discount);
        }
        "map_bonus" => {
            let MapBonus::MarkedDocuments { distinct, movement } = rule(c, key, core::MAP_BONUS)?;
            if distinct {
                t.extend([
                    read(Controller, R::Spellbook, Observe).when("deck construction and marked Treasure Maps"),
                    write(Controller, R::Abilities, Grant).when("differently marked maps count as distinct card names for deck construction"),
                ]);
            }
            t.extend([
                read(Bearer, R::Equipment, Observe).when("carried Treasure Maps"),
                write(Bearer, R::Movement, Add)
                    .n(movement)
                    .until(Lifetime::Continuous)
                    .branch(Branch::PerItem)
                    .when("per carried map while its controller has this enabled avatar"),
            ]);
        }
        "marked_reward" => {
            let MarkedReward::BanishAtMarkForTreasure {
                count,
                exclude_center,
            } = rule(c, key, core::MARKED_REWARD)?;
            t.extend([
                choice(Owner).when(if exclude_center {
                    "mark a square outside center column before setup"
                } else {
                    "mark a square before setup"
                }),
                write(Source, R::Location, Set)
                    .until(Lifetime::Permanent)
                    .when("record marked square before setup"),
                read(Source, R::Location, Present)
                    .when("map at marked square relative to its owner"),
                transfer(Source, R::Realm, R::Banished, 1),
                write(Each, R::Existence, Create)
                    .at(Scope::Here)
                    .n(count)
                    .when("conjure Treasure artifact tokens"),
            ]);
        }
        "rift_action" => rift(t, rule(c, key, core::RIFT_ACTION)?),
        "special_action" => special(t, key, rule(c, key, core::SPECIAL_ACTION)?),
        "random_event" => random_event(t, rule(c, key, core::RANDOM_EVENT)?),
        "plunder_rule" => plunder(t, key, rule(c, key, core::PLUNDER_RULE)?),
        "resurrection" => resurrection(t, rule(c, key, core::RESURRECTION)?),
        "summon_modifier" => summon_modifier(t, key, rule(c, key, core::SUMMON_MODIFIER)?),
        "ward_benefit" => ward(
            t,
            layers::contributions(c).find_map(|(_, rule)| {
                if let layers::Rule::Ward(benefit) = rule {
                    Some(benefit)
                } else {
                    None
                }
            })?,
        ),
        "trap_rule" => trap(t, rule(c, key, core::TRAP_RULE)?),
        "burst" => burst(t, key, rule(c, key, core::BURST)?),
        _ => return None,
    }
    Some(true)
}

fn reach(diagonal: bool) -> Scope {
    if diagonal {
        Scope::Nearby
    } else {
        Scope::Adjacent
    }
}

fn mana(amount: impl Into<i32>) -> [Term; 2] {
    let amount = amount.into();
    [
        read(Controller, R::Mana, AtLeast).n(amount),
        write(Controller, R::Mana, Spend).n(amount),
    ]
}

fn direct_tap(role: Role) -> [Term; 3] {
    [
        read(role, R::Tapped, Absent),
        read(role, R::Disabled, Absent),
        write(role, R::Tapped, Set),
    ]
}

fn avatar_action(t: &mut Vec<Term>, rule: AvatarAction) {
    match rule {
        AvatarAction::FlyFromAirSite {
            once_per_turn,
            diagonal,
        } => {
            if once_per_turn {
                t.extend([
                    read(Source, R::Activation, Absent).when("own turn"),
                    write(Source, R::Activation, Set).until(Lifetime::Turn),
                ]);
            }
            t.extend([
                read(Location, R::Site, Present)
                    .at(Scope::Here)
                    .when("Air site"),
                read(Source, R::Region, Present).when("surface"),
                read(Source, R::Disabled, Absent),
                read(Selected, R::Location, Present)
                    .at(Scope::Here)
                    .when("unit on surface with avatar"),
                read(Location, R::Site, Present)
                    .at(reach(diagonal))
                    .when("other non-Rubble site"),
                choice(Controller).at(reach(diagonal)),
                write(Selected, R::Location, Replace).at(reach(diagonal)),
                emit(Selected, E::Move),
            ]);
        }
        AvatarAction::TapRandomDamageByAirCast {
            exclude_self,
            diagonal,
        } => {
            t.extend(direct_tap(Source));
            t.push(choice(Controller).at(reach(diagonal)));
            random(t);
            t.extend([
                read(Controller, R::Threshold, Observe)
                    .when("sum of printed Air thresholds on spells cast this turn"),
                read(Selected, R::Location, Present)
                    .at(Scope::AtDestination)
                    .when(if exclude_self {
                        "other units in selected location"
                    } else {
                        "units in selected location"
                    }),
                emit(Selected, E::Damage)
                    .at(Scope::AtDestination)
                    .range(0, None)
                    .branch(Branch::Success)
                    .when("one random eligible target; amount equals sum of Air cast this turn"),
                write(Selected, R::Damage, Add)
                    .range(0, None)
                    .branch(Branch::Success),
            ]);
        }
    }
}

fn avatar_activation(t: &mut Vec<Term>, rule: AvatarActivation) {
    match rule {
        AvatarActivation::TapDraw { spells } => {
            t.extend(direct_tap(Source));
            t.extend(draw(Controller, spells.into()));
        }
        AvatarActivation::SummonHere { mana: cost, once, token } => {
            if once {
                t.push(read(Source, R::Activation, Absent).when("own turn"));
            }
            t.extend(mana(cost));
            if once {
                t.push(write(Source, R::Activation, Set).until(Lifetime::Turn));
            }
            t.extend(summon(Each).map(|term| term.at(Scope::Here).when(format!("{} token", token.name()))));
        }
        AvatarActivation::WardNewMinion { mana: cost } => {
            t.extend([
                read(Selected, R::Type, Present)
                    .when("non-avatar that entered this turn without printed Evil"),
                read(Selected, R::Ward, Absent),
                choice(Controller).branch(Branch::Optional),
            ]);
            t.extend(mana(cost).map(|term| term.branch(Branch::Optional)));
            t.push(
                write(Selected, R::Ward, Set)
                    .branch(Branch::Success)
                    .when("that new minion"),
            );
        }
        AvatarActivation::StepTowardClosestEvil { may_brand_enemy } => {
            t.extend([
                read(Source, R::Activation, Absent).when("once on own turn"),
                choice(Controller),
                write(Source, R::Activation, Set).until(Lifetime::Turn),
                avatar_interaction(),
                read(Each, R::Type, Present).when("minions treated as Evil by this controller"),
            ]);
            t.extend(movement(Source).map(|term| {
                term.branch(Branch::Alternative)
                    .when("one legal surface step toward closest Evil minion")
            }));
            if may_brand_enemy {
                t.push(
                    write(Enemy, R::Keyword, Grant)
                        .branch(Branch::Alternative)
                        .until(Lifetime::Turn)
                        .when("choose enemy treated as Evil only by this controller"),
                );
            }
        }
    }
}

fn avatar_cast(t: &mut Vec<Term>, rule: AvatarCastMode) {
    match rule {
        AvatarCastMode::HandMagicAsSpirit { power_per_cost } => {
            t.extend([
                read(Controller, R::Hand, Present).when("Magic card"),
                read(Selected, R::CastCost, Observe).when("printed cost or chosen X"),
                read(Location, R::Control, Observe).when("eligible allied site"),
                read(Controller, R::Mana, Observe)
                    .when("ordinary mana quote with applicable modifiers"),
                read(Controller, R::Threshold, Observe)
                    .when("ordinary threshold for selected Magic"),
                choice(Controller),
                write(Controller, R::Mana, Spend)
                    .range(0, None)
                    .when("cast Magic as a minion"),
                emit(Selected, E::Cast),
                transfer(Controller, R::Hand, R::Realm, 1).branch(Branch::Success),
                write(Selected, R::Form, Replace).when("Spirit minion rather than Magic effect"),
                write(Selected, R::Power, Replace)
                    .when(format!("printed cost or X times {power_per_cost}")),
            ]);
            t.extend(summon(Selected).map(|term| term.branch(Branch::Success)));
        }
        AvatarCastMode::BanishCemeteryMagicCopyOne { offerings } => t.extend([
            read(Controller, R::Cemetery, AtLeast)
                .n(offerings)
                .when("Magic spell occurrences"),
            choice(Controller).n(offerings).branch(Branch::Optional),
            read(Controller, R::Mana, Observe).when("cemetery access surcharge"),
            write(Controller, R::Mana, Spend)
                .range(0, None)
                .when("cemetery access surcharge"),
            transfer(Controller, R::Cemetery, R::Banished, offerings.into())
                .branch(Branch::Success),
            choice(Controller).when("choose one eligible copied Magic and a caster"),
            emit(Selected, E::Cast)
                .branch(Branch::Success)
                .when("nonphysical copy of one banished offering"),
        ]),
    }
}

pub(crate) fn site_action(t: &mut Vec<Term>, draw_atlas: bool) {
    t.extend(direct_tap(Source));
    let branch = if draw_atlas {
        Branch::Alternative
    } else {
        Branch::Always
    };
    t.extend(
        [
            read(Controller, R::Hand, Present).when("site"),
            choice(Controller).when("site and legal destination"),
            transfer(Controller, R::Hand, R::Realm, 1),
            emit(Location, E::SitePlay),
            emit(Location, E::Genesis).branch(Branch::Success),
        ]
        .map(|term| term.branch(branch)),
    );
    if draw_atlas {
        t.extend(
            [
                transfer(Controller, R::Atlas, R::Hand, 1),
                Term::new(Controller, Op::Hidden),
                emit(Controller, E::Draw).n(1),
            ]
            .map(|term| {
                term.branch(Branch::Alternative)
                    .when("draw from atlas instead")
            }),
        );
    }
}

fn marked_cast(t: &mut Vec<Term>, key: &str, squares: u8, discount: u8) {
    if key.starts_with("Setup/") {
        random(t);
        t.push(
            write(Controller, R::Location, Set)
                .n(squares)
                .at(Scope::Realm)
                .until(Lifetime::Permanent)
                .when("mark distinct uniformly sampled squares before opening play"),
        );
    } else {
        t.extend([
            read(Source, R::Activation, Absent).when("own turn"),
            read(Controller, R::Location, Present)
                .when("destination one of controller's marked squares"),
            read(Controller, R::Hand, Present).when("eligible minion card"),
            write(Selected, R::Location, Grant)
                .at(Scope::AtDestination)
                .when("extra cast destination"),
            write(Selected, R::CastCost, Add)
                .n(-i32::from(discount))
                .when("discount for this marked cast"),
            write(Source, R::Activation, Set)
                .until(Lifetime::Turn)
                .branch(Branch::Success),
        ]);
    }
}

fn rift(t: &mut Vec<Term>, rule: RiftAction) {
    let RiftAction::SplitAndDamageNearRubble {
        earth,
        fire,
        mana: cost,
        damage: n,
    } = rule;
    t.extend([
        read(Controller, R::Threshold, AtLeast)
            .n(earth)
            .when("Earth"),
        read(Controller, R::Threshold, AtLeast).n(fire).when("Fire"),
        choice(Controller).when("legal partial row or column shift"),
    ]);
    t.extend(mana(cost));
    t.extend([
        avatar_interaction(),
        write(Location, R::Location, Replace)
            .branch(Branch::PerItem)
            .when("shift sites in chosen line"),
        write(Each, R::Location, Replace)
            .branch(Branch::PerItem)
            .when("eligible occupants travel with shifted sites"),
        write(Location, R::Site, Create)
            .at(Scope::AtDestination)
            .when("create Rubble in vacated square"),
    ]);
    t.extend(damage(Each, n.into()).map(|term| {
        term.at(Scope::Nearby)
            .when("non-avatar units overlapping surface near new Rubble")
    }));
}

fn special(t: &mut Vec<Term>, key: &str, rule: SpecialAction) {
    match rule {
        SpecialAction::BanishFromCemeteryForStealthAndDisableImmunity { mana: cost } => {
            t.push(read(Controller, R::Cemetery, Present).when("source card"));
            t.extend(mana(cost));
            t.extend([
                transfer(Controller, R::Cemetery, R::Banished, 1),
                choice(Controller),
                write(Ally, R::Stealth, Set).when("eligible allied minion"),
                write(Ally, R::Disabled, Prevent)
                    .until(Lifetime::Permanent)
                    .when("grant cannot be disabled"),
            ]);
        }
        SpecialAction::TransformMortalOrBearFromHand { water, untap } => {
            t.extend([
                read(Controller, R::Threshold, AtLeast)
                    .n(water)
                    .when("Water"),
                read(Controller, R::Hand, Present).when("source card"),
                read(Ally, R::Type, Present).when("Mortal or Bear"),
                read(Ally, R::CastCost, Observe).when("compare printed costs"),
                choice(Controller),
                write(Controller, R::Mana, Spend)
                    .range(0, None)
                    .when("positive difference in printed cost"),
                write(Controller, R::Hand, Remove)
                    .n(1)
                    .when("consume source card"),
                write(Ally, R::Form, Replace).when("transform to offered form"),
                emit(Ally, E::Transform),
            ]);
            if untap {
                t.push(write(Ally, R::Tapped, Clear).when("transformed unit eligible to untap"));
            }
        }
        SpecialAction::PickupAdjacentEnemies { disable, .. } if key == "Static/0" => {
            if disable {
                t.push(
                    write(Enemy, R::Disabled, Set)
                        .until(Lifetime::Continuous)
                        .when("while attached to source"),
                );
            }
        }
        SpecialAction::PickupAdjacentEnemies { weaker_only, .. } => {
            if weaker_only {
                t.extend([
                    read(Source, R::Power, Observe),
                    read(Enemy, R::Power, Observe)
                        .at(Scope::Adjacent)
                        .when("strictly weaker minion"),
                ]);
            }
            t.extend([
                choice(Controller).at(Scope::Adjacent),
                write(Source, R::Equipment, Grant).when("carry chosen enemy minion"),
                write(Enemy, R::Location, Replace)
                    .at(Scope::Here)
                    .when("attach chosen minion at carrier's location"),
            ]);
        }
        SpecialAction::Fight { defer_death, .. } if key == "Cast/1" => {
            if defer_death {
                t.push(
                    write(Ally, R::Existence, Prevent)
                        .when("defer lethal damage consequences until all scheduled fights finish")
                        .layer(Layer::Replacement)
                        .until(Lifetime::Delayed),
                );
            }
        }
        SpecialAction::Fight { each_nearby, .. } => {
            let area = if each_nearby {
                Scope::Nearby
            } else {
                Scope::Adjacent
            };
            t.push(choice(Controller).when("choose allied fighter"));
            if !each_nearby {
                select(t, Enemy);
            }
            let branch = if each_nearby {
                Branch::PerItem
            } else {
                Branch::Always
            };
            t.extend(
                [
                    read(Ally, R::Power, Observe),
                    read(Enemy, R::Power, Observe),
                    emit(Ally, E::Strike).when("ally receives enemy counterstrike"),
                    emit(Enemy, E::Strike).when("enemy receives allied strike"),
                ]
                .map(|term| term.at(area).branch(branch)),
            );
        }
        SpecialAction::CastMinionsToThisVoid { grant_voidwalk } => {
            t.extend([
                read(Source, R::Region, Present).when("source in void"),
                write(Ally, R::Location, Grant)
                    .at(Scope::Here)
                    .when("permission to cast minions to this void"),
            ]);
            if grant_voidwalk {
                t.push(
                    write(Ally, R::Keyword, Grant)
                        .when("Voidwalk for minions cast here until leaving void")
                        .until(Lifetime::Continuous),
                );
            }
        }
        SpecialAction::MayUnburrowOnEnemyEntry { allied_site } => {
            t.extend([
                listen(Enemy, E::Entry)
                    .at(Scope::Nearby)
                    .when("enemy enters surface"),
                read(Source, R::Region, Present).when("underground"),
                read(Location, R::Site, Present)
                    .at(Scope::Nearby)
                    .when(if allied_site { "allied site" } else { "site" }),
                choice(Controller).branch(Branch::Optional),
                write(Source, R::Location, Replace)
                    .at(Scope::AtDestination)
                    .branch(Branch::Optional),
                write(Source, R::Region, Replace)
                    .branch(Branch::Optional)
                    .when("unburrow to surface"),
                emit(Source, E::Move)
                    .at(Scope::AlongPath)
                    .when("follow shortest legal underground path"),
                emit(Source, E::Entry).branch(Branch::OnArrival),
            ]);
        }
    }
}

fn random_event(t: &mut Vec<Term>, rule: RandomEvent) {
    match rule {
        RandomEvent::BearerExtraRolls { extra } => t.extend([
            listen(Controller, E::Random)
                .when("bearer's controller would determine random outcome"),
            write(Controller, R::Random, Add)
                .n(extra)
                .layer(Layer::Replacement),
            choice(Controller).when("choose among generated outcomes"),
        ]),
        RandomEvent::StartTeleport { include_void } => {
            random(t);
            t.extend([
                write(Source, R::Location, Replace).when(if include_void {
                    "random site or void"
                } else {
                    "random site"
                }),
                write(Source, R::Region, Replace).when("surface of site or void as selected"),
                emit(Source, E::Move),
                emit(Source, E::Entry).branch(Branch::OnArrival),
            ]);
        }
        RandomEvent::TapOtherHereD20 {
            minimum,
            draw: count,
        } => {
            t.extend([
                write(Each, R::Abilities, Grant)
                    .at(Scope::Here)
                    .when("other units gain fishing ability"),
                choice(Controller).when("activate using eligible unit at source"),
            ]);
            t.extend(direct_tap(Selected).map(|term| term.at(Scope::Here)));
            random(t);
            t.push(
                read(Controller, R::Random, AtLeast)
                    .range(minimum.into(), Some(20))
                    .when("d20 check"),
            );
            t.push(
                transfer(Source, R::Realm, R::Banished, 1)
                    .branch(Branch::Success)
                    .when("source occurrence remains present for successful roll"),
            );
            t.extend(draw(Controller, count as i32).map(|term| term.branch(Branch::Success)));
        }
        RandomEvent::DeathDiscard { opponent } => {
            let player = if opponent { Opponent } else { Controller };
            random(t);
            t.extend([
                transfer(player, R::Hand, R::Cemetery, 1)
                    .when("random occurrence if hand nonempty"),
                emit(player, E::Discard).branch(Branch::Success),
            ]);
        }
        RandomEvent::EndDiscardNearbyAvatars { include_self } => {
            t.extend([
                read(Each, R::Type, Present)
                    .at(Scope::Nearby)
                    .when(if include_self {
                        "avatars"
                    } else {
                        "other avatars"
                    }),
                Term::new(Each, Op::Rng).branch(Branch::PerItem),
                transfer(Each, R::Hand, R::Cemetery, 1)
                    .at(Scope::Nearby)
                    .branch(Branch::PerItem)
                    .when("random card from each eligible avatar controller"),
                emit(Each, E::Discard)
                    .branch(Branch::PerItem)
                    .branch(Branch::Success),
            ]);
        }
        RandomEvent::DamageUnitAtLocation { amount } => {
            t.push(choice(Controller).when("legal target location"));
            random(t);
            t.extend(damage(Selected, amount.into()).map(|term| {
                term.at(Scope::AtDestination)
                    .when("one random unit at chosen location")
            }));
        }
        RandomEvent::StartMutation {
            airborne,
            ranged,
            lethal,
            power,
        } => {
            random(t);
            for (enabled, keyword) in [
                (airborne, "Airborne"),
                (ranged, "Ranged"),
                (lethal, "Lethal"),
            ] {
                if enabled {
                    t.push(
                        write(Source, R::Keyword, Grant)
                            .when(keyword)
                            .branch(Branch::Alternative)
                            .until(Lifetime::Turn)
                            .layer(Layer::Ability),
                    );
                }
            }
            if power != 0 {
                t.push(
                    write(Source, R::Power, Add)
                        .n(power)
                        .branch(Branch::Alternative)
                        .until(Lifetime::Turn)
                        .layer(Layer::Power),
                );
            }
        }
    }
}

fn plunder(t: &mut Vec<Term>, key: &str, rule: PlunderRule) {
    let (spells, when, event) = match rule {
        PlunderRule::OnAttack { spells } => (spells, "when source attacks unit or site", E::Attack),
        PlunderRule::OnEnemyAttackKill { spells } => {
            (spells, "when source attacks and kills enemy", E::Death)
        }
    };
    if key.ends_with("/0") {
        t.extend([
            listen(if event == E::Attack { Source } else { Enemy }, event).when(when),
            transfer(Opponent, R::Spellbook, R::Cemetery, spells as i32)
                .at(Scope::Top)
                .range(0, Some(spells as i32))
                .when("defending player's top spells"),
        ]);
    } else {
        t.extend([
            read(Opponent, R::Cemetery, Observe).when("track specific plundered occurrences"),
            write(Controller, R::Abilities, Grant)
                .range(0, Some(spells as i32))
                .until(Lifetime::Turn)
                .when("permission to cast each discarded occurrence once this turn"),
            write(Controller, R::Threshold, Prevent)
                .until(Lifetime::Turn)
                .when("ignore threshold only for those casts"),
            emit(Selected, E::Cast)
                .branch(Branch::Optional)
                .branch(Branch::PerItem)
                .when("later action may cast an eligible plundered spell"),
        ]);
    }
}

fn resurrection(t: &mut Vec<Term>, rule: Resurrection) {
    match rule {
        Resurrection::RandomDeadMinion {
            banish_if_no_location,
        } => {
            t.extend([
                read(Each, R::Cemetery, Observe).when("dead minions from either cemetery"),
                read(Controller, R::Mana, Observe).when("possible cemetery access surcharge"),
                write(Controller, R::Mana, Spend)
                    .range(0, None)
                    .when("pay cemetery access surcharge if required"),
            ]);
            random(t);
            t.push(
                read(Selected, R::Location, Observe)
                    .when("evaluate legal entry squares and regions for sampled card"),
            );
            if banish_if_no_location {
                t.push(
                    transfer(Owner, R::Cemetery, R::Banished, 1)
                        .branch(Branch::Alternative)
                        .when("sampled minion has no legal entry location"),
                );
            }
            t.extend([
                choice(Controller).when("choose legal destination"),
                transfer(Owner, R::Cemetery, R::Realm, 1).branch(Branch::Success),
                write(Selected, R::Control, Set)
                    .when("caster controls sampled minion, owner retained")
                    .branch(Branch::Success),
            ]);
            t.extend(summon(Selected).map(|term| term.branch(Branch::Success)));
        }
        Resurrection::EachMaySummonHere { nonactive_first } => {
            t.extend([
                read(Each, R::Cemetery, Observe)
                    .when("eligible dead minions in effective cemetery"),
                choice(Each)
                    .when(if nonactive_first {
                        "nonactive player chooses first"
                    } else {
                        "active player chooses first"
                    })
                    .branch(Branch::Optional),
                transfer(Each, R::Cemetery, R::Realm, 1)
                    .at(Scope::Here)
                    .branch(Branch::Optional)
                    .branch(Branch::PerItem),
                write(Each, R::Control, Set)
                    .at(Scope::Here)
                    .when("each player controls their chosen entrant")
                    .branch(Branch::Success),
            ]);
            t.extend(summon(Each).map(|term| {
                term.at(Scope::Here)
                    .branch(Branch::Optional)
                    .branch(Branch::PerItem)
            }));
        }
        Resurrection::MayReturnHereOnSitePlay { element } => {
            t.extend([
                listen(Controller, E::SitePlay),
                read(Location, R::Threshold, Observe)
                    .when(format!("played site matches element mask {element:#06b}")),
                read(Controller, R::Cemetery, Present).when("source card"),
                choice(Controller)
                    .at(Scope::AtDestination)
                    .branch(Branch::Optional),
                transfer(Controller, R::Cemetery, R::Realm, 1)
                    .at(Scope::AtDestination)
                    .branch(Branch::Optional),
            ]);
            t.extend(
                summon(Source).map(|term| term.at(Scope::AtDestination).branch(Branch::Success)),
            );
        }
    }
}

fn summon_modifier(t: &mut Vec<Term>, key: &str, rule: SummonModifier) {
    match rule {
        SummonModifier::Surcharge { rarity, mana } => t.extend([
            read(Each, R::Type, Present).when(format!("{rarity:?} minion")),
            write(Each, R::CastCost, Add)
                .n(mana)
                .until(Lifetime::SourcePresent)
                .when("additional amount on eligible summons while site active"),
            write(Each, R::Mana, Spend)
                .n(mana)
                .when("additional amount on eligible summons while site active"),
        ]),
        SummonModifier::BanishUnlessHandCast { diagonal } => t.extend([
            listen(Each, E::Replacement)
                .at(reach(diagonal))
                .when("minion would enter without being cast from hand"),
            write(Each, R::Existence, Prevent)
                .at(reach(diagonal))
                .layer(Layer::Replacement)
                .when("replace summon with banishment"),
            write(Each, R::Banished, Create)
                .at(reach(diagonal))
                .layer(Layer::Replacement)
                .when("incoming physical occurrence goes to banished"),
        ]),
        SummonModifier::UndergroundAmbush { safe, .. } if key == "Summon/0" => {
            t.push(write(Source, R::Region, Replace).when("arrive underground where legal"));
            if safe {
                t.push(
                    write(Source, R::Existence, Prevent)
                        .when("safe burrowing protects from suffocation while underground")
                        .layer(Layer::Replacement)
                        .until(Lifetime::Continuous),
                );
            }
        }
        SummonModifier::UndergroundAmbush { enemy_only, .. } => {
            let role = if enemy_only { Enemy } else { Each };
            t.extend([
                listen(role, E::Entry)
                    .at(Scope::Here)
                    .when("unit moves on surface directly above source"),
                read(Source, R::Region, Present).when("safely burrowed underground"),
                write(Source, R::Region, Replace).when("unburrow to surface"),
                emit(Source, E::Move).when("mummy surfaces before fighting"),
                emit(role, E::Strike)
                    .branch(Branch::OnArrival)
                    .when("source strikes entrant in resulting fight"),
                emit(Source, E::Strike)
                    .branch(Branch::OnArrival)
                    .when("entrant strikes source in resulting fight"),
            ]);
        }
    }
}

fn ward(t: &mut Vec<Term>, benefit: layers::ops::WardBenefit) {
    use layers::ops::WardBenefit::*;
    match benefit {
        RealmPower(power) => t.extend([
            read(Each, R::Ward, Present)
                .at(Scope::Realm)
                .when("unit or site"),
            write(Source, R::Power, Add)
                .n(power)
                .branch(Branch::PerItem)
                .until(Lifetime::Continuous)
                .layer(Layer::Power)
                .when("one adjustment per Warded unit or site"),
        ]),
        AirborneAndPower(power) => t.extend([
            read(Source, R::Ward, Present),
            write(Source, R::Power, Add)
                .n(power)
                .until(Lifetime::Continuous)
                .layer(Layer::Power)
                .when("while Warded"),
            write(Source, R::Keyword, Grant)
                .until(Lifetime::Continuous)
                .layer(Layer::Ability)
                .when("Airborne while Warded"),
        ]),
    }
}

fn trap(t: &mut Vec<Term>, rule: TrapRule) {
    let cost = match rule {
        TrapRule::RollBoulderFromCollection { mana }
        | TrapRule::DestroyAdjacentMinion { mana, .. }
        | TrapRule::TapMinionsAtAdjacentSite { mana, .. } => mana,
    };
    trap_access(t, cost);
    match rule {
        TrapRule::RollBoulderFromCollection { .. } => {
            t.extend([
                read(Controller, R::Collection, Present)
                    .when("Rolling Boulder when format requires collection copy"),
                read(Controller, R::Mana, Observe).when("collection access surcharge"),
                write(Controller, R::Mana, Spend)
                    .range(0, None)
                    .when("collection access surcharge when rolling"),
                choice(Controller).when("direction and region of rolling boulder"),
                transfer(Controller, R::Collection, R::Realm, 1)
                    .branch(Branch::Success)
                    .when("non-Limited format and boulder successfully conjured"),
                write(Each, R::Existence, Create)
                    .at(Scope::Here)
                    .branch(Branch::Success)
                    .when("Rolling Boulder artifact"),
                write(Each, R::Location, Replace)
                    .at(Scope::AlongPath)
                    .when("boulder moves until obstructed or returns to origin"),
                emit(Each, E::Damage)
                    .range(0, None)
                    .at(Scope::AlongPath)
                    .branch(Branch::PerItem)
                    .when("units overlapping visited squares, including origin, in region"),
                write(Each, R::Damage, Add)
                    .range(0, None)
                    .at(Scope::AlongPath)
                    .branch(Branch::Success),
                emit(Each, E::Death)
                    .at(Scope::AlongPath)
                    .branch(Branch::Success),
            ]);
        }
        TrapRule::DestroyAdjacentMinion {
            disabled, immobile, ..
        } => {
            select(t, Selected);
            if disabled {
                t.push(
                    read(Selected, R::Disabled, Present)
                        .at(Scope::Nearby)
                        .branch(Branch::Alternative),
                );
            }
            if immobile {
                t.push(
                    read(Selected, R::Keyword, Present)
                        .at(Scope::Nearby)
                        .branch(Branch::Alternative)
                        .when("Immobile"),
                );
            }
            t.extend([
                read(Selected, R::Ward, Observe).when("enemy target"),
                write(Selected, R::Ward, Clear)
                    .branch(Branch::Alternative)
                    .when("Ward blocks destruction"),
                write(Selected, R::Existence, Remove)
                    .branch(Branch::Success)
                    .when("eligible minion at trap or adjacent"),
                emit(Selected, E::Death).branch(Branch::Success),
            ]);
        }
        TrapRule::TapMinionsAtAdjacentSite { skip_untap, .. } => {
            t.extend([
                choice(Controller)
                    .at(Scope::Nearby)
                    .when("own trap site or orthogonally adjacent site"),
                write(Each, R::Tapped, Set)
                    .at(Scope::AtDestination)
                    .when("non-avatar nonvoid occupants of chosen site"),
            ]);
            if skip_untap {
                t.push(
                    write(Each, R::SkipUntap, Set)
                        .at(Scope::AtDestination)
                        .until(Lifetime::NextUntap)
                        .when("non-avatar nonvoid occupants of chosen site"),
                );
            }
        }
    }
}

fn burst(t: &mut Vec<Term>, key: &str, rule: Burst) {
    use Burst::*;
    match rule {
        SacrificeSiteOnEntry { grid } => {
            t.extend([
                read(Location, R::Site, Present)
                    .at(Scope::Here)
                    .when("controlled non-Rubble site"),
                emit(Location, E::Sacrifice).at(Scope::Here),
                write(Location, R::Site, Replace)
                    .at(Scope::Here)
                    .when("replace sacrificed site with Rubble"),
            ]);
            grid_damage(t, grid, "other units in origin's region; paid sacrifice");
            t.push(
                transfer(Owner, R::Realm, R::Cemetery, 1)
                    .branch(Branch::Delayed)
                    .when("sacrificed site settled after damage"),
            );
        }
        StartDamageOthers { grid } => grid_damage(t, grid, "other units in origin's region"),
        DiscardSiteForBlast { .. } if key == "Cast/0" => t.extend([
            choice(Controller).when("additional cast cost"),
            read(Controller, R::Hand, Present).when("site occurrence"),
            transfer(Controller, R::Hand, R::Cemetery, 1).when("discard site to pay cost"),
        ]),
        DiscardSiteForBlast { grid, destroy } => {
            select(t, Location);
            t.extend([
                read(Location, R::Ward, Observe).when("targeted site"),
                write(Location, R::Ward, Clear)
                    .branch(Branch::Alternative)
                    .when("enemy Ward blocks spell"),
            ]);
            if destroy {
                t.extend([
                    write(Location, R::Site, Remove).branch(Branch::Success),
                    emit(Location, E::Destroy).branch(Branch::Success),
                ]);
            }
            grid_damage(
                t,
                grid,
                "units above or below affected sites around target after eligible Ward check",
            );
        }
    }
}

pub(super) fn grid_damage(t: &mut Vec<Term>, grid: Grid, qualifier: &str) {
    for (lateral, forward, amount) in grid.cells() {
        let scope = match (lateral.unsigned_abs(), forward.unsigned_abs()) {
            (0, 0) => Scope::AtDestination,
            (0, 1) | (1, 0) => Scope::Adjacent,
            (1, 1) => Scope::Nearby,
            _ => Scope::Unspecified,
        };
        t.extend(damage(Each, amount.into()).map(|mut term| {
            term.damage_cell = Some(DamageCell::Centred { lateral, forward });
            term.at(scope).branch(Branch::PerItem).when(qualifier)
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_flight_relocates_without_dispatching_site_entry_hooks() {
        let mut terms = vec![];
        avatar_action(
            &mut terms,
            AvatarAction::FlyFromAirSite {
                once_per_turn: true,
                diagonal: false,
            },
        );
        assert!(terms.iter().any(|term| term.op == Op::Emit(E::Move)));
        assert!(!terms.iter().any(|term| term.op == Op::Emit(E::Entry)));
        assert!(terms.iter().any(
            |term| term.op == Op::Write(R::Location, Replace) && term.scope == Scope::Adjacent
        ));
    }

    #[test]
    fn marked_setup_and_cast_project_their_own_operands() {
        let mut setup = vec![];
        marked_cast(&mut setup, "Setup/0", 7, 3);
        assert!(
            setup
                .iter()
                .any(|term| term.op == Op::Write(R::Location, Set)
                    && term.quantity
                        == Some(Bounds {
                            min: 7,
                            max: Some(7)
                        }))
        );
        assert!(
            !setup
                .iter()
                .any(|term| term.op == Op::Write(R::CastCost, Add))
        );
        let mut cast = vec![];
        marked_cast(&mut cast, "Static/0", 7, 3);
        assert!(
            cast.iter()
                .any(|term| term.op == Op::Write(R::CastCost, Add)
                    && term.quantity
                        == Some(Bounds {
                            min: -3,
                            max: Some(-3)
                        }))
        );
    }

    #[test]
    fn burst_projects_nonzero_cells_with_offset_and_damage() {
        let mut terms = vec![];
        grid_damage(
            &mut terms,
            Grid {
                rows: &[&[0, 2, 7]],
                origin: (0, 1),
            },
            "same region",
        );
        let hits: Vec<_> = terms
            .iter()
            .filter(|term| term.op == Op::Emit(E::Damage))
            .collect();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].scope, Scope::AtDestination);
        assert_eq!(
            hits[1].quantity,
            Some(Bounds {
                min: 7,
                max: Some(7)
            })
        );
        assert_eq!(hits[1].damage_cell, Some(DamageCell::Centred { lateral: 1, forward: 0 }));
    }

    #[test]
    fn a_printed_row_above_the_origin_is_forward() {
        let grid = Grid { rows: &[&[0, 3, 0], &[2, 0, 0], &[0, 0, 1]], origin: (1, 1) };
        let mut t = Vec::new();
        grid_damage(&mut t, grid, "facing");
        let expected = [(0, 1, 3), (-1, 0, 2), (1, -1, 1)];
        assert_eq!(grid.cells().collect::<Vec<_>>(), expected);
        assert_eq!(t.len(), 3 * expected.len());
        for (triple, (lateral, forward, n)) in t.chunks_exact(3).zip(expected) {
            let cell = Some(DamageCell::Centred { lateral, forward });
            assert!(triple.iter().all(|x| x.damage_cell == cell));
            assert_eq!(triple[0].quantity.unwrap().min, i32::from(n));
        }
    }
}
