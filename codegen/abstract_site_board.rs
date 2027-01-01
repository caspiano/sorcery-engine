use super::*;

pub(super) fn project(t: &mut Vec<Term>, input: RuleInput<'_>) -> Option<bool> {
    let RuleInput { card: c, slots, clause, key, binding, .. } = input;
    match binding {
        "site_transform" => {
            let op = slots.transformation?;
            if c.text != clause {
                return None;
            }
            for (element, count) in crate::catalog::ELEMENTS
                .into_iter()
                .zip([op.air, op.earth, op.fire, op.water])
            {
                if count != 0 {
                    t.push(
                        read(Controller, R::Threshold, AtLeast)
                            .n(count as i32)
                            .when(element),
                    );
                }
            }
            t.extend([
                choice(Controller).branch(Branch::Optional),
                write(Source, R::Form, Replace)
                    .when("site becomes minion")
                    .branch(Branch::Success),
                write(Source, R::Type, Set)
                    .when(op.tribe)
                    .branch(Branch::Success),
                write(Location, R::Site, Replace)
                    .at(Scope::Here)
                    .when("Rubble")
                    .branch(Branch::Success),
                write(Location, R::Water, Set)
                    .n(i32::from(op.flooded))
                    .at(Scope::Here)
                    .branch(Branch::Success),
                emit(Source, E::Transform).branch(Branch::Success),
            ]);
        }
        "site_genesis" if c.text == clause => {
            if let Some(policy) = slots.simple_genesis.map(|r| r.op) {
                use crate::dsl::printed::SimpleGenesis::*;
                match policy {
                    Scorch => {
                        t.extend([
                            choice(Controller),
                            read(Selected, R::Site, Present).at(Scope::Nearby),
                            read(Selected, R::Targetable, Present).at(Scope::Nearby),
                        ]);
                        t.extend(damage(Each, 1).map(|term| {
                            term.at(Scope::AtDestination)
                                .when("minions atop selected site")
                        }));
                    }
                    BreakWards => t.push(write(Each, R::Ward, Clear).at(Scope::Nearby)),
                    ProtectNearby => t.push(
                        write(Ally, R::Damage, Prevent)
                            .at(Scope::Nearby)
                            .until(Lifetime::NextTurn)
                            .layer(Layer::Restriction)
                            .when("non-unit sources"),
                    ),
                }
            } else {
                let token = slots.paid_token?;
                t.extend([
                    read(Controller, R::Mana, AtLeast).n(1),
                    choice(Controller).branch(Branch::Optional),
                    write(Controller, R::Mana, Spend)
                        .n(1)
                        .branch(Branch::Optional),
                    write(Controller, R::Realm, Create)
                        .n(1)
                        .at(Scope::Here)
                        .when(token.to_string())
                        .branch(Branch::Success),
                ]);
                if token != crate::dsl::printed::PaidToken::Lance {
                    t.push(emit(Selected, E::Summoned).branch(Branch::Success));
                }
            }
        }
        "site_end_of_turn" => {
            use crate::catalog::SiteEndOfTurn::*;
            match slots.printed.site_end_of_turn(c, key, clause)? {
                OccupiedLifeLoss(loss) => t.extend([
                    listen(Each, E::End),
                    read(Location, R::Type, Present).when("site occupied by Evil minion"),
                    write(Any, R::Life, Add)
                        .n(-i32::from(loss))
                        .branch(Branch::PerItem)
                        .when("each eligible site controlled by active player"),
                ]),
                SubmergeByTotalPower(power) => t.extend([
                    read(Each, R::Power, AtLeast)
                        .n(power)
                        .at(Scope::Here)
                        .when("combined power of all surface minions here"),
                    write(Each, R::Region, Set)
                        .at(Scope::Here)
                        .when("submerge eligible surface minions here"),
                    emit(Each, E::Move)
                        .at(Scope::Here)
                        .branch(Branch::Success)
                        .when("surface minion changes depth"),
                ]),
            }
        }
        "site_board_rule"
            if slots.printed.named_at(c, key, clause)
                == Some(crate::dsl::printed::NamedPermission::ImmutableSite) =>
        {
            t.extend(
                [R::Movement, R::Existence, R::Site, R::Abilities, R::Water].map(|resource| {
                    continuous(write(Source, resource, Prevent), Layer::Restriction)
                        .when("site immunity to moving, destruction and modification")
                }),
            )
        }
        "site_genesis_rule" if clause == c.text => {
            site_genesis(t, slots.printed.site_genesis?.op);
        }
        "site_static_rule" if clause == c.text => {
            site_static(t, slots.printed.site_static?.op);
        }
        "site_board_rule" if clause == c.text => {
            site_board(t, slots.printed.site_board?.op);
        }
        "site_aura_static_rule" => {
            let policy = slots.printed.site_aura_static?.op;
            use d::SiteAuraStaticRuleSpec::*;
            match policy {
                DisableSurfacePermanents => t.push(
                    continuous(write(Each, R::Disabled, Set), Layer::Ability)
                        .at(Scope::Here)
                        .when("surface minions and artifacts on affected sites"),
                ),
                PreventArtifactDropAndDamageBearer { damage: amount } => {
                    if key.starts_with("Static/") {
                        t.push(
                            continuous(write(Each, R::Equipment, Prevent), Layer::Restriction)
                                .at(Scope::Here)
                                .when("artifact drop"),
                        );
                    } else {
                        t.extend(damage(Bearer, amount.into()).map(|term| {
                            term.at(Scope::Here)
                                .branch(Branch::PerItem)
                                .when("for each carried artifact on affected site")
                        }));
                    }
                }
                RestrictAvatars => t.extend(
                    [R::Movement, R::Life, R::Attack]
                        .into_iter()
                        .zip(["leaving", "healing", "being defended"])
                        .map(|(resource, action)| {
                            continuous(write(Each, resource, Prevent), Layer::Restriction)
                                .at(Scope::Here)
                                .when("Avatars")
                                .when(action)
                        }),
                ),
                GrantSpellcasterHere => t.push(
                    continuous(write(Each, R::Keyword, Grant), Layer::Ability)
                        .at(Scope::Here)
                        .when("Spellcaster for minions here"),
                ),
                PreventSiteAndMinionAttacks => t.push(
                    continuous(write(Each, R::Attack, Prevent), Layer::Restriction)
                        .at(Scope::Here)
                        .when("attacks against this site and minions here"),
                ),
            }
        }
        _ => return None,
    }
    Some(true)
}

fn site_genesis(t: &mut Vec<Term>, policy: crate::dsl::printed::SiteGenesisRule) {
    use crate::dsl::printed::SiteGenesisRule::*;
    match policy {
        HealNearbyAvatars3 => t.push(
            write(Each, R::Life, Add)
                .n(3)
                .at(Scope::Nearby)
                .when("Avatar healing"),
        ),
        BanishDeadMinionsHeal => t.extend([
            Term::new(Each, Op::Transfer(R::Cemetery, R::Banished))
                .range(0, None)
                .when("dead minions in unprotected cemeteries"),
            write(Controller, R::Life, Add)
                .range(1, None)
                .branch(Branch::Success)
                .when("one heal for the total number of minions banished"),
        ]),
        BanishCemeteriesIfThreeDeadMinions => t.extend([
            read(Each, R::Cemetery, AtLeast)
                .n(3)
                .when("combined dead minion count"),
            Term::new(Each, Op::Transfer(R::Cemetery, R::Banished))
                .range(0, None)
                .when("all cards in unprotected cemeteries if condition holds"),
        ]),
    }
}

fn site_static(t: &mut Vec<Term>, policy: crate::dsl::printed::SiteStaticRule) {
    use crate::dsl::printed::SiteStaticRule::*;
    match policy {
        HalveHealing => t.extend([R::Life, R::Health].map(|resource| {
            continuous(write(Each, resource, Replace), Layer::Replacement)
                .when("halve healing amount, rounded down")
        })),
        EqualizeEarthFire | EqualizeAirWater => {
            let pair = if policy == EqualizeEarthFire {
                ["earth", "fire"]
            } else {
                ["air", "water"]
            };
            t.extend(pair.map(|element| {
                read(Controller, R::Threshold, Observe)
                    .read_at(ReadAt::BeforeEqualization).layer(Layer::Ability).when(element)
            }));
            t.extend(pair.map(|element| {
                continuous(write(Controller, R::Threshold, Replace), Layer::Ability)
                    .when(element)
                    .when(format!("maximum of {} and {}", pair[0], pair[1]))
            }));
        }
        EvilNoPowerHere => t.push(
            continuous(write(Each, R::Power, Set).n(0), Layer::Power)
                .at(Scope::Here)
                .when("Evil units"),
        ),
        KillBelowNearby => t.extend([
            write(Each, R::Existence, Remove)
                .at(Scope::Nearby)
                .when("minions below sites"),
            emit(Each, E::Death).branch(Branch::Success),
        ]),
        CastMinionDiscountOne | CastKnightNoThreshold => {
            let qualification = if policy == CastMinionDiscountOne {
                "minion cast"
            } else {
                "Knight, Sir or Dame minion cast"
            };
            t.push(
                continuous(write(Location, R::Site, Grant), Layer::Restriction)
                    .at(Scope::Here)
                    .when("available cast destination for either player")
                    .when(qualification),
            );
            let term = if policy == CastMinionDiscountOne {
                write(Any, R::CastCost, Add).n(-1)
            } else {
                write(Any, R::CastThreshold, Prevent).when("threshold requirement")
            };
            t.push(
                continuous(term, Layer::Restriction)
                    .at(Scope::Here)
                    .when(qualification),
            );
        }
    }
}

fn site_board(t: &mut Vec<Term>, policy: crate::dsl::printed::SiteBoardRule) {
    use crate::dsl::printed::SiteBoardRule::*;
    match policy {
        SilenceNearbyOtherSites | SilenceFrontSite => {
            let scope = if policy == SilenceNearbyOtherSites {
                Scope::Nearby
            } else {
                Scope::Forward
            };
            t.push(
                continuous(write(Location, R::Abilities, Remove), Layer::Ability)
                    .at(scope)
                    .when("eligible sites other than source"),
            );
        }
        FloodAdjacentOncePerTurn => t.extend([
            read(Source, R::Activation, Absent).when("unused on controller's turn"),
            read(Source, R::Control, Present).when("active site controlled by activating player"),
            read(Selected, R::Site, Present)
                .at(Scope::Adjacent)
                .when("existing adjacent site"),
            choice(Controller)
                .at(Scope::Adjacent)
                .branch(Branch::Optional),
            write(Source, R::Activation, Set)
                .until(Lifetime::Turn)
                .branch(Branch::Success),
            write(Selected, R::Water, Set)
                .at(Scope::Adjacent)
                .until(Lifetime::Turn)
                .branch(Branch::Success),
        ]),
        PunishNearbyAllyChange => t.extend([
            listen(Ally, E::Move)
                .at(Scope::Nearby)
                .when("nearby allied site moved by opponent"),
            listen(Ally, E::Destroy)
                .at(Scope::Nearby)
                .when("nearby allied site destroyed by opponent"),
            write(Opponent, R::Life, Add)
                .n(-1)
                .branch(Branch::PerItem)
                .when("per nearby allied site opponent modified"),
            write(Opponent, R::Life, Add)
                .n(-3)
                .branch(Branch::PerItem)
                .when("per nearby allied site opponent moved"),
            write(Opponent, R::Life, Add)
                .n(-7)
                .branch(Branch::PerItem)
                .when("per nearby allied site opponent destroyed"),
        ]),
        DamageOnNearbySitePlayed => t.extend([
            listen(Selected, E::SitePlay)
                .at(Scope::Nearby)
                .when("another site"),
            write(Any, R::Life, Add)
                .n(-2)
                .when("controller of the newly played site"),
        ]),
        SummonSkeletonOnAdjacentSitePlayed => t.extend([
            listen(Selected, E::SitePlay)
                .at(Scope::Adjacent)
                .when("another site"),
            write(Controller, R::Realm, Create)
                .n(1)
                .at(Scope::Adjacent)
                .when("Skeleton at newly played site"),
            emit(Selected, E::Summoned).branch(Branch::Success),
        ]),
    }
}

#[test]
fn immutable_permission_and_ordinary_site_rules_share_the_board_binding() {
    let cards = crate::catalogue();
    let project_board = |name: &str, key: &str| {
        let card = cards.iter().find(|c| c.name == name).unwrap();
        let slots = crate::catalog::instructions(card);
        let mut terms = Vec::new();
        project(&mut terms, RuleInput::fixture(card, &slots, &card.text, key, "site_board_rule"))
            .map(|_| terms.into_iter().map(|t| t.op).collect::<Vec<_>>())
    };
    assert!(project_board("Bedrock", "Static/0").unwrap().contains(&Op::Write(R::Movement, Prevent)));
    assert!(project_board("Bedrock", "Trigger/0").is_none());
    assert!(project_board("Boulevard of Bones", "Trigger/0").unwrap().contains(&Op::Emit(E::Summoned)));
}

#[test]
fn paid_genesis_binds_the_token_from_the_offer() {
    use crate::dsl::printed::PaidToken;
    let mut card = crate::catalogue().into_iter().find(|c| c.kind == "Site").unwrap();
    card.name = "Synthetic site".into();
    card.text = "Genesis → You may pay ① to summon a Frog token here.".into();
    let slots = crate::catalog::instructions(&card);
    assert_eq!(slots.paid_token, Some(PaidToken::Frog));
    let mut terms = Vec::new();
    project(&mut terms, RuleInput::fixture(&card, &slots, &card.text, "Genesis/0", "site_genesis")).unwrap();
    assert!(terms.iter().any(|term| term.op == Op::Write(R::Mana, Spend)
        && term.branch == Branch::Optional));
    assert!(terms.iter().any(|term| term.op == Op::Write(R::Realm, Create)
        && term.branch == Branch::Success && term.conditions.iter().any(|s| s == "Frog")));
    card.text = card.text.replace("Frog", "Unknown");
    assert!(crate::catalog::instructions(&card).paid_token.is_none());
}
