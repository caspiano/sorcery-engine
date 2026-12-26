use super::*;

pub(super) fn project(
    t: &mut Vec<Term>,
    c: &Card,
    clause: &str,
    key: &str,
    binding: &str,
) -> Option<bool> {
    match binding {
        "site_aura_end_trigger" => {
            let &(_, _, timing, effect) = d::SITE_AURA_END_TRIGGERS
                .iter()
                .find(|&&(kind, printed, _, _)| kind == c.kind && c.text == printed)?;
            aura_end(t, timing, effect);
        }
        "site_activation" => {
            let &(_, _, op) = d::SITE_ACTIVATION_RULES
                .iter()
                .find(|&&(kind, printed, _)| {
                    kind == c.kind && c.text == printed && clause == printed
                })?;
            activation(t, op);
        }
        "site_placement" => placement(t, d::site_placement(c)?),
        "wall_rule" => {
            let policy = d::wall_rule(c)?;
            if key.starts_with("Cast/") {
                t.extend([
                    read(Location, R::Site, Present).when("non-Rubble site controlled by caster"),
                    choice(Controller).when("valid site border"),
                    write(Source, R::Location, Set)
                        .at(Scope::AlongPath)
                        .when("selected border spanning two squares"),
                    write(Controller, R::Realm, Create).n(1).when("border aura"),
                ]);
            } else {
                wall(t, policy);
            }
        }
        _ => return None,
    }
    Some(true)
}

fn activation(t: &mut Vec<Term>, op: d::SiteActivationSpec) {
    let actor = if op.requires_control { Controller } else { Any };
    if op.requires_control {
        t.push(read(Source, R::Control, Present).when("site controlled by activating player"));
    }
    if op.once_per_turn {
        t.push(read(Source, R::Activation, Absent).when("unused on activating player's turn"));
    }
    for (e, n) in [("air", op.air_threshold), ("fire", op.fire_threshold)] {
        if n > 0 {
            t.push(read(actor, R::Threshold, AtLeast).n(n).when(e));
        }
    }
    if op.mana_cost > 0 {
        t.extend([
            read(actor, R::Mana, AtLeast).n(op.mana_cost),
            write(actor, R::Mana, Spend)
                .n(op.mana_cost)
                .branch(Branch::Success),
        ]);
    }
    use d::SiteActivationEffectSpec::*;
    match op.effect {
        AddTemporaryAffinity => t.extend([
            choice(actor).when("air, earth, fire or water"),
            write(actor, R::Threshold, Add)
                .n(1)
                .until(Lifetime::Turn)
                .when("chosen element"),
        ]),
        DestroyAndDamageNearby { damage: amount } => {
            t.extend([
                write(Source, R::Existence, Remove),
                emit(Source, E::Sacrifice),
            ]);
            t.extend(damage(Each, amount.into()).map(|term| term.at(Scope::Nearby)));
        }
        SacrificeMinionHereForMana { mana } => t.extend([
            read(Selected, R::Control, Present)
                .at(Scope::Here)
                .when("minion controlled by acting player"),
            choice(actor).when("minion to sacrifice"),
            write(Selected, R::Existence, Remove).at(Scope::Here),
            emit(Selected, E::Sacrifice),
            write(actor, R::Mana, Add).n(mana).branch(Branch::Success),
        ]),
        DamageEnemyHereAndHeal {
            damage: amount,
            life,
        } => {
            t.extend([
                read(Enemy, R::Targetable, Present).at(Scope::Here),
                choice(actor),
            ]);
            target_ward(t, Enemy, Scope::Here, Branch::Always);
            t.extend(damage(Enemy, amount.into()).map(|term| term.at(Scope::Here).branch(Branch::Success)));
            t.push(write(actor, R::Life, Add).n(life).branch(Branch::Success)
                .when("full damage dealt to the targeted enemy here"));
        }
        SwapWithUnoccupiedBackRowSite => t.extend([
            read(Selected, R::Site, Present).when("empty site in controller's back row"),
            choice(actor),
            write(Source, R::Location, Replace).when("selected site's square"),
            write(Selected, R::Location, Replace).when("former source square"),
            write(Each, R::Location, Replace).when("eligible occupants carried with moving site"),
        ]),
    }
    if op.once_per_turn {
        t.push(
            write(Source, R::Activation, Set)
                .until(Lifetime::Turn)
                .branch(Branch::Success),
        );
    }
}

fn aura_end(t: &mut Vec<Term>, timing: d::SiteAuraEndTiming, op: d::SiteAuraEndEffect) {
    use d::SiteAuraEndEffect::*;
    match op {
        KillWeakest | KillStrongest => t.extend([
            read(Each, R::Power, Observe)
                .at(Scope::Here)
                .when("power of each affected minion"),
            choice(Controller).when("ties"),
            write(Selected, R::Existence, Remove)
                .at(Scope::Here)
                .when(if op == KillWeakest {
                    "weakest minion"
                } else {
                    "strongest minion"
                }),
            emit(Selected, E::Death).branch(Branch::Success),
            write(Source, R::Existence, Remove)
                .branch(Branch::Alternative)
                .when("if no minion dies"),
        ]),
        Sun { here, elsewhere } => {
            t.extend(
                damage(Each, here.into()).map(|term| term.at(Scope::Here).when("surface minions")),
            );
            t.extend(damage(Each, elsewhere.into()).map(|term| {
                term.at(Scope::Realm)
                    .when("surface minions outside affected sites")
            }));
            t.extend([
                write(Source, R::Location, Set)
                    .at(Scope::Adjacent)
                    .when("one square westward")
                    .branch(Branch::Success),
                write(Source, R::Existence, Remove)
                    .branch(Branch::Alternative)
                    .when("westward move unavailable"),
            ]);
        }
        Spread { damage: amount } => {
            t.extend(damage(Each, amount.into()).map(|term| term.at(Scope::Here)));
            t.extend([
                read(Source, R::Location, Observe).when("previously visited locations"),
                choice(Controller).when("unvisited adjacent location"),
                write(Source, R::Location, Set)
                    .at(Scope::Adjacent)
                    .branch(Branch::Success),
                write(Source, R::Existence, Remove)
                    .branch(Branch::Alternative)
                    .when("no unvisited destination"),
            ]);
        }
    }
    for term in t {
        term.conditions.push(
            match timing {
                d::SiteAuraEndTiming::ControllerTurn => "end of controller's turn",
                d::SiteAuraEndTiming::EveryTurn => "end of either player's turn",
            }
            .into(),
        );
    }
}

fn placement(t: &mut Vec<Term>, policy: d::SitePlacementSpec) {
    use d::SitePlacementSpec::*;
    match policy {
        Corner => t.push(
            continuous(write(Location, R::Site, Grant), Layer::Restriction)
                .when("corner squares legal for placement"),
        ),
        VoidAdjacent => t.extend([
            read(Location, R::Region, Present)
                .at(Scope::Adjacent)
                .when("void next to this site"),
            continuous(write(Location, R::Site, Prevent), Layer::Restriction)
                .when("site play or movement leaving this site with no adjacent void"),
            continuous(write(Selected, R::Existence, Prevent), Layer::Restriction)
                .when("destroying the last connection would remove the last adjacent void"),
            write(Source, R::Existence, Remove)
                .when("the restriction returns while the site is surrounded"),
            transfer(Owner, R::Realm, R::Cemetery, 1)
                .when("the surrounded site is destroyed"),
        ]),
        ReplaceEliteOrUnique => t.extend([
            choice(Controller).when("site of Elite or Unique rarity"),
            write(Selected, R::Site, Replace).when("selected site replaced on play"),
            read(Selected, R::Control, Observe).when("former site's controller"),
            write(Source, R::Control, Set).when("under former site's controller"),
        ]),
        ReturnOwned => t.extend([
            choice(Controller)
                .when("site owned by the playing player")
                .branch(Branch::Optional),
            transfer(Owner, R::Realm, R::Hand, 1)
                .when("returned site")
                .branch(Branch::Success),
            write(Source, R::Location, Set)
                .when("returned site's former square")
                .branch(Branch::Success),
        ]),
        CopyNearby => t.extend([
            choice(Controller).when("nearby site to copy"),
            read(Selected, R::Site, Observe).at(Scope::Nearby),
            write(Source, R::Form, Replace).when("copy selected site"),
            write(Source, R::Abilities, Replace).when("copied site's abilities"),
            write(Source, R::Threshold, Replace).when("copied site's affinity"),
        ]),
        OpenRift => t.extend([
            choice(Controller)
                .when("row or column and legal rift placement")
                .branch(Branch::Optional),
            write(Each, R::Location, Set)
                .when("sites and moved occupants in shifted row or column"),
            write(Location, R::Region, Set).when("void opened by row or column shift"),
            write(Source, R::Location, Set).when("newly opened void"),
        ]),
    }
}

fn wall(t: &mut Vec<Term>, policy: d::WallRuleSpec) {
    use d::WallRuleSpec::*;
    match policy {
        BlockAir => t.extend([
            read(Each, R::Keyword, Present).when("Airborne"),
            read(Each, R::Power, AtMost).n(2).when("crossing minion"),
            continuous(write(Each, R::Movement, Prevent), Layer::Restriction)
                .at(Scope::AlongPath)
                .when("Airborne or power at most two crossing the wall"),
        ]),
        BlockGround => t.push(
            continuous(write(Each, R::Movement, Prevent), Layer::Restriction)
                .at(Scope::AlongPath)
                .when("unit crossing this wall on the ground"),
        ),
        Thorns | Burn => {
            let (role, amount, condition) = if policy == Thorns {
                (Enemy, 2, "enemy crosses this wall on the ground")
            } else {
                (Each, 3, "unit crosses this wall")
            };
            t.push(listen(role, E::Move).at(Scope::AlongPath).when(condition));
            t.extend(damage(role, amount).map(|term| term.at(Scope::AlongPath).when(condition)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activated_site_retains_payment_threshold_and_healing_operands() {
        let mut terms = Vec::new();
        activation(
            &mut terms,
            d::SiteActivationSpec {
                requires_control: true,
                once_per_turn: true,
                mana_cost: 2,
                fire_threshold: 3,
                air_threshold: 0,
                effect: d::SiteActivationEffectSpec::DamageEnemyHereAndHeal { damage: 6, life: 4 },
            },
        );
        for (op, amount) in [
            (Op::Read(R::Threshold, AtLeast), 3),
            (Op::Write(R::Mana, Spend), 2),
            (Op::Emit(E::Damage), 6),
            (Op::Write(R::Life, Add), 4),
        ] {
            assert!(terms.iter().any(|term| {
                term.op == op
                    && term.quantity
                        == Some(Bounds {
                            min: amount,
                            max: Some(amount),
                        })
            }));
        }
    }
}
