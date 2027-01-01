#[path = "abstract_equipment_continuous.rs"]
mod continuous;
#[path = "abstract_permanents.rs"]
mod permanents;
use super::super::equipment_rule::{self, EquipmentRule};
use super::*;
use crate::declarations::{
    ArtifactAbilitySpec, ArtifactActivationSpec, EntryBlockFilterSpec,
    PermanentStaticRuleSpec,
};

pub(super) fn project(terms: &mut Vec<Term>, input: RuleInput<'_>) -> Option<bool> {
    let RuleInput { card, slots, clause, key, binding, .. } = input;
    match binding {
        "artifact_activation" if card.kind == "Artifact" => {
            let crate::catalog::ArtifactActivation::Declared(_, _, rule) = slots.artifact_activation.as_ref()? else {
                return None;
            };
            activation(terms, *rule, key)
        }
        "equipment_rule" => {
            let (_, rule) = slots.equipment?;
            equipment(terms, rule, key)
        }
        "permanent_static_rule" => {
            let rule = slots.printed.permanent_static.filter(|r| r.text == clause.trim())?.op;
            Some(permanent(terms, rule))
        }
        "artifact_ability" => {
            if let Some(rule) = slots.printed.artifact.filter(|r| r.text == clause).map(|r| r.op) {
                return Some(artifact(terms, rule));
            }
            let (line, bonus) = slots.bearer_movement.as_ref()?;
            if line.as_ref() != clause.trim() {
                return None;
            }
            terms.push(ongoing(Bearer, R::SelfMovement, Add, Layer::Ability).n(i32::from(*bonus)));
            Some(true)
        }
        "omphalos_elements" => {
            let mask = slots.printed.omphalos?.op;
            match key {
                "Keyword/0" => {
                    let [first, second] = mask.0.map(|element| element.name());
                    terms.push(
                        ongoing(Source, R::Keyword, Grant, Layer::Ability).when(format!(
                            "Spellcaster restricted to {first} or {second} spells"
                        )),
                    );
                }
                "EndOfTurn/0" => {
                    terms.extend(
                        [
                            transfer(Controller, R::Spellbook, R::PrivateSpell, 1)
                                .at(Scope::Top)
                                .when("private spell reserved for this artifact"),
                            Term::new(Controller, Op::Hidden)
                                .when("private spell reserved for this artifact"),
                            emit(Controller, E::Draw).n(1),
                            write(Opponent, R::Victory, Set)
                                .when("controller's spellbook is empty"),
                        ]
                        .map(|term| {
                            term.when(
                                "controller's turn ends with source unsilenced and controlled",
                            )
                        }),
                    );
                    // The end trigger checks the caster and resolves one draw
                    // before any draw reactions. Loss of the caster later
                    // discards stored cards through discard_private_spells.
                    terms.extend([
                        read(Location, R::Location, Present)
                            .at(Scope::Here)
                            .branch(Branch::Delayed)
                            .when("minions cast from source's private spells enter here"),
                        transfer(Owner, R::PrivateSpell, R::Cemetery, 1)
                            .branch(Branch::Delayed)
                            .when("source leaves play with its drawn spell still reserved"),
                    ]);
                }
                _ => return None,
            }
            Some(true)
        }
        _ => {
            let complete = permanents::project(terms, input)
                .or_else(|| continuous::project(terms, input))?;
            // A single printed clause may supply both an ongoing modifier and
            // a combat ability. The primary layer binding only emits the former.
            match slots.printed.artifact.filter(|r| r.text == clause).map(|r| r.op) {
                Some(rule) => Some(artifact(terms, rule) && complete),
                None => Some(complete),
            }
        }
    }
}

pub(super) fn ongoing(role: Role, resource: Resource, change: Change, layer: Layer) -> Term {
    write(role, resource, change)
        .layer(layer)
        .until(Lifetime::SourcePresent)
        .when("source active")
}

fn equipment(terms: &mut Vec<Term>, rule: EquipmentRule, key: &str) -> Option<bool> {
    use EquipmentRule::*;
    let complete = match (rule, key) {
        (BackRowCourt { .. }, "Cast/0") => {
            terms.push(read(Location, R::Location, Present).when("controller's back row"));
            true
        }
        (BackRowCourt { draw: count }, "Trigger/0") => {
            terms.push(
                Term::new(Ally, Op::Listen(E::Summoned))
                    .at(Scope::Here)
                    .when("eligible court guest; same controller; source active"),
            );
            terms.extend(zones::declared_for(Controller, count).map(|t| {
                t.when("eligible court guest summoned here under same controller; source active")
            }));
            true
        }
        (CapNearbyStrikes { amount }, "Static/0") => {
            terms.extend([R::Damage, R::Life].map(|resource| {
                ongoing(Any, resource, Replace, Layer::Replacement)
                    .at(Scope::Nearby)
                    .when(format!(
                        "cause within range of source; cap strike damage or life loss at {amount}"
                    ))
            }));
            true
        }
        (
            DisableBearer {
                enemy_allowed: true,
            },
            "Static/0",
        ) => {
            terms.extend([
                read(Enemy, R::Type, Present).when("minion eligible to bear this artifact"),
                read(Enemy, R::Targetable, Present).when("visible enemy minion in the caster's region"),
                read(Enemy, R::Region, Present).when("shares the spellcaster's region"),
                ongoing(Enemy, R::Equipment, Grant, Layer::Ability)
                    .when("additional conjure destination"),
                write(Source, R::Equipment, Set).branch(Branch::Success)
                    .when("conjure directly onto eligible enemy minion without Ward"),
                write(Source, R::Location, Set).when("enemy conjure recipient's location"),
            ]);
            target_ward(terms, Enemy, Scope::Unspecified, Branch::Always);
            true
        }
        (DisableBearer { .. }, "Static/1") => {
            terms.push(ongoing(Bearer, R::Disabled, Set, Layer::Restriction).when("non-avatar"));
            true
        }
        (BearerIgnoresSites, "Static/1") => {
            terms.extend(site_protection(Bearer, Scope::Unspecified));
            true
        }
        (SilenceAndReattach, "Static/0") => {
            terms.extend([
                ongoing(Bearer, R::Abilities, Clear, Layer::Restriction).when("silenced"),
                ongoing(Source, R::Equipment, Prevent, Layer::Restriction)
                    .when("bearer drops source"),
            ]);
            true
        }
        (PreventAlliedDamage { break_at }, "Static/0") => {
            terms.extend([
                current_input(Ally, R::Control, Observe, Layer::Replacement).when("same controller"),
                current_input(Ally, R::Location, Present, Layer::Replacement).at(Scope::Here),
                ongoing(Ally, R::Damage, Prevent, Layer::Replacement).at(Scope::Here),
                transfer(Source, R::Realm, R::Cemetery, 1)
                    .branch(Branch::Success)
                    .when(format!(
                        "source prevents at least {break_at} total simultaneous damage to allies here"
                    )),
            ]);
            true
        }
        (
            NearbyStrikes {
                mandatory: true, ..
            },
            "Static/0",
        ) => {
            terms.push(
                ongoing(Each, R::Attack, Replace, Layer::Restriction)
                    .at(Scope::Nearby)
                    .when("minion must attack when able"),
            );
            terms.push(
                ongoing(Controller, R::TurnEnd, Prevent, Layer::Restriction)
                    .when("controller has a nearby minion with a legal mandatory attack"),
            );
            true
        }
        (NearbyStrikes { factor, .. }, "Static/1") => {
            terms.push(
                ongoing(Any, R::Damage, Multiply, Layer::Replacement)
                    .at(Scope::Nearby)
                    .n(factor)
                    .when("unit strike with striker or target near source"),
            );
            true
        }
        (Spellcaster { power_per_cast }, "Static/0") => {
            terms.extend([
                ongoing(Bearer, R::Keyword, Grant, Layer::Ability).when("Spellcaster"),
                Term::new(Bearer, Op::Listen(E::Cast))
                    .when("magic cast while bearing active source"),
                ongoing(Bearer, R::Power, Add, Layer::Power)
                    .n(power_per_cast)
                    .branch(Branch::PerItem)
                    .when("per magic spell cast this turn while bearing source"),
            ]);
            true
        }
        (LevelOnMatchingCost { draw: count, .. }, "Trigger/0") => {
            terms.extend([
                Term::new(Any, Op::Listen(E::Cast)).when("a card with printed cost is played"),
                read(Source, R::Counter, Observe).when("source level counter total"),
            ]);
            terms.extend(zones::declared_for(Any, count).map(|t| {
                t.when("card play cost equals source's level counter total; draw for player of that card")
            }));
            terms.push(
                write(Source, R::Counter, Add)
                    .n(1)
                    .when("card play cost equals source's level counter total"),
            );
            true
        }
        (LevelOnMatchingCost { win_at, .. }, "Static/0") => {
            terms.extend([
                read(Source, R::Counter, AtLeast).n(win_at),
                write(Any, R::Victory, Set).when(format!(
                    "exactly one Avatar at source location and source has at least {win_at} level counters"
                )),
            ]);
            true
        }
        _ => return None,
    };
    Some(complete)
}

fn permanent(terms: &mut Vec<Term>, rule: PermanentStaticRuleSpec) -> bool {
    use PermanentStaticRuleSpec::*;
    match rule {
        UndeadRowPrivileges => {
            terms.extend([
                ongoing(Each, R::SelfMovement, Grant, Layer::Ability)
                    .when("Undead moving within source row; free movement"),
                ongoing(Each, R::Targetable, Prevent, Layer::Restriction)
                    .when("Undead in source row; targeted by magic"),
                ongoing(Each, R::Damage, Prevent, Layer::Replacement)
                    .when("Undead in source row; damage by magic"),
            ]);
        }
        BlockEnemyGroundMovement => terms.push(
            ongoing(Enemy, R::Movement, Prevent, Layer::Restriction)
                .at(Scope::AtDestination)
                .when("non-Airborne enemy moving on the surface to source"),
        ),
        DisableFaeriesHere => terms.push(
            ongoing(Each, R::Disabled, Set, Layer::Restriction)
                .at(Scope::Here)
                .when("non-Avatar Faerie in same region"),
        ),
        BlockEntry { filter } => {
            let condition = match filter {
                EntryBlockFilterSpec::Evil => "Evil minion",
                EntryBlockFilterSpec::Airborne => "Airborne minion",
            };
            terms.push(
                ongoing(Each, R::Movement, Prevent, Layer::Restriction)
                    .at(Scope::AtDestination)
                    .when(condition),
            );
            terms.push(
                ongoing(Each, R::Existence, Prevent, Layer::Restriction)
                    .at(Scope::AtDestination)
                    .when(condition)
                    .when("summon into source location"),
            );
        }
        RaiseNearbyDamageTo { minimum } => terms.push(
            ongoing(Any, R::Damage, Replace, Layer::Replacement)
                .at(Scope::Nearby)
                .when(format!("nearby unit causes damage; floor at {minimum}")),
        ),
        DiscountFirstKnight { discount } => terms.push(
            ongoing(Controller, R::CastCost, Add, Layer::Power)
                .n(-i32::from(discount))
                .when("first Knight, Sir, or Dame cast this turn"),
        ),
    }
    true
}

fn artifact(terms: &mut Vec<Term>, rule: ArtifactAbilitySpec) -> bool {
    use ArtifactAbilitySpec::*;
    match rule {
        BreakOnFirstStrike { damage } => {
            terms.extend([
                Term::new(Bearer, Op::Listen(E::Strike)).when("next strike against unit"),
                write(Any, R::Damage, Add)
                    .n(damage)
                    .when("next strike against unit"),
                write(Bearer, R::Initiative, Grant).when("strikes first against unit"),
                write(Source, R::Existence, Remove).when("after qualifying strike"),
            ]);
        }
        ImmuneToDisableAndForcedMove => terms.extend([
            ongoing(Source, R::Disabled, Prevent, Layer::Restriction),
            ongoing(Source, R::Movement, Prevent, Layer::Restriction).when("forced movement"),
        ]),
        SplashPowerWeapon => {
            terms.extend([
                Term::new(Bearer, Op::Listen(E::Strike)).when("struck an enemy unit"),
                emit(Enemy, E::Damage)
                    .at(Scope::Here)
                    .branch(Branch::PerItem)
                    .when("other enemies at struck unit's location; full strike damage"),
            ]);
            terms.extend([
                write(Enemy, R::Damage, Add)
                    .at(Scope::Here)
                    .branch(Branch::PerItem)
                    .when("other enemies at struck unit's location; full strike damage"),
                emit(Enemy, E::Death)
                    .at(Scope::Here)
                    .branch(Branch::Success)
                    .when("enemy dealt lethal splash damage"),
            ]);
        }
        DoubleUnitStrikeDamage => terms.extend([
            ongoing(Bearer, R::Damage, Multiply, Layer::Replacement)
                .n(2)
                .when("damage received from unit strike"),
            ongoing(Any, R::Damage, Multiply, Layer::Replacement)
                .n(2)
                .when("bearer strikes a unit"),
        ]),
        NonFireSpellcaster => {
            terms.push(
                ongoing(Source, R::Keyword, Grant, Layer::Ability)
                    .when("Spellcaster restricted to non-Fire spells"),
            );
        }
        CastOntoCarriedArtifactToBanish => {
            terms.extend([
                read(Selected, R::Equipment, Present).when("cast onto a unit carrying an artifact"),
                transfer(Secondary, R::Realm, R::Banished, 1)
                    .when("artifact carried by selected unit"),
                write(Source, R::Equipment, Set).when("cast into selected unit's hands"),
                write(Source, R::Location, Set).when("selected unit's location"),
            ]);
        }
        PickupDrawAndTeleport => {
            terms.extend(zones::declared_for(Controller, 1).map(|t| t.when("bearer's controller on pickup")));
            random(terms);
            terms.extend([
                write(Source, R::Equipment, Clear).when("detached after pickup"),
                write(Source, R::Location, Set).when("surface of random site or void"),
                write(Source, R::Region, Set).when("surface of chosen location"),
            ]);
        }
        MirrorLifeLink => {
            terms.extend([
                write(Controller, R::Life, Add)
                    .when("heal for damage actually dealt to units by source strikes"),
                write(Controller, R::Life, Add)
                    .range(i32::MIN, Some(-1))
                    .when("lose life equal to damage actually taken by source"),
            ]);
        }
        AnimateOnOpponentTurn => {
            terms.extend([
                write(Source, R::Form, Set)
                    .until(Lifetime::Turn)
                    .when("unattached active artifact on opponent's turn; Angel Automaton"),
                write(Source, R::Power, Set)
                    .n(5)
                    .until(Lifetime::Turn)
                    .when("animated form"),
                write(Source, R::Keyword, Grant)
                    .until(Lifetime::Turn)
                    .when("animated form has Airborne"),
            ]);
            terms.extend([
                Term::new(Source, Op::Listen(E::Start))
                    .when("reconcile animated form with active player"),
                write(Source, R::Form, Set).when("revert to Artifact on controller's turn"),
                write(Source, R::Existence, Remove).when("replace old entity during form change"),
                write(Source, R::Existence, Create).when("spawn new entity during form change"),
                write(Source, R::Equipment, Clear)
                    .when("carried objects may detach when unit form leaves"),
            ]);
        }
    }
    true
}

fn activation(terms: &mut Vec<Term>, rule: ArtifactActivationSpec, key: &str) -> Option<bool> {
    use ArtifactActivationSpec::*;
    if key.starts_with("Static/") {
        if let PiercingThrow {
            strike_first: true, ..
        } = rule
            && key == "Static/0"
        {
            terms.push(ongoing(Bearer, R::Initiative, Grant, Layer::Ability));
        } else {
            terms.push(
                ongoing(Bearer, R::Abilities, Grant, Layer::Ability).when(format!(
                    "granted {rule:?} activation while bearing active source"
                )),
            );
        }
        return Some(true);
    }
    match rule {
        ManaOrBanish => {
            terms.push(transfer(Source, R::Realm, R::Banished, 1));
            if key == "Activated/0" {
                terms.push(write(Controller, R::Mana, Add).n(1));
            } else {
                terms.extend([
                    choice(Controller),
                    transfer(Owner, R::Cemetery, R::Banished, 1)
                        .range(0, Some(3))
                        .when("choose up to three cards in either cemetery"),
                ]);
            }
        }
        DestroyStructure => {
            terms.extend([
                read(Selected, R::Location, Present)
                    .at(Scope::Here)
                    .when("unit using the ram"),
                read(Secondary, R::Type, Present)
                    .at(Scope::Adjacent)
                    .when("Wall or Monument"),
                read(Secondary, R::Targetable, Present).at(Scope::Adjacent),
                choice(Controller),
            ]);
            artifact_tap(terms, Selected, true);
            terms.extend([
                emit(Secondary, E::Destroy).when("target structure"),
                write(Secondary, R::Existence, Remove).when("Wall or artifact Monument"),
                transfer(Secondary, R::Realm, R::Cemetery, 1)
                    .when("removed Wall or artifact Monument"),
            ]);
        }
        Weapon(weapon) => {
            use equipment_rule::{WeaponCost, WeaponTarget};
            match weapon.cost {
                WeaponCost::OnceOnYourTurn => once_on_turn(terms),
                WeaponCost::TapBearerAndAlly => {
                    terms.push(choice(Controller).when("choose another ally here to tap"));
                    assisted_tap(terms);
                }
            }
            let (area, kind) = match weapon.target {
                WeaponTarget::AdjacentMinion => (Scope::Adjacent, "minion"),
                WeaponTarget::UnitWithinTwoSteps => (Scope::Unspecified, "unit within two steps"),
            };
            select(terms, Selected);
            terms.push(read(Selected, R::Location, Present).at(area).when(kind));
            target_ward(terms, Selected, area, Branch::Always);
            terms.extend(damage(Selected, weapon.damage.into()));
        }
        DrawAndTakeDamage => {
            artifact_tap(terms, Bearer, true);
            terms.extend([
                read(Controller, R::Spellbook, Observe).at(Scope::Top),
                Term::new(Controller, Op::Reveal).at(Scope::Top),
                emit(Controller, E::Reveal).at(Scope::Top),
            ]);
            terms.extend(draw(Controller, 1));
            variable_damage(
                terms,
                Bearer,
                "pre-draw top spell's printed cost",
                Scope::Unspecified,
            );
        }
        GrantSpellcaster => {
            sacrifice_artifact(terms);
            terms.extend(draw(Controller, 1));
            terms.extend([
                write(Bearer, R::Keyword, Grant)
                    .when("Spellcaster")
                    .until(Lifetime::Turn),
                write(Bearer, R::CastThreshold, Prevent)
                    .when("additional casting permission bypasses thresholds")
                    .until(Lifetime::Turn),
            ]);
        }
        BanishForSkeleton => {
            once_on_turn(terms);
            terms.extend([
                choice(Controller),
                transfer(Owner, R::Cemetery, R::Banished, 1)
                    .at(Scope::Top)
                    .when("chosen cemetery"),
            ]);
            terms.extend(summon(Ally).map(|t| t.at(Scope::Here).when("Skeleton token")));
        }
        StoreSacrifice => {
            once_on_turn(terms);
            terms.extend([
                choice(Controller),
                read(Source, R::Counter, Absent).when("goblet is empty"),
                read(Ally, R::Power, Observe)
                    .at(Scope::Here)
                    .when("allied minion to sacrifice"),
                transfer(Ally, R::Realm, R::Cemetery, 1)
                    .when("sacrificed minion, if normal death custody applies"),
                emit(Ally, E::Sacrifice).when("if filling goblet"),
                write(Ally, R::Existence, Remove).when("sacrificed minion"),
                emit(Ally, E::Death).when("sacrificed minion"),
                write(Source, R::Counter, Set).when("store sacrificed minion's current power"),
                read(Source, R::Counter, Observe).when("goblet is filled"),
                write(Source, R::Counter, Clear).when("empty goblet"),
                write(Controller, R::Mana, Add)
                    .range(0, None)
                    .branch(Branch::Alternative)
                    .when("empty goblet for mana based on stored power"),
                write(Controller, R::Life, Add)
                    .range(0, None)
                    .branch(Branch::Alternative)
                    .when("empty goblet for life based on stored power"),
            ]);
        }
        Purify => {
            terms.push(choice(Controller).when("cardinal direction"));
            artifact_tap(terms, Bearer, true);
            sacrifice_artifact(terms);
            terms.extend([
                read(Selected, R::Type, Present)
                    .at(Scope::AlongPath)
                    .when("first minion within five projectile steps, same region"),
                transfer(Selected, R::Realm, R::Banished, 1)
                    .at(Scope::AlongPath)
                    .when("first hit minion is Evil"),
                write(Selected, R::Ward, Set)
                    .at(Scope::AlongPath)
                    .when("first hit minion is non-Evil"),
            ]);
        }
        PiercingThrow { damage: amount, .. } => {
            terms.push(choice(Controller).when("cardinal direction"));
            artifact_tap(terms, Bearer, true);
            terms.extend([
                write(Source, R::Equipment, Clear)
                    .when("artifact dropped at end of projectile ray"),
                write(Source, R::Location, Set)
                    .at(Scope::AlongPath)
                    .when("last valid ray location"),
            ]);
            terms.extend(damage(Each, amount.into()).map(|t| {
                t.at(Scope::AlongPath)
                    .branch(Branch::PerItem)
                    .when("each hit unit in same region; at most five steps")
            }));
        }
        TeleportAndKill => {
            select(terms, Selected);
            terms.push(
                read(Selected, R::Type, Present)
                    .at(Scope::Realm)
                    .when("minion"),
            );
            terms.push(choice(Controller).when("select one occupied location of a multi-location minion"));
            artifact_tap(terms, Bearer, true);
            terms.extend([
                write(Source, R::Equipment, Clear),
                write(Source, R::Location, Set)
                    .at(Scope::AtDestination)
                    .when("selected minion's location"),
                write(Source, R::Region, Set).when("region at the selected location"),
            ]);
            kill(terms, Selected);
        }
        ControlHere => {
            terms.push(current_input(Source, R::Cargo, Present, Layer::Control)
                .when("original bearer of sacrificed artifact"));
            select(terms, Enemy);
            terms.push(current_input(Enemy, R::Control, Observe, Layer::Control)
                .when("target must be an enemy before sacrifice"));
            target_ward(terms, Enemy, Scope::Here, Branch::Always);
            terms.push(
                current_input(Enemy, R::Location, Present, Layer::Control)
                    .at(Scope::Here)
                    .when("enemy minion"),
            );
            sacrifice_artifact(terms);
            terms.extend([
                read(Enemy, R::Control, Observe)
                    .read_at(ReadAt::Current)
                    .local()
                    .when("save controller after Ward check, before takeover, for later restoration"),
                write(Enemy, R::Control, Set)
                    .layer(Layer::Control)
                    .until(Lifetime::Delayed)
                    .when("controlled by activating player while original bearer remains"),
                write(Enemy, R::Control, Set)
                    .layer(Layer::Control)
                    .branch(Branch::Delayed)
                    .when("restore original controller when bearer leaves"),
            ]);
        }
        LaunchDeadMinion | LaunchDiscard => {
            terms.extend([
                choice(Controller),
                read(Location, R::Location, Present)
                    .when("within three steps of bearer, same region"),
            ]);
            if rule == LaunchDeadMinion {
                terms.push(
                    transfer(Owner, R::Cemetery, R::Banished, 1).when(
                        "most recent dead minion in controller cemetery, then enemy cemetery",
                    ),
                );
            } else {
                terms.extend([
                    transfer(Controller, R::Hand, R::Cemetery, 1).when("chosen hand card"),
                    emit(Controller, E::Discard).when("chosen hand card"),
                ]);
            }
            assisted_tap(terms);
            let basis = if rule == LaunchDeadMinion {
                "banished corpse's printed power"
            } else {
                "discarded card's printed cost"
            };
            variable_damage(terms, Each, basis, Scope::AtDestination);
        }
        Collection { exceptional } => {
            terms.push(
                read(Bearer, R::Disabled, Absent)
                    .when("controlled by activating player in their main phase"),
            );
            if exceptional {
                artifact_tap(terms, Bearer, false);
            }
            sacrifice_artifact(terms);
            let rarity = if exceptional {
                "Exceptional"
            } else {
                "Ordinary"
            };
            terms.extend([
                choice(Controller).when("choose a spell or decline"),
                read(Controller, R::Collection, Present).when(format!("{rarity} non-site card")),
                transfer(Controller, R::Collection, R::PrivateSpell, 1)
                    .branch(Branch::Optional)
                    .when("chosen card reserved for bearer"),
                write(Bearer, R::Abilities, Grant)
                    .when("permission to cast the chosen private spell"),
                choice(Controller).when("cast with bearer or decline"),
                read(Controller, R::Mana, Observe).when("ordinary cast payment for chosen card"),
                read(Controller, R::Threshold, Observe)
                    .when("ordinary cast eligibility for chosen card"),
                write(Controller, R::Mana, Spend)
                    .branch(Branch::Optional)
                    .when("normal cost of chosen cast"),
                emit(Bearer, E::Cast)
                    .branch(Branch::Optional)
                    .when("forwarded to chosen card's ordinary casting program"),
                write(Bearer, R::Abilities, Clear).when("the temporary cast permission ends"),
                transfer(Controller, R::PrivateSpell, R::Collection, 1)
                    .branch(Branch::Alternative)
                    .when("chosen card was not cast and remains reserved"),
            ]);
        }
    }
    Some(true)
}

fn artifact_tap(terms: &mut Vec<Term>, role: Role, interacts: bool) {
    terms.extend([
        read(role, R::Tapped, Absent),
        read(role, R::Disabled, Absent),
        write(role, R::Tapped, Set),
    ]);
    if interacts {
        terms.push(write(role, R::Stealth, Clear));
    }
}

fn assisted_tap(terms: &mut Vec<Term>) {
    terms.push(
        read(Ally, R::Location, Present)
            .at(Scope::Here)
            .when("ally other than bearer"),
    );
    artifact_tap(terms, Bearer, true);
    artifact_tap(terms, Ally, true);
}

fn sacrifice_artifact(terms: &mut Vec<Term>) {
    terms.extend([
        emit(Source, E::Sacrifice),
        transfer(Source, R::Realm, R::Cemetery, 1),
    ].map(|x| x.when("artifact sacrificed as cost")));
}

fn once_on_turn(terms: &mut Vec<Term>) {
    terms.extend([
        read(Source, R::Activation, Absent).when("on own turn and unused"),
        write(Source, R::Activation, Set).until(Lifetime::Turn),
    ]);
}

fn variable_damage(terms: &mut Vec<Term>, role: Role, basis: &str, scope: Scope) {
    terms.extend(
        [
            emit(role, E::Damage).range(1, None),
            write(role, R::Damage, Add).range(0, None),
            emit(role, E::Death).branch(Branch::Success),
        ]
        .map(|t| {
            t.at(scope)
                .when(format!("positive damage requested based on {basis}"))
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declarations as d;

    #[test]
    fn a_single_private_draw_precedes_discard_on_source_loss() {
        for &(kind, line, _) in d::OMPHALOS_ELEMENTS {
            let card: Card = serde_json::from_value(serde_json::json!({
                "name": "Fixture", "type": kind, "keywords": {}, "text": line
            })).unwrap();
            let mut terms = vec![];
            assert_eq!(project(&mut terms, RuleInput::fixture(&card, &crate::catalog::instructions(&card), line, "EndOfTurn/0", "omphalos_elements")), Some(true));
            let transfers: Vec<_> = terms.iter().filter(|t| matches!(t.op, Op::Transfer(..)))
                .map(|t| (t.role, t.op, t.branch)).collect();
            assert_eq!(transfers, [
                (Controller, Op::Transfer(R::Spellbook, R::PrivateSpell), Branch::Always),
                (Owner, Op::Transfer(R::PrivateSpell, R::Cemetery), Branch::Delayed),
            ]);
        }
    }

    #[test]
    fn one_clause_combines_the_bearer_layer_and_strike_trigger() {
        let (_, line, _) = d::ARTIFACT_RULES.iter().find(|(_, _, rule)| {
            matches!(rule, ArtifactAbilitySpec::SplashPowerWeapon)
        }).unwrap();
        let card: Card = serde_json::from_value(serde_json::json!({
            "name": "Fixture", "type": "Artifact", "keywords": {}, "text": line
        })).unwrap();
        let mut terms = vec![];
        assert_eq!(project(&mut terms, RuleInput::fixture(&card, &crate::catalog::instructions(&card), line, "Static/0", "bearer_power")), Some(true));
        for (role, op) in [
            (Bearer, Op::Write(R::Power, Add)),
            (Bearer, Op::Listen(E::Strike)),
            (Enemy, Op::Write(R::Damage, Add)),
            (Enemy, Op::Emit(E::Damage)),
            (Enemy, Op::Emit(E::Death)),
        ] {
            assert_eq!(terms.iter().filter(|t| t.role == role && t.op == op).count(), 1);
        }
        terms.clear();
        project(&mut terms, RuleInput::fixture(&card, &crate::catalog::instructions(&card), "Unrelated.", "Static/1", "bearer_power"));
        assert!(terms.is_empty(), "an unrelated clause must not inherit either contribution");
    }

    #[test]
    fn movement_requires_one_matching_grant_on_the_correct_clause() {
        let mut card: Card = serde_json::from_value(serde_json::json!({
            "name": "Fixture", "type": "Artifact", "keywords": {},
            "text": "Bearer has Movement +4.\nOther ability.",
            "script": {"bearerKeywords": [{"movement": 4}]}
        })).unwrap();
        let mut terms = vec![];
        let line = "Bearer has Movement +4.";
        assert_eq!(project(&mut terms, RuleInput::fixture(&card, &crate::catalog::instructions(&card), line, "Static/0", "artifact_ability")), Some(true));
        assert_eq!(terms[0].quantity.unwrap().min, 4);
        assert_eq!(project(&mut terms, RuleInput::fixture(&card, &crate::catalog::instructions(&card), "Other ability.", "Static/1", "artifact_ability")), None);
        assert_eq!(terms.len(), 1);
        card.text = format!("{line}\n{line}");
        assert!(d::bearer_movement(&card).is_none());
        card.text = line.into();
        card.script["bearerKeywords"] = serde_json::json!([{"movement":4},{"movement":4}]);
        assert!(d::bearer_movement(&card).is_none());
        for (printed, value) in [("4", 7), ("0", 0), ("04", 4), ("128", 128)] {
            card.text = format!("Bearer has Movement +{printed}.");
            card.script["bearerKeywords"] = serde_json::json!([{"movement":value}]);
            assert!(d::bearer_movement(&card).is_none());
        }
    }

    #[test]
    fn nearby_strike_operands_stay_in_their_own_occurrence() {
        let rule = EquipmentRule::NearbyStrikes {
            mandatory: true,
            factor: 5,
        };
        let mut terms = Vec::new();
        assert_eq!(equipment(&mut terms, rule, "Static/0"), Some(true));
        assert_eq!(terms.len(), 2);
        assert_eq!(terms[0].op, Op::Write(R::Attack, Replace));
        terms.clear();
        assert_eq!(equipment(&mut terms, rule, "Static/1"), Some(true));
        assert_eq!(terms[0].op, Op::Write(R::Damage, Multiply));
        assert_eq!(
            terms[0].quantity,
            Some(Bounds {
                min: 5,
                max: Some(5)
            })
        );
    }

    #[test]
    fn weapon_operands_are_independent_of_the_printed_combination() {
        use equipment_rule::{Weapon, WeaponCost, WeaponTarget};
        for cost in [WeaponCost::OnceOnYourTurn, WeaponCost::TapBearerAndAlly] {
            for target in [WeaponTarget::AdjacentMinion, WeaponTarget::UnitWithinTwoSteps] {
                let rule = ArtifactActivationSpec::Weapon(Weapon { cost, target, damage: 7 });
                let mut terms = vec![];
                assert_eq!(activation(&mut terms, rule, "Activated/0"), Some(true));
                let has = |role, op| terms.iter().any(|t| t.role == role && t.op == op);
                let assisted = cost == WeaponCost::TapBearerAndAlly;
                assert_eq!(has(Source, Op::Write(R::Activation, Set)), !assisted);
                for who in [Bearer, Ally] {
                    assert_eq!(has(who, Op::Write(R::Tapped, Set)), assisted);
                }
                assert_eq!(terms.iter().any(|t| t.role == Selected && t.scope == Scope::Adjacent),
                    target == WeaponTarget::AdjacentMinion);
                assert!(has(Selected, Op::Write(R::Ward, Clear)));
                assert!(terms.iter().any(|t| t.role == Selected && t.op == Op::Emit(E::Damage)
                    && t.quantity == Some(Bounds { min: 7, max: Some(7) })));
            }
        }
    }

    #[test]
    fn activation_projects_typed_damage_and_grant_separately() {
        let rule = ArtifactActivationSpec::PiercingThrow {
            damage: 7,
            strike_first: true,
        };
        let mut terms = Vec::new();
        assert_eq!(activation(&mut terms, rule, "Static/0"), Some(true));
        assert_eq!(terms[0].op, Op::Write(R::Initiative, Grant));
        terms.clear();
        assert_eq!(activation(&mut terms, rule, "Activated/0"), Some(true));
        assert!(terms.iter().any(|t| t.op == Op::Emit(E::Damage)
            && t.quantity
                == Some(Bounds {
                    min: 7,
                    max: Some(7)
                })));
    }

    #[test]
    fn collection_spell_access_is_a_temporary_transfer() {
        let rule = ArtifactActivationSpec::Collection { exceptional: true };
        let mut terms = Vec::new();
        assert_eq!(activation(&mut terms, rule, "Activated/0"), Some(true));
        assert!(
            terms
                .iter()
                .any(|t| t.op == Op::Transfer(R::Collection, R::PrivateSpell))
        );
        assert!(
            terms
                .iter()
                .any(|t| t.op == Op::Transfer(R::PrivateSpell, R::Collection))
        );
    }

    #[test]
    fn permanent_projections_use_the_declared_filter() {
        for (filter, condition) in [
            (EntryBlockFilterSpec::Evil, "Evil minion"),
            (EntryBlockFilterSpec::Airborne, "Airborne minion"),
        ] {
            let mut terms = Vec::new();
            assert!(permanent(
                &mut terms,
                PermanentStaticRuleSpec::BlockEntry { filter }
            ));
            assert_eq!(terms[0].conditions.last().unwrap(), condition);
        }
    }
}
