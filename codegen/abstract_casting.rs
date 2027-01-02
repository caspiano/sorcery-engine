use super::*;
use crate::catalog::core_plans as core;
use crate::catalog::{Bound, SiteFilter};
use crate::declarations::{CastPlace, CastRule, Population};
use core::ops::{CastReaction, CastResponse, CollectionAccessRule, CollectionEntry, DocumentCast};

pub(super) fn project(t: &mut Vec<Term>, input: RuleInput<'_>) -> Option<bool> {
    let RuleInput { card: c, slots, clause, key, binding, source } = input;
    match binding {
        "cast permissions" => {
            let Bound::Cast(rules) = source? else { return None };
            cast_permissions(t, rules);
        }
        "allows_spell" => spellcaster(t, slots.spell_restriction.as_ref()?),
        "alternate_minion_cost" if slots.printed.named_at(c, key, clause)
            == Some(crate::dsl::printed::NamedPermission::AlternateMinionCost) => {
            t.extend([
                read(Bearer, R::Keyword, Present)
                    .when("eligible Spellcaster bearing active source"),
                write(Bearer, R::CastCost, Set)
                    .n(crate::catalog::ALTERNATE_MINION_COST)
                    .layer(Layer::Ability)
                    .when("alternative base cost for a legal minion cast"),
                write(Bearer, R::CastThreshold, Prevent)
                    .layer(Layer::Ability)
                    .when("threshold bypass only for this alternate minion cast"),
            ]);
        }
        "casts_minion_from_cemetery" if c.has(crate::dsl::traits::Property::CastFromCemetery) => cemetery_cast(t),
        "required_cast_region" => {
            let region = match c.required_region()? {
                region @ ("underwater" | "underground" | "surface" | "void") => region,
                _ => return None,
            };
            t.push(
                read(Location, R::Region, Present)
                    .at(Scope::AtDestination)
                    .when(format!("required {region} cast destination")),
            );
            if c.has(crate::dsl::traits::Property::CastFromCemetery) {
                cemetery_cast(t);
            }
        }
        "casts_top_dragon_discount" => match key {
            "Static/0" => t.extend([
                read(Controller, R::Spellbook, Observe)
                    .at(Scope::Top)
                    .when("controller's start or main phase; source active"),
                Term::new(Controller, Op::Hidden).when("private view of own top spell"),
            ]),
            "Static/1" => t.extend([
                read(Controller, R::Spellbook, Present)
                    .at(Scope::Top)
                    .when("top spell is a Dragon; own main phase and source active"),
                read(Location, R::Location, Present)
                    .at(Scope::Here)
                    .when("cast Dragon at source's location"),
                write(Controller, R::CastCost, Add)
                    .n(-1)
                    .layer(Layer::Ability)
                    .when("Dragon cast from top spellbook here"),
                transfer(Controller, R::Spellbook, R::Realm, 1)
                    .at(Scope::Here)
                    .when("legal Dragon cast from the top spellbook"),
                emit(Controller, E::Cast).when("legal Dragon cast from top spellbook"),
            ].into_iter().chain(successful_ally_entry_here())),
            _ => return None,
        },
        "recasts_banished_dead_minion" => {
            t.extend([
                read(Source, R::Activation, Absent).when("unused this turn; Avatar active"),
                choice(Controller),
                read(Owner, R::Cemetery, Present).when("dead minion from either cemetery"),
                read(Controller, R::DeathsDoor, Present)
                    .read_at(ReadAt::BeforePayment)
                    .layer(Layer::Ability),
                write(Controller, R::CastCost, Set)
                    .n(0)
                    .layer(Layer::Ability)
                    .when("base cost only when Avatar is at Death's Door"),
                read(Controller, R::Mana, Observe)
                    .read_at(ReadAt::BeforePayment)
                    .local()
                    .when("legal cast payment including cemetery access"),
                write(Controller, R::Mana, Spend)
                    .when("successful cast payment and cemetery access"),
                transfer(Owner, R::Cemetery, R::Banished, 1).when("card copied by successful cast"),
                write(Source, R::Activation, Set).until(Lifetime::Turn),
                read(Selected, R::Form, Observe).local().when("copy source"),
                emit(Controller, E::Cast).when("declare copy using ordinary cast route"),
            ]);
            t.extend(summon(Ally).map(|term| term.when("temporary copy of banished minion")));
            t.extend(
                [write(Ally, R::Existence, Remove), transfer(Ally, R::Realm, R::Banished, 1)].map(|x| {
                    x.branch(Branch::Delayed)
                        .when("temporary copy banished once entry and Genesis resolve")
                }),
            );
        }
        "depth_cast" => {
            let (target, op) = slots.printed.depth_cast?.op;
            if !matches!(op, Operand::DepthTarget(_) | Operand::DepthSite(_)) {
                return None;
            }
            t.extend([
                choice(Controller),
                read(Selected, R::Targetable, Present).when(format!("{target:?}")),
            ]);
            return Some(operand(t, op));
        }
        "NextCast" => {
            let Bound::NextCast(filter) = source? else { return None };
            let condition = match filter {
                SiteFilter::Beast => "next Beast cast here",
                SiteFilter::Evil => "next Evil cast here",
            };
            t.extend([
                write(Source, R::Activation, Set)
                    .until(Lifetime::Turn)
                    .when(condition),
                write(Any, R::CastCost, Add)
                    .n(-1)
                    .at(Scope::Here)
                    .until(Lifetime::Turn)
                    .when(condition),
                write(Any, R::CastThreshold, Prevent)
                    .at(Scope::Here)
                    .until(Lifetime::Turn)
                    .when(condition),
                write(Source, R::Activation, Clear)
                    .at(Scope::Here)
                    .when("consume grant only for matching successful cast"),
            ]);
        }
        "document_cast" => document(t, core::bind(c, core::DOCUMENT_CAST)?.3),
        "cast_reaction" => reaction(t, core::bind(c, core::CAST_REACTION)?.3),
        "cast_response" => return response(t, core::bind(c, core::CAST_RESPONSE)?.3, key),
        "collection_access" => access(t, core::bind(c, core::COLLECTION_ACCESS)?.3, key)?,
        "collection_entry" => {
            let CollectionEntry::CastAlphaBeastHere {
                disable_until_next_start,
            } = core::bind(c, core::COLLECTION_ENTRY)?.3;
            collection_minion(t, "eligible alpha-printing Beast", "surface of source site");
            if disable_until_next_start {
                t.push(
                    write(Ally, R::Disabled, Set)
                        .at(Scope::Here)
                        .until(Lifetime::NextTurn)
                        .when("newly cast Beast disabled until controller's next start"),
                );
            }
        }
        "collection_genesis" => {
            let plan = slots.collection.filter(|_| clause == c.text)?;
            for (element,n) in crate::catalog::ELEMENTS.into_iter().zip(plan.thresholds) {
                if n > 0 {
                    t.push(
                        read(Controller, R::Threshold, AtLeast)
                            .n(n as i32)
                            .when(format!("{element} site Genesis requirement")),
                    );
                }
            }
            collection_minion(
                t,
                &plan.choices.join(" or "),
                "surface of live unsilenced source site",
            );
        }
        _ => return None,
    }
    Some(true)
}

fn cast_place(t: &mut Vec<Term>, place: CastPlace) {
    use CastPlace::*;
    let site = |when: &'static str| read(Location, R::Site, Present).at(Scope::AtDestination).when(when);
    let term = match place {
        AnySite => site("any site"),
        EliteOrUniqueSite => site("Elite or Unique site"),
        UnderAnySite => site("underground or underwater beneath any site"),
        WaterSite => read(Location, R::Water, Present).at(Scope::AtDestination).when("water site"),
        Corner => read(Location, R::Location, Present).at(Scope::AtDestination).when("corner"),
        OuterColumn => read(Location, R::Location, Present).at(Scope::AtDestination).when("outer column"),
        Void => read(Location, R::Region, Present).at(Scope::AtDestination).when("void"),
        WithoutNearbyAllies => read(Ally, R::Existence, Absent).at(Scope::Nearby).when("no allies near proposed destination"),
        SiteWithoutEnemies => {
            t.push(site("any site"));
            read(Enemy, R::Location, Absent).at(Scope::AtDestination)
        }
        AlliedSiteWithEnemy => {
            t.push(site("allied site"));
            read(Enemy, R::Location, Present).at(Scope::AtDestination)
        }
    };
    t.push(term);
}

fn cast_permissions(t: &mut Vec<Term>, rules: &[CastRule]) {
    use CastRule::*;
    for &rule in rules {
        match rule {
            ReplaceAvatar => t.extend([
                read(Location, R::Location, Present)
                    .at(Scope::AtDestination)
                    .when("controller's current Avatar location"),
                read(Controller, R::Life, Observe).when("inherit current Avatar's life"),
                write(Controller, R::Existence, Remove).when("previous Avatar replaced"),
                transfer(Owner, R::Realm, R::Banished, 1)
                    .when("previous Avatar's physical card if not a token"),
                write(Source, R::Form, Set).when("becomes controller's Avatar"),
                write(Source, R::Life, Set)
                    .when("inherit life and Death’s Door state from previous Avatar"),
            ]),
            SummonEvil => t.extend([
                read(Source, R::Activation, Absent).when("unused during controller's turn"),
                choice(Controller).branch(Branch::Optional),
                read(Controller, R::Hand, Present).when("Evil minion"),
                read(Location, R::Site, Present)
                    .at(Scope::Adjacent)
                    .when("legal adjacent site"),
                write(Source, R::Activation, Set).until(Lifetime::Turn),
                transfer(Controller, R::Hand, R::Realm, 1).at(Scope::Adjacent),
                emit(Ally, E::Summoned)
                    .at(Scope::Adjacent)
                    .branch(Branch::Success),
                emit(Ally, E::Genesis)
                    .at(Scope::Adjacent)
                    .branch(Branch::Success),
            ]),
            To { place, may, must } => {
                cast_place(t, place);
                if may {
                    t.push(write(Source, R::Location, Grant).at(Scope::AtDestination).when("added cast destinations"));
                }
                if must {
                    t.push(write(Source, R::Location, Prevent).at(Scope::AtDestination).when("any other cast destination"));
                }
            }
            Discount(population, amount) => {
                let (subject, scope, condition) = match population {
                    Population::HereOrAdjacent => (
                        Each,
                        Scope::Unspecified,
                        "each unit here or in an adjacent square",
                    ),
                    Population::EnemiesInWaterBody => {
                        t.push(
                            read(Location, R::Region, Present)
                                .at(Scope::AtDestination)
                                .when("must be cast submerged"),
                        );
                        (
                            Enemy,
                            Scope::Region,
                            "each enemy in destination's body of water",
                        )
                    }
                };
                t.extend([
                    read(subject, R::Location, Observe)
                        .at(scope)
                        .when(condition),
                    write(Controller, R::CastCost, Add)
                        .n(-i32::from(amount))
                        .at(scope)
                        .branch(Branch::PerItem)
                        .when(condition),
                ]);
            }
        }
    }
}

fn spellcaster(t: &mut Vec<Term>, rule: &crate::catalog::SpellRestriction) {
    t.push(
        write(Source, R::Keyword, Grant)
            .layer(Layer::Ability)
            .when("Spellcaster"),
    );
    if !rule.permitted.is_empty() {
        t.push(
            read(Selected, R::PrintedThreshold, Present).read_at(ReadAt::BeforePayment).local()
                .when(format!(
                    "chosen spell has a positive printed threshold in at least one of {}",
                    rule.permitted.join(", ")
                )),
        );
    }
    if let Some(excluded) = rule.excluded {
        t.push(
            read(Selected, R::PrintedThreshold, Absent).read_at(ReadAt::BeforePayment).local()
                .when(format!("no printed {excluded} threshold")),
        );
    }
    if let Some(rarity) = rule.rarity {
        t.push(
            read(Selected, R::Type, Absent).read_at(ReadAt::BeforePayment).local()
                .when(format!("excluded spell rarity {rarity}")),
        );
    }
}

fn cemetery_cast(t: &mut Vec<Term>) {
    t.extend([
        read(Controller, R::Cemetery, Present).when("this minion in own cemetery"),
        read(Controller, R::Mana, Observe)
            .when("ordinary minion cast payment and cemetery access cost"),
        write(Controller, R::Mana, Spend)
            .when("ordinary minion cast payment and cemetery access cost"),
        transfer(Controller, R::Cemetery, R::Realm, 1)
            .when("legal minion cast instead of casting from hand"),
        emit(Controller, E::Cast).when("legal minion cast from cemetery"),
        emit(Source, E::Summoned).branch(Branch::Success),
        emit(Source, E::Genesis).branch(Branch::Success),
    ]);
}

fn document(t: &mut Vec<Term>, rule: DocumentCast) {
    t.extend([
        read(Source, R::Activation, Absent)
            .when("unused on controller's turn; active artifact held by caster"),
        choice(Controller).branch(Branch::Optional),
        read(Controller, R::Mana, Observe).when("chosen spell's cost and any access payment"),
        read(Controller, R::Threshold, Observe).when("chosen spell's ordinary threshold"),
        write(Controller, R::Mana, Spend).when("legal chosen cast"),
        write(Source, R::Activation, Set)
            .until(Lifetime::Turn)
            .when("consume document cast use"),
    ]);
    match rule {
        DocumentCast::OnceCastDeadAsUndeadBanishOnDeath { spellcaster_bearer } => {
            t.extend([
                read(Bearer, R::Keyword, Present).when(format!(
                    "caster must be bearer; Spellcaster required: {spellcaster_bearer}"
                )),
                transfer(Owner, R::Cemetery, R::Realm, 1).when("cast chosen dead minion"),
                emit(Bearer, E::Cast).when("forward minion cast from cemetery"),
                write(Ally, R::Type, Replace).when("enters as Undead"),
                emit(Ally, E::Summoned).branch(Branch::Success),
                emit(Ally, E::Genesis).branch(Branch::Success),
                transfer(Ally, R::Realm, R::Banished, 1)
                    .branch(Branch::Delayed)
                    .when("if summoned Undead dies"),
            ]);
        }
        DocumentCast::OnceCastCollectionMagicAtEnemyCaster { location, site } => {
            t.extend([
                read(Controller, R::Collection, Present).when("eligible Magic"),
                read(Enemy, R::Targetable, Present)
                    .when(format!("enemy Spellcaster; their location allowed: {location}, their site allowed: {site}")),
                write(Controller, R::Collection, Remove).n(1).when("legal selected Magic cast"),
                emit(Bearer, E::Cast).when("forward chosen Magic to ordinary spell resolver"),
            ]);
        }
    }
}

fn reaction(t: &mut Vec<Term>, rule: CastReaction) {
    use CastReaction::*;
    match rule {
        CasterLoses { elite, unique } => {
            t.push(Term::new(Any, Op::Listen(E::Cast)).when("Elite or Unique spell cast"));
            t.extend([(elite, "Elite"), (unique, "Unique")].map(|(n, rarity)| {
                write(Any, R::Life, Add)
                    .n(-i32::from(n))
                    .when(format!("caster's player on {rarity} spell"))
            }));
        }
        NearbyAvatarLoss { per_spell } => t.extend([
            Term::new(Any, Op::Listen(E::Cast))
                .at(Scope::Nearby)
                .when("nearby Avatar casts spell"),
            read(Any, R::Counter, Observe).when("number of spells cast by that Avatar this turn"),
            write(Any, R::Life, Add)
                .n(-i32::from(per_spell))
                .branch(Branch::PerItem)
                .when("that Avatar loses life per spell they cast this turn"),
        ]),
        MayRepeatRiverGenesis { diagonal } => t.extend([
            Term::new(Source, Op::Listen(E::Cast)),
            choice(Controller).branch(Branch::Optional),
            read(Location, R::Site, Present)
                .at(Scope::Nearby)
                .when(format!("River; diagonal: {diagonal}")),
            emit(Location, E::Genesis)
                .at(Scope::Nearby)
                .branch(Branch::Optional)
                .when("repeat selected River's Genesis"),
        ]),
        EnemyMagicApproachStrike { diagonal_strike } => {
            t.push(Term::new(Enemy, Op::Listen(E::Cast)).when("enemy Magic cast"));
            t.extend(
                forced_step(Source)
                    .map(|term| term.when("one legal step toward enemy Magic caster")),
            );
            t.push(emit(Source, E::Strike).at(Scope::Adjacent).when(format!(
                "against caster if adjacent after step; diagonal strike: {diagonal_strike}"
            )));
        }
        BearerMayDamageNearby {
            damage: amount,
            heal,
        } => {
            t.extend([
                Term::new(Bearer, Op::Listen(E::Cast)),
                choice(Controller).branch(Branch::Optional),
                read(Selected, R::Targetable, Present)
                    .at(Scope::Nearby)
                    .when("visible eligible unit"),
                write(Selected, R::Ward, Clear).when("enemy target's Ward prevents effect"),
            ]);
            t.extend(damage(Selected, amount.into()).map(|term| {
                term.branch(Branch::Optional)
                    .when("selected nearby unit if Ward did not cancel")
            }));
            t.extend([
                read(Selected, R::SettledDamage, Present)
                    .branch(Branch::Success)
                    .when("damage actually settled on the selected recipient"),
                write(Controller, R::Life, Add)
                    .n(heal)
                    .branch(Branch::Success)
                    .when("damage settled on the selected recipient"),
            ]);
        }
    }
}

fn response(t: &mut Vec<Term>, rule: CastResponse, key: &str) -> Option<bool> {
    use CastResponse::*;
    match (rule, key) {
        (
            CopyNearbyMagic {
                once_per_turn,
                diagonal,
            },
            "Trigger/0",
        ) => {
            t.push(
                Term::new(Any, Op::Listen(E::Cast))
                    .at(Scope::Nearby)
                    .when(format!(
                        "Magic declaration near active Orb in an overlapping region; diagonal: {diagonal}"
                    )),
            );
            if once_per_turn {
                t.extend([
                    read(Source, R::Activation, Absent).when("unused this turn"),
                    write(Source, R::Activation, Set).until(Lifetime::Turn),
                ]);
            }
            t.push(
                choice(Any)
                    .branch(Branch::Optional)
                    .when("original spell controller may choose new legal targets for the copy"),
            );
            t.push(
                Term::new(Any, Op::ResolveCopiedMagic)
                    .branch(Branch::Success)
                    .when("resolve captured Magic from the live Orb's location and region")
                    .when(
                        "use captured legal targets or new legal targets chosen by original caster",
                    ),
            );
        }
        (WardSingleChosenAlliedMinion { bearer_only }, "CastReaction/0") => t.extend([
            Term::new(Bearer, Op::Listen(E::Cast))
                .when(format!("Magic cast; bearer required: {bearer_only}")),
            write(Ally, R::Ward, Set).when("sole chosen unit target is allied minion"),
        ]),
        (BeastOrFaerieOnAffectedSite { spells, .. }, "CastReaction/0") => {
            t.push(
                Term::new(Controller, Op::Listen(E::Cast))
                    .when("Beast or Faerie cast to affected site"),
            );
            t.extend(draw(Controller, spells as i32));
        }
        (
            BeastOrFaerieOnAffectedSite {
                dispel_on_attack: true,
                ..
            },
            "Trigger/0",
        ) => t.extend([
            Term::new(Location, Op::Listen(E::Attack)).when("successful attack on affected site"),
            write(Source, R::Existence, Remove).when("dispel source aura"),
            transfer(Owner, R::Realm, R::Cemetery, 1).when("dispel physical source aura"),
        ]),
        _ => return None,
    }
    Some(true)
}

fn access(t: &mut Vec<Term>, rule: CollectionAccessRule, key: &str) -> Option<()> {
    use CollectionAccessRule::*;
    match (rule, key) {
        (Tax { mana }, "Static/0") => {
            for zone in [R::Collection, R::Cemetery] {
                t.extend([
                    read(Any, zone, Observe).when("attempt to access zone while tax source active"),
                    read(Any, R::Mana, AtLeast)
                        .n(mana)
                        .when("additional zone access tax"),
                    write(Any, R::Mana, Spend)
                        .n(mana)
                        .when("successful zone access where tax applies"),
                ]);
            }
        }
        (RipToDraw { require_control }, "Activated/0") => t.extend([
            read(Source, R::Control, Present)
                .when(format!("require control of source: {require_control}")),
            choice(Owner)
                .branch(Branch::Optional)
                .when("owner may concede if different from activator"),
            write(Controller, R::Victory, Set).when("different artifact owner concedes"),
            choice(Controller)
                .branch(Branch::Optional)
                .when("pay collection access tax if due"),
            write(Controller, R::Mana, Spend).when("confirmed access tax for collection draw"),
            transfer(Source, R::Realm, R::Banished, 1)
                .when("rip source after owner and payment choice"),
            choice(Controller).when("choose card if access paid and collection nonempty"),
            transfer(Controller, R::Collection, R::Hand, 1)
                .when("draw from collection if authorized"),
            emit(Controller, E::Draw).n(1).when("draw from collection if authorized"),
            Term::new(Controller, Op::Hidden)
                .when("chosen card enters hand with its card back revealed"),
        ]),
        (SacrificeHereCast { submerged, minion }, "Activated/0") => {
            t.extend([
                read(Ally, R::Existence, Present)
                    .at(Scope::Here)
                    .when("eligible allied minion can be sacrificed"),
                choice(Controller),
                emit(Ally, E::Sacrifice)
                    .at(Scope::Here)
                    .when("offering on committed cast"),
                write(Ally, R::Existence, Remove)
                    .at(Scope::Here)
                    .when("sacrifice chosen offering"),
                emit(Ally, E::Death)
                    .at(Scope::Here)
                    .when("sacrificed offering"),
            ]);
            collection_minion(
                t,
                minion.name(),
                if submerged {
                    "submerged at source's site"
                } else {
                    "source's site"
                },
            );
        }
        (SummonAtAvatar { minion, count, .. }, "Cast/0") => t.extend([
            read(Controller, R::Collection, Present)
                .when(format!("{} available from collection or Limited supply", minion.name())),
            read(Location, R::Region, Present)
                .at(Scope::Here)
                .when("controller's Avatar at a legal surface destination"),
            choice(Controller)
                .branch(Branch::Optional)
                .when("pay collection access tax if due"),
            write(Controller, R::Mana, Spend).when("confirmed access tax for collection summon"),
            transfer(Controller, R::Collection, R::Realm, 1)
                .range(0, Some(count.into()))
                .at(Scope::Here)
                .when("available copies at controller's Avatar location"),
            write(Ally, R::Existence, Create)
                .range(0, Some(count.into()))
                .at(Scope::Here)
                .when(format!("{} at controller's Avatar location", minion.name())),
            emit(Ally, E::Summoned)
                .range(0, Some(count.into()))
                .branch(Branch::Success),
            emit(Ally, E::Genesis)
                .range(0, Some(count.into()))
                .branch(Branch::Success),
        ]),
        (
            SummonAtAvatar {
                count,
                charge: true,
                minion,
            },
            "Cast/1",
        ) => t.push(
            write(Ally, R::Keyword, Grant)
                .range(0, Some(count.into()))
                .until(Lifetime::Turn)
                .when(format!("Charge for each successful summon of {}", minion.name())),
        ),
        (NewSiteDrain { heal, loss }, "Triggered/0" | "Triggered/1") => {
            let (mover, condition) = if key == "Triggered/0" {
                (Bearer, "bearer stops while carrying the flame")
            } else {
                (Source, "loose flame ends an action at a different square")
            };
            t.extend([
                Term::new(mover, Op::Listen(E::Move)).when(condition),
                read(Location, R::Site, Present)
                    .at(Scope::Here)
                    .when("non-Rubble site"),
                read(Source, R::Counter, Absent).when("unvisited site occurrence"),
                write(Source, R::Counter, Set).when("record this site occurrence as visited"),
                write(Controller, R::Life, Add)
                    .n(heal)
                    .when("new site stop"),
                write(Opponent, R::Life, Add)
                    .n(-i32::from(loss))
                    .when("new site stop"),
            ]);
        }
        _ => return None,
    }
    Some(())
}

fn collection_minion(t: &mut Vec<Term>, minion: &str, destination: &str) {
    t.extend([
        choice(Controller)
            .branch(Branch::Optional)
            .when("select legal cast or decline"),
        read(Controller, R::Collection, Present)
            .when(format!("{minion}; Limited supply may replace collection")),
        read(Location, R::Location, Present)
            .at(Scope::Here)
            .when(destination),
        read(Controller, R::Mana, Observe)
            .when("normal casting costs and collection access payment"),
        read(Controller, R::Threshold, Observe)
            .when("selected minion's threshold unless waived by ordinary cast rules"),
        write(Controller, R::Mana, Spend).when("successful cast and collection access payment"),
        transfer(Controller, R::Collection, R::Realm, 1)
            .at(Scope::Here)
            .when("successful cast consumes physical collection card except in Limited"),
        emit(Controller, E::Cast)
            .branch(Branch::Optional)
            .when("legal chosen cast"),
        write(Ally, R::Existence, Create)
            .at(Scope::Here)
            .when("selected minion actually enters"),
    ].into_iter().chain(successful_ally_entry_here()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combined_spell_restrictions_share_the_bound_operands() {
        let mut card = crate::catalogue().into_iter().find(|c| c.name == "Frost Elemental").unwrap();
        card.keywords["spellcasterExclude"] = "fire".into();
        card.keywords["spellcasterExcludeRarity"] = "Elite".into();
        let slots = crate::catalog::instructions(&card);
        let rule = slots.spell_restriction.as_ref().unwrap();
        assert_eq!(rule.emit(), "(spell.thresholds.air > 0 || spell.thresholds.water > 0) && (spell.thresholds.fire == 0) && (spell.rarity != Rarity::Elite)");

        let mut terms = Vec::new();
        spellcaster(&mut terms, rule);
        let filters: Vec<_> = terms.iter().filter(|t| matches!(t.op, Op::Read(..))).collect();
        assert_eq!(filters.len(), 3);
        assert!(filters.iter().all(|t| t.local_read && t.read_at == Some(ReadAt::BeforePayment)));
        assert_eq!(filters[0].op, Op::Read(R::PrintedThreshold, Present));
        assert_eq!(filters[1].op, Op::Read(R::PrintedThreshold, Absent));
        let conditions = terms.iter().flat_map(|t| &t.conditions).collect::<Vec<_>>();
        for fragment in ["air, water", "no printed fire threshold", "excluded spell rarity Elite"] {
            assert!(conditions.iter().any(|text| text.contains(fragment)));
        }
        card.kind = "Site".into();
        assert!(crate::catalog::instructions(&card).spell_restriction.is_none());
    }

    #[test]
    fn collection_summon_and_followup_share_the_declared_target() {
        let rule = CollectionAccessRule::SummonAtAvatar {
            minion: crate::catalog::OutputCard::HorribleHybrids, count: 3, charge: true,
        };
        for key in ["Cast/0", "Cast/1"] {
            let mut terms = Vec::new();
            access(&mut terms, rule, key).unwrap();
            let conditions: Vec<_> = terms.iter().flat_map(|term| &term.conditions).collect();
            assert!(conditions.iter().any(|text| text.contains("Horrible Hybrids")));
            assert!(!conditions.iter().any(|text| text.contains("Hellhound")));
            assert!(terms.iter().any(|term| term.quantity.is_some_and(|n| n.max == Some(3))));
        }
    }

    #[test]
    fn orb_resolves_captured_magic_without_declaring_another_cast() {
        let mut terms = Vec::new();
        let rule = CastResponse::CopyNearbyMagic {
            once_per_turn: true,
            diagonal: false,
        };
        assert_eq!(response(&mut terms, rule, "Trigger/0"), Some(true));
        assert!(terms.iter().any(|term| term.op == Op::Listen(E::Cast)));
        assert!(terms.iter().any(|term| term.op == Op::ResolveCopiedMagic));
        assert!(
            !terms
                .iter()
                .any(|term| matches!(term.op, Op::Emit(E::Cast) | Op::Write(R::Abilities, Grant)))
        );
    }

    #[test]
    fn flame_uses_the_corresponding_carried_or_loose_stop_route() {
        let rule = CollectionAccessRule::NewSiteDrain { heal: 2, loss: 3 };
        for (key, mover) in [("Triggered/0", Bearer), ("Triggered/1", Source)] {
            let mut terms = Vec::new();
            assert_eq!(access(&mut terms, rule, key), Some(()));
            let movement = terms
                .iter()
                .find(|term| term.op == Op::Listen(E::Move))
                .unwrap();
            assert_eq!(movement.role, mover);
            assert!(terms.iter().any(|term| term.role == Opponent
                && term.op == Op::Write(R::Life, Add)
                && term.quantity
                    == Some(Bounds {
                        min: -3,
                        max: Some(-3)
                    })));
        }
    }

    #[test]
    fn cast_destination_and_price_follow_the_typed_rule_operands() {
        let mut terms = Vec::new();
        cast_permissions(
            &mut terms,
            &[
                CastRule::To { place: CastPlace::WithoutNearbyAllies, may: true, must: true },
                CastRule::Discount(Population::EnemiesInWaterBody, 3),
            ],
        );
        assert!(terms.iter().any(|term| {
            term.role == Ally
                && term.op == Op::Read(R::Existence, Absent)
                && term.scope == Scope::Nearby
        }));
        assert!(terms.iter().any(|term| {
            term.op == Op::Write(R::CastCost, Add)
                && term.quantity
                    == Some(Bounds {
                        min: -3,
                        max: Some(-3),
                    })
        }));
    }

    #[test]
    fn collection_genesis_preserves_decline_and_guards_the_ordinary_cast() {
        let mut terms = Vec::new();
        collection_minion(&mut terms, "test minion", "source site");
        assert!(
            terms
                .iter()
                .any(|term| term.op == Op::Choice && term.branch == Branch::Optional)
        );
        assert!(
            terms
                .iter()
                .any(|term| term.op == Op::Read(R::Threshold, Observe))
        );
        assert!(
            terms
                .iter()
                .any(|term| term.op == Op::Emit(E::Genesis) && term.branch == Branch::Success)
        );
    }
}
