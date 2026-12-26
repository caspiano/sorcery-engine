#[path = "abstract_terrain_aura.rs"]
mod aura;
#[path = "abstract_site_aux.rs"]
mod aux;
#[path = "abstract_site_board.rs"]
mod board;
#[path = "abstract_terrain_mobility.rs"]
mod mobility;
#[path = "abstract_site_core.rs"]
mod site_core;
#[path = "abstract_terrain_draw.rs"]
mod turn_draw;
#[path = "abstract_site_typed.rs"]
mod typed;
use super::super::{SITE_INCOME_RULES, explicit_split_clause, terrain_rule};
use super::*;
use crate::declarations::{self as d, SiteDrawbackSpec, SiteModifierSpec};

pub(super) fn project(
    t: &mut Vec<Term>,
    c: &Card,
    clause: &str,
    key: &str,
    binding: &str,
) -> Option<bool> {
    let clause = clause.trim();
    match binding {
        "terrain_rule" => Some(terrain(t, terrain_rule::bind(c)?.1)),
        "site_income" => {
            let &(policy, _) = SITE_INCOME_RULES.iter().find(|&&(_, printed)| {
                c.kind == "Site" && printed == clause && c.clause(printed)
            })?;
            Some(income(t, policy))
        }
        "site_modifier" => {
            let &(_, printed, policy) = d::SITE_MODIFIER_RULES
                .iter()
                .find(|&&(kind, printed, _)| c.kind == kind && c.text == printed)?;
            // Compound declarations may have separate ledger occurrences.
            let full = clause == printed;
            if !full
                && !explicit_split_clause(printed, clause)
                && !(policy == SiteModifierSpec::NoPrintedMana && printed.starts_with(clause))
            {
                return None;
            }
            Some(modifier(
                t,
                policy,
                full || printed.starts_with(clause),
                full || !printed.starts_with(clause),
            ))
        }
        _ => typed::project(t, c, clause, binding)
            .or_else(|| site_core::project(t, c, clause, key, binding))
            .or_else(|| board::project(t, c, clause, key, binding))
            .or_else(|| aux::project(t, c, clause, key, binding))
            .or_else(|| aura::project(t, c, clause, key, binding))
            .or_else(|| mobility::project(t, c, clause, key, binding))
            .or_else(|| turn_draw::project(t, c, clause, key, binding)),
    }
}

fn continuous(term: Term, layer: Layer) -> Term {
    term.until(Lifetime::Continuous).layer(layer)
}

fn listen(role: Role, event: E) -> Term {
    Term::new(role, Op::Listen(event))
}

fn income(t: &mut Vec<Term>, policy: super::super::SiteIncome) -> bool {
    match policy {
        super::super::SiteIncome::BackRow | super::super::SiteIncome::AdjacentVoid => {
            let condition = if policy == super::super::SiteIncome::BackRow {
                "outside controller's back row"
            } else {
                "not adjacent to void"
            };
            t.push(read(Source, R::Location, Observe));
            t.extend([R::Mana, R::Threshold].map(|resource| {
                continuous(write(Controller, resource, Prevent), Layer::Restriction)
                    .when(condition)
                    .when("this site's printed contribution")
            }));
        }
        super::super::SiteIncome::Shared => t.extend([
            continuous(write(Opponent, R::Mana, Add).n(1), Layer::Ability),
            continuous(write(Opponent, R::Threshold, Add), Layer::Ability)
                .when("this site's effective affinity"),
        ]),
        super::super::SiteIncome::SharedWithWater => t.extend([
            read(Controller, R::Threshold, AtLeast).n(1).when("water"),
            continuous(write(Controller, R::Mana, Add).n(1), Layer::Ability)
                .when("controller has water threshold"),
            continuous(write(Opponent, R::Mana, Add).n(1), Layer::Ability)
                .when("controller has water threshold"),
        ]),
        super::super::SiteIncome::UniqueEnemyDead => t.extend([
            read(Opponent, R::Cemetery, Observe).when("Unique minions"),
            continuous(write(Controller, R::Mana, Add).n(1), Layer::Ability)
                .branch(Branch::PerItem)
                .when("per Unique minion in opponent's cemetery"),
        ]),
    }
    true
}

fn modifier(t: &mut Vec<Term>, policy: SiteModifierSpec, income: bool, drawback: bool) -> bool {
    use SiteModifierSpec::*;
    match policy {
        ThresholdBonusMana {
            element,
            bonus,
            drawback: consequence,
        } => {
            if income {
                t.extend([
                    read(Controller, R::Threshold, AtLeast)
                        .n(1)
                        .when(format!("{element:?}")),
                    continuous(write(Controller, R::Mana, Add).n(bonus), Layer::Ability)
                        .when(format!("{element:?} threshold requirement met")),
                ]);
            }
            if !drawback {
                return true;
            }
            match consequence {
                SiteDrawbackSpec::DestroyWhenDamaged => t.extend([
                    listen(Source, E::Damage),
                    write(Source, R::Existence, Remove).when("this site takes damage"),
                    write(Location, R::Site, Replace)
                        .at(Scope::Here)
                        .when("Rubble"),
                    transfer(Owner, R::Realm, R::Cemetery, 1)
                        .branch(Branch::Success)
                        .when("destroyed site"),
                    emit(Source, E::Destroy).branch(Branch::Success),
                ]),
                SiteDrawbackSpec::RedirectDamageToUnit => {
                    t.extend([
                        listen(Source, E::Damage),
                        choice(Opponent).when("unit outside void or decline"),
                        write(Source, R::Damage, Prevent)
                            .branch(Branch::Success)
                            .layer(Layer::Replacement),
                        write(Controller, R::Life, Add)
                            .branch(Branch::Alternative)
                            .when("lose the incoming damage amount"),
                        read(Selected, R::Region, Observe).when("unit outside void"),
                        write(Selected, R::Damage, Add)
                            .branch(Branch::Success)
                            .when("incoming site damage amount"),
                        emit(Selected, E::Damage).branch(Branch::Success),
                    ]);
                }
                SiteDrawbackSpec::OpponentMayCastStealthedHere => t.extend([
                    read(Controller, R::Threshold, AtLeast)
                        .n(1)
                        .when(format!("{element:?}")),
                    continuous(write(Location, R::Site, Grant), Layer::Restriction)
                        .at(Scope::Here)
                        .when("opponent cast destination for minions"),
                    write(Selected, R::Stealth, Set).when("minion cast by opponent here"),
                ]),
            }
        }
        NoPrintedMana => t.push(
            continuous(write(Controller, R::Mana, Prevent), Layer::Restriction)
                .when("this site's printed mana contribution"),
        ),
        ManaOnlyWhenEmpty => t.extend([
            read(Location, R::Existence, Observe)
                .at(Scope::Here)
                .when("units, artifacts and auras"),
            continuous(write(Controller, R::Mana, Prevent), Layer::Restriction)
                .when("this site's printed mana contribution while occupied"),
            continuous(write(Controller, R::Threshold, Prevent), Layer::Restriction)
                .when("this site's printed affinity while occupied"),
        ]),
        NearbyEvilBurrowing => t.push(
            continuous(
                write(Each, R::Keyword, Grant).at(Scope::Nearby),
                Layer::Ability,
            )
            .when("Burrowing")
            .when("Evil minion nearby or being summoned nearby"),
        ),
        BlockNearbySubmergeToggle => {
            t.push(
                continuous(write(Each, R::Region, Prevent), Layer::Restriction)
                    .at(Scope::Nearby)
                    .when("minions submerging or surfacing"),
            );
            return true;
        }
        DestroyAllOnDeath => t.extend([
            listen(Source, E::Destroy),
            write(Each, R::Existence, Remove)
                .at(Scope::Realm)
                .when("non-avatar units, artifacts, auras and destructible sites"),
            write(Each, R::Site, Replace)
                .at(Scope::Realm)
                .when("Rubble on formerly destructible sites"),
            transfer(Owner, R::Realm, R::Cemetery, 1)
                .at(Scope::Realm)
                .branch(Branch::PerItem)
                .when("each destroyed physical site or permanent"),
        ]),
        FirstEntryStealth => t.extend([
            listen(Selected, E::Entry),
            read(Source, R::Activation, Absent).when("first entry not used"),
            write(Source, R::Activation, Set).until(Lifetime::Permanent),
            write(Selected, R::Stealth, Set)
                .at(Scope::Here)
                .when("first minion to enter"),
        ]),
        KillEntryAndBounceAsRubble => t.extend([
            listen(Selected, E::Entry),
            write(Selected, R::Existence, Remove)
                .at(Scope::Here)
                .when("entering minion"),
            emit(Selected, E::Death).branch(Branch::Success),
            transfer(Owner, R::Realm, R::Hand, 1).when("this site"),
            write(Location, R::Site, Replace)
                .at(Scope::Here)
                .when("Rubble"),
        ]),
    }
    true
}

fn terrain(t: &mut Vec<Term>, policy: terrain_rule::TerrainRule) -> bool {
    use terrain_rule::TerrainRule::*;
    match policy {
        SubmergeOnWaterEntryAndReturn => t.extend([
            listen(Selected, E::Entry),
            read(Location, R::Water, Present)
                .at(Scope::Here)
                .when("affected site"),
            write(Selected, R::Region, Set)
                .at(Scope::Here)
                .when("Underwater"),
            emit(Selected, E::Move).branch(Branch::Success).when("submerges"),
            transfer(Owner, R::Realm, R::Hand, 1).when("this aura returned on water entry"),
        ]),
        SummonSpiritWithChargeAndReturn => t.extend([
            continuous(write(Location, R::Site, Grant), Layer::Restriction)
                .at(Scope::Here)
                .when("controller's Spirit summon destination"),
            listen(Selected, E::Summoned)
                .at(Scope::Here)
                .when("controller's Spirit"),
            write(Selected, R::Keyword, Grant).when("Charge"),
            transfer(Owner, R::Realm, R::Hand, 1).when("this aura returned after granting Charge"),
        ]),
        BanishDeadMinionToPreventSiteDamage => t.extend([
            listen(Location, E::Damage)
                .at(Scope::Here)
                .when("affected site"),
            read(Controller, R::Cemetery, Present).when("dead minion in controlled cemetery"),
            choice(Controller).when("more than one eligible dead minion"),
            Term::new(Controller, Op::Transfer(R::Cemetery, R::Banished))
                .n(1)
                .branch(Branch::Success)
                .when("dead minion"),
            write(Location, R::Damage, Prevent)
                .at(Scope::Here)
                .layer(Layer::Replacement)
                .branch(Branch::Success),
            write(Source, R::Existence, Remove)
                .branch(Branch::Alternative)
                .when("no dead minion available"),
            transfer(Owner, R::Realm, R::Cemetery, 1)
                .branch(Branch::Alternative)
                .when("this aura dispelled"),
        ]),
        BurrowSpiritOrUndeadOnLand => t.extend([
            read(Location, R::Water, Absent)
                .at(Scope::Here)
                .when("affected land site"),
            write(Each, R::Region, Set)
                .at(Scope::Here)
                .when("Spirits and Undead become Underground"),
        ]),
        DestroyAndBlockSitePlay => t.extend([
            choice(Controller).when("single site"),
            write(Location, R::Site, Remove)
                .at(Scope::Here)
                .when("site selected on conjure"),
            write(Location, R::Site, Replace)
                .at(Scope::Here)
                .when("Rubble"),
            transfer(Owner, R::Realm, R::Cemetery, 1)
                .branch(Branch::Success)
                .when("destroyed physical site"),
            emit(Location, E::Destroy).branch(Branch::Success),
            continuous(write(Location, R::Site, Prevent), Layer::Restriction)
                .at(Scope::Here)
                .when("site play"),
        ]),
        PlayAtlasTopAndDoubleIncome => t.extend([
            choice(Controller),
            transfer(Controller, R::Atlas, R::Realm, 1)
                .at(Scope::Here)
                .when("top site played to selected void square"),
            emit(Location, E::SitePlay).branch(Branch::Success),
            continuous(write(Controller, R::Mana, Multiply).n(2), Layer::Ability)
                .when("this site's mana contribution"),
            continuous(
                write(Controller, R::Threshold, Multiply).n(2),
                Layer::Ability,
            )
            .when("this site's affinity contribution"),
        ]),
        SilenceMortalsAsBeasts => {
            t.extend([
                continuous(write(Each, R::Type, Replace), Layer::Ability)
                    .at(Scope::Realm)
                    .when("Mortals become Beasts"),
                continuous(write(Each, R::Abilities, Remove), Layer::Ability)
                    .at(Scope::Realm)
                    .when("Mortals lose abilities"),
            ]);
            return true;
        }
        SpellDrawLimit(limit) => {
            t.extend([
                read(Each, R::Spellbook, Observe).when("spells already drawn this turn"),
                continuous(write(Each, R::Spellbook, Prevent), Layer::Restriction)
                    .n(limit)
                    .when("prevent further draws once the turn limit is reached"),
            ]);
            return true;
        }
        TapForMana(amount) => t.extend([
            continuous(write(Each, R::Abilities, Grant), Layer::Ability)
                .at(Scope::Here)
                .when("minion tap ability"),
            read(Selected, R::Tapped, Absent)
                .at(Scope::Here)
                .when("eligible minion"),
            write(Selected, R::Tapped, Set)
                .at(Scope::Here)
                .branch(Branch::Optional),
            write(Any, R::Mana, Add)
                .n(amount)
                .branch(Branch::Success)
                .when("activating minion's controller"),
        ]),
        GrantVoidTraversal => t.push(
            continuous(write(Each, R::Keyword, Grant), Layer::Ability)
                .at(Scope::Here)
                .when("Voidwalk while occupying an active site; allows traversal into void"),
        ),
        ShieldBeastsFromEnemyTargets => {
            t.push(
                continuous(write(Each, R::Targetable, Prevent), Layer::Restriction)
                    .at(Scope::Here)
                    .when("Beasts against enemy targeting"),
            );
            return true;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_draw_restriction_tracks_limit_operand() {
        let mut terms = Vec::new();
        assert!(terrain(
            &mut terms,
            terrain_rule::TerrainRule::SpellDrawLimit(3)
        ));
        assert!(
            terms
                .iter()
                .any(|term| term.op == Op::Write(R::Spellbook, Prevent)
                    && term.quantity
                        == Some(Bounds {
                            min: 3,
                            max: Some(3)
                        }))
        );
    }

    #[test]
    fn split_modifier_drawback_does_not_duplicate_income() {
        let &(_, printed, _) = d::SITE_MODIFIER_RULES
            .iter()
            .find(|&&(_, _, policy)| {
                matches!(
                    policy,
                    SiteModifierSpec::ThresholdBonusMana {
                        drawback: SiteDrawbackSpec::RedirectDamageToUnit,
                        ..
                    }
                )
            })
            .unwrap();
        let card: Card = serde_json::from_value(serde_json::json!({
            "name": "Renamed", "type": "Site", "text": printed, "keywords": {}, "script": {}
        }))
        .unwrap();
        let drawback = &printed[printed.find("but ").unwrap()..];
        let mut terms = Vec::new();
        assert_eq!(
            project(&mut terms, &card, drawback, "Static/1", "site_modifier"),
            Some(true)
        );
        assert!(
            terms
                .iter()
                .any(|term| term.op == Op::Write(R::Damage, Prevent))
        );
        assert!(!terms.iter().any(|term| term.op == Op::Write(R::Mana, Add)));
    }
}
