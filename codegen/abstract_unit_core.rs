use self::core::ops::{
    Ambush, EntryCommand, EntrySpell, Inheritance, MovementTrap, Unburrow, UnitAction,
    UnitResponse, UnitTrait,
};
use super::*;

pub(super) fn project(t: &mut Vec<Term>, c: &Card, key: &str, binding: &str) -> Option<bool> {
    match binding {
        "entry_spell" => entry_spell(t, key, rule(c, key, core::ENTRY_SPELL)?),
        "unit_action" => action(t, rule(c, key, core::UNIT_ACTION)?),
        "unit_response" => response(t, rule(c, key, core::UNIT_RESPONSE)?),
        "movement_trap" => trap(t, rule(c, key, core::MOVEMENT_TRAP)?),
        "entry_hand_or_control" => {
            match rule(c, key, core::ENTRY_HAND_OR_CONTROL)? {
                EntryCommand::PrivateHand { spells } => {
                    lifecycle::private_draw(t, Source, spells.into())
                }
                EntryCommand::PreviousPlayerControlsNextTurn { include_self } => {
                    t.push(write(if include_self { Each } else { Opponent }, R::Control, Replace)
                    .until(Lifetime::NextTurn).branch(Branch::Delayed).when("choice authority during each eligible next turn passes to previous player"));
                }
            }
        }
        "unit_trait" => match rule(c, key, core::UNIT_TRAIT)? {
            UnitTrait::AllTypesAndElements {
                suppressed_elements,
            } => t.extend([
                write(Source, R::Type, Grant)
                    .when("all minion types while ability enabled")
                    .until(Lifetime::Continuous),
                write(Source, R::Threshold, Grant)
                    .when("all elements while ability enabled")
                    .until(Lifetime::Continuous),
                write(Source, R::Threshold, Replace)
                    .n(suppressed_elements)
                    .when("element-affinity bitmask while disabled or silenced"),
            ]),
            UnitTrait::PreventMinionUntap { exclude_source } => t.push(
                write(Each, R::Tapped, Prevent)
                    .when(if exclude_source {
                        "prevent minions from untapping except source if sole active blocker"
                    } else {
                        "prevent all minions from untapping"
                    })
                    .until(Lifetime::Continuous)
                    .layer(Layer::Restriction),
            ),
        },
        "inheritance" => {
            let Inheritance::BanishAllyToCastHereWithPowerAndAbilities { evil_only } =
                rule(c, key, core::INHERITANCE)?;
            t.extend([
                read(Controller, R::Cemetery, Present).when("source card available"),
                read(Ally, R::Type, Present).when(if evil_only { "Evil ally" } else { "ally" }),
                read(Ally, R::Location, Observe),
                read(Ally, R::Power, Observe),
                read(Ally, R::Abilities, Observe),
                choice(Controller),
                transfer(Ally, R::Realm, R::Banished, 1).when("banish chosen ally as cost"),
                emit(Source, E::Cast)
                    .branch(Branch::Success)
                    .when("cast from cemetery at banished ally's location"),
                transfer(Controller, R::Cemetery, R::Realm, 1).branch(Branch::Success),
            ]);
            t.extend(
                summon(Source).map(|term| term.at(Scope::AtDestination).branch(Branch::Success)),
            );
            t.extend([
                write(Source, R::Power, Add)
                    .until(Lifetime::SourcePresent)
                    .when("inherit ally's power until next death"),
                write(Source, R::Abilities, Grant)
                    .until(Lifetime::SourcePresent)
                    .when("inherit ally's abilities until next death"),
            ]);
        }
        "ambush" => {
            let Ambush::KillMortal { silence_first } = rule(c, key, core::AMBUSH)?;
            t.extend([
                choice(Controller),
                read(Selected, R::Type, Present).when("Mortal"),
                read(Selected, R::Location, Observe),
                write(Source, R::Location, Grant)
                    .at(Scope::AtDestination)
                    .when("cast to Mortal without breaking Stealth"),
            ]);
            if silence_first {
                t.push(write(Selected, R::Abilities, Clear).when("silence Mortal before killing"));
            }
            kill(t, Selected);
            t.extend(
                summon(Source)
                    .map(|term| term.at(Scope::AtDestination).when("enter at ambush target")),
            );
        }
        "on_unburrow" => {
            let Unburrow::MayRepeatDesertGenesis { diagonal } = rule(c, key, core::ON_UNBURROW)?;
            let scope = reach(diagonal);
            t.extend([
                listen(Source, E::Entry).when("unburrow to surface"),
                choice(Controller).at(scope).branch(Branch::Optional),
                read(Location, R::Type, Present)
                    .at(scope)
                    .when("eligible Desert"),
                emit(Location, E::Genesis)
                    .at(scope)
                    .branch(Branch::Optional)
                    .when("invoke chosen Desert's Genesis"),
            ]);
        }
        "charge_rule" => {
            use layers::{Rule, ops::ChargeRule::*};
            let op = layers::contributions(c).find_map(|(_, rule)| match rule {
                Rule::Charge(rule) => Some(rule),
                _ => None,
            })?;
            let (role, change, condition) = match op {
                NearbyMinions => (Each, Grant, "nearby minions"),
                NearbyAlliedGiants => (Ally, Grant, "nearby allied Giants"),
                OtherNearbySpiritsAndFaeries => (Each, Grant, "other nearby Spirits and Faeries"),
                SuppressOnNearbySites => (Each, Clear, "minions atop nearby sites"),
            };
            t.push(
                write(role, R::Keyword, change)
                    .at(Scope::Nearby)
                    .until(Lifetime::Continuous)
                    .layer(Layer::Ability)
                    .when("Charge")
                    .when(condition),
            );
        }
        _ => return None,
    }
    Some(true)
}

pub(super) fn rule<T: Copy>(c: &Card, key: &str, defs: &[core::Definition<T>]) -> Option<T> {
    let (_, _, rows, op) = core::bind(c, defs)?;
    rows.iter().any(|&(k, _)| k == key).then_some(*op)
}

fn reach(diagonal: bool) -> Scope {
    if diagonal {
        Scope::Nearby
    } else {
        Scope::Adjacent
    }
}

fn entry_spell(t: &mut Vec<Term>, key: &str, spec: EntrySpell) {
    match spec {
        EntrySpell::DealMinionsToRow {
            charge_at_deaths_door,
            ..
        } if key == "Cast/1" => {
            if charge_at_deaths_door {
                t.extend([
                    read(Controller, R::DeathsDoor, Present),
                    write(Each, R::Keyword, Grant)
                        .branch(Branch::PerItem)
                        .when("Charge for each successfully summoned minion from this program"),
                ]);
            }
        }
        EntrySpell::DealMinionsToRow { back, .. } => {
            t.extend([
                read(Location, R::Site, Present)
                    .at(Scope::OuterRows)
                    .when(if back {
                        "sites in controller's back row"
                    } else {
                        "sites in front row"
                    }),
                read(Controller, R::Spellbook, Observe)
                    .at(Scope::Top)
                    .branch(Branch::PerItem),
                transfer(Controller, R::Spellbook, R::Realm, 1)
                    .branch(Branch::PerItem)
                    .when("a minion dealt to that site"),
                Term::new(Controller, Op::Rng).when("shuffle nonsummoned spells"),
                write(Controller, R::DeckOrder, Reorder)
                    .when("shuffled nonminions go to bottom of spellbook"),
            ]);
            t.extend(summon(Each).map(|term| {
                term.at(Scope::OuterRows)
                    .branch(Branch::PerItem)
                    .when("eligible dealt minion")
            }));
        }
        EntrySpell::TokensAtBorders { diagonal, token } => {
            t.extend([
                read(Location, R::Site, Present).when("one site controlled by caster"),
                read(Enemy, R::Site, Present)
                    .at(reach(diagonal))
                    .when("another bordering site controlled by enemy"),
            ]);
            t.extend(summon(Each).map(|term| {
                term.at(Scope::AtDestination)
                    .branch(Branch::PerItem)
                    .when(format!("one {} per qualifying site", token.name()))
            }));
        }
    }
}

fn action(t: &mut Vec<Term>, spec: UnitAction) {
    match spec {
        UnitAction::BreakStealthDestroyOthers { site, artifacts } => {
            t.extend([
                read(Source, R::Stealth, Present),
                write(Source, R::Stealth, Clear),
                write(Each, R::Existence, Remove)
                    .at(Scope::Here)
                    .when("other minions"),
                emit(Each, E::Death)
                    .at(Scope::Here)
                    .branch(Branch::Success)
                    .when("other minions that die"),
            ]);
            if artifacts {
                t.push(
                    transfer(Each, R::Realm, R::Cemetery, 1)
                        .at(Scope::Here)
                        .branch(Branch::PerItem)
                        .when("artifacts at source location"),
                );
            }
            if site {
                t.extend([
                    write(Location, R::Site, Remove)
                        .at(Scope::Here)
                        .when("non-Rubble site if source is on surface"),
                    emit(Location, E::Destroy)
                        .at(Scope::Here)
                        .branch(Branch::Success),
                ]);
            }
        }
        UnitAction::TapThrowForCost { diagonal } => t.extend([
            read(Source, R::Tapped, Absent),
            read(Source, R::Equipment, Present).when("carried artifact"),
            read(Secondary, R::CastCost, Observe).when("printed mana cost of carried artifact"),
            choice(Controller)
                .at(reach(diagonal))
                .when("artifact and target unit"),
            write(Source, R::Tapped, Set),
            write(Source, R::Stealth, Clear).when("interacts"),
            write(Source, R::Equipment, Remove).when("thrown artifact"),
            write(Secondary, R::Location, Replace)
                .at(Scope::AtDestination)
                .when("uncarried at target location and region"),
            emit(Selected, E::Damage)
                .range(0, None)
                .at(Scope::AtDestination)
                .when("artifact's printed cost"),
            write(Selected, R::Damage, Add).range(0, None),
        ]),
    }
}

fn response(t: &mut Vec<Term>, spec: UnitResponse) {
    match spec {
        UnitResponse::OnAttackBankRemainingMana { enemy_only } => {
            let attacker = if enemy_only { Enemy } else { Each };
            t.extend([
                listen(Source, E::Attack).when("source is attack target"),
                read(attacker, R::Mana, Observe).when("attacking player's available mana"),
                write(attacker, R::Mana, Spend)
                    .range(0, None)
                    .when("spend all current available mana"),
                write(Controller, R::Mana, Add)
                    .range(0, None)
                    .branch(Branch::Delayed)
                    .until(Lifetime::NextTurn)
                    .when("receive the spent mana on controller's next turn"),
            ]);
        }
        UnitResponse::FromVoidMaySummonSpirit { either_cemetery } => {
            t.extend([
                listen(Source, E::Entry).when("from void to non-void site"),
                choice(Controller).branch(Branch::Optional),
                read(Selected, R::Type, Present).when("Spirit that can legally enter"),
                transfer(
                    if either_cemetery { Owner } else { Controller },
                    R::Cemetery,
                    R::Realm,
                    1,
                )
                .at(Scope::Here)
                .branch(Branch::Optional),
                write(Selected, R::Control, Set)
                    .when("ship controller; owner retained")
                    .branch(Branch::Success),
            ]);
            t.extend(summon(Selected).map(|term| {
                term.at(Scope::Here)
                    .branch(Branch::Optional)
                    .branch(Branch::Success)
            }));
        }
        UnitResponse::DestroyStruckSite { other_minions } => {
            t.push(listen(Source, E::Strike).when("strikes undefended site"));
            if other_minions {
                t.extend([
                    write(Each, R::Existence, Remove)
                        .at(Scope::Here)
                        .when("other minions at source location"),
                    emit(Each, E::Death).at(Scope::Here).branch(Branch::Success),
                ]);
            }
            t.extend([
                write(Location, R::Site, Remove)
                    .at(Scope::Here)
                    .when("struck non-Rubble site"),
                emit(Location, E::Destroy).branch(Branch::Success),
            ]);
        }
    }
}

fn trap(t: &mut Vec<Term>, spec: MovementTrap) {
    use MovementTrap::*;
    let mana = match spec {
        ExchangeSites { mana, .. } | FlingAtopUnit { mana, .. } | SweepSurface { mana, .. } => mana,
    };
    trap_access(t, mana);
    match spec {
        ExchangeSites { diagonal, .. } => t.extend([
            choice(Controller)
                .at(reach(diagonal))
                .when("legal site exchange"),
            write(Location, R::Location, Replace)
                .n(2)
                .at(reach(diagonal))
                .when("swap source and selected site"),
            write(Each, R::Location, Replace)
                .when("movable occupants and cargo carried with sites"),
        ]),
        FlingAtopUnit { diagonal, .. } => t.extend([
            choice(Controller)
                .at(reach(diagonal))
                .when("unit atop trap and legal flight path"),
            write(Selected, R::Location, Replace)
                .at(reach(diagonal))
                .when("fling selected unit onto reachable site"),
            emit(Selected, E::Move).at(Scope::AlongPath),
            emit(Selected, E::Entry).branch(Branch::OnArrival),
        ]),
        SweepSurface { forward, .. } => {
            let direction = if forward {
                Scope::Forward
            } else {
                Scope::Unspecified
            };
            t.extend([
                read(Location, R::Site, Present)
                    .at(direction)
                    .when("contiguous sites from source"),
                read(Each, R::Region, Present)
                    .at(direction)
                    .when("surface units in snow's path"),
                write(Each, R::Disabled, Set)
                    .at(direction)
                    .until(Lifetime::NextTurn)
                    .when("eligible original and newly encountered minions"),
                write(Each, R::Ward, Clear)
                    .at(direction)
                    .when("minions disabled by snow"),
                write(Each, R::Stealth, Clear)
                    .at(direction)
                    .when("minions disabled by snow"),
            ]);
            t.extend(forced_step(Each).map(|term| {
                term.at(direction)
                    .branch(Branch::PerItem)
                    .when("surface units pushed at each sequential crossing")
            }));
        }
    }
}
