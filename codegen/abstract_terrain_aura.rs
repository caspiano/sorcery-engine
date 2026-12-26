use super::*;
use crate::catalog::{
    REACTIVATE_DESERT_GENESIS_TEXT, SEASONAL_RIVER_CLAUSE, aura_duration,
    temp_genesis_affinity_rule,
};

pub(super) fn project(
    t: &mut Vec<Term>,
    c: &Card,
    clause: &str,
    key: &str,
    binding: &str,
) -> Option<bool> {
    match binding {
        "aura_behavior" => {
            if let Some(&(_, _, policy)) = d::AURA_BEHAVIORS
                .iter()
                .find(|&&(kind, text, _)| c.kind == kind && crate::catalog::aura_matches(c, text))
            {
                behavior(t, policy, key);
            } else if key == "StartOfTurn/0"
                && d::PRINTED_RULES.iter().any(|&(method, kind, text)| {
                    method == "erupts_at_turn_start" && c.kind == kind && c.text == text
                })
            {
                eruption(t, [5, 3, 1]);
            } else {
                return None;
            }
        }
        "aura_duration" => {
            let turns = aura_duration(c)?;
            t.extend([
                listen(Controller, E::End).when("only this aura controller's turns"),
                write(Source, R::Expiry, Add)
                    .n(1)
                    .when("increment completed turns"),
                read(Source, R::Expiry, AtLeast).n(turns),
                write(Source, R::Existence, Remove)
                    .branch(Branch::Success)
                    .when("duration reached and expiry ability, if any, resolves"),
                transfer(Owner, R::Realm, R::Cemetery, 1)
                    .branch(Branch::Success)
                    .when("this physical aura"),
            ]);
        }
        "start_destroy_aura" => {
            let &(_, _, policy) = d::START_DESTROY_AURAS
                .iter()
                .find(|&&(kind, text, _)| c.kind == kind && c.text == text)?;
            let (victims, artifacts, flood) = match policy {
                "SurfaceMinionsAndSites" => (Some("surface minions"), false, false),
                "AllAndArtifacts" => (Some("minions sharing the aura's surface or void locations"), true, false),
                "DestroyFloodSubmerge" => (None, false, true),
                _ => return None,
            };
            if let Some(victims) = victims {
                t.extend([
                    write(Each, R::Existence, Remove)
                        .at(Scope::Here)
                        .when(victims),
                    emit(Each, E::Death)
                        .at(Scope::Here)
                        .branch(Branch::Success)
                        .when(victims),
                ]);
            }
            if artifacts {
                t.push(
                    transfer(Owner, R::Realm, R::Cemetery, 1)
                        .at(Scope::Here)
                        .branch(Branch::PerItem)
                        .when("physical artifacts and overlapping auras here"),
                );
            }
            t.extend([
                write(Location, R::Site, Replace)
                    .at(Scope::Here)
                    .when("Rubble after site destruction"),
                emit(Location, E::Destroy).branch(Branch::Success),
                transfer(Owner, R::Realm, R::Cemetery, 1)
                    .at(Scope::Here)
                    .branch(Branch::PerItem)
                    .when("physical site card or minion card after destruction where applicable"),
            ]);
            if flood {
                t.extend([write(Location, R::Water, Set)
                    .at(Scope::Here)
                    .when("flood resulting Rubble")]);
                submerge(t, "surface occupants on the flooded sites");
            }
            dispel(t, "after resolving destruction", Branch::Always);
        }
        "water_aura_rule" => {
            let &(_, _, policy) = d::WATER_AURA_RULES
                .iter()
                .find(|&&(kind, text, _)| c.kind == kind && c.text == text)?;
            match policy {
                "AtlanteanFate" if key.starts_with("Genesis/") => {
                    submerge(t, "surface minions and artifacts at affected water sites");
                }
                "AtlanteanFate" => t.extend([
                    continuous(write(Location, R::Water, Set), Layer::Ability)
                        .at(Scope::Here)
                        .when("affected non-Ordinary sites"),
                    continuous(write(Location, R::Threshold, Replace), Layer::Ability)
                        .at(Scope::Here)
                        .when("Water only from affected non-Ordinary sites"),
                    continuous(write(Location, R::Abilities, Remove), Layer::Ability)
                        .at(Scope::Here)
                        .when("other abilities of affected non-Ordinary sites"),
                ]),
                "Flood" => t.push(
                    continuous(write(Location, R::Water, Set), Layer::Ability)
                        .at(Scope::Here)
                        .when("affected sites"),
                ),
                "Drought" => t.extend([
                    continuous(write(Location, R::Water, Clear), Layer::Ability)
                        .at(Scope::Here)
                        .when("affected sites"),
                    continuous(write(Location, R::Threshold, Prevent), Layer::Ability)
                        .at(Scope::Here)
                        .when("water contribution from affected sites"),
                ]),
                _ => return None,
            }
        }
        "aura_field_rule" | "aura_summon_rule" => {
            let rules = if binding == "aura_field_rule" {
                d::AURA_FIELD_RULES
            } else {
                d::AURA_SUMMON_RULES
            };
            let &(_, _, policy) = rules.iter().find(|&&(kind, text, _)| {
                c.kind == kind && (c.text == text || c.text.lines().any(|line| line == text))
            })?;
            let filter = match policy {
                "AlliedEarthBuff" => "Earth minions",
                "AlliedFireBuff" => "Fire minions",
                "AlliedEvilBuff" => "Evil minions",
                "SummonAnyMinion" => "minions",
                "MidsummerFaerieMortal" => "Mortals and Faeries",
                _ => return None,
            };
            if binding == "aura_summon_rule" {
                t.push(
                    continuous(write(Location, R::Site, Grant), Layer::Restriction)
                        .at(Scope::Here)
                        .when("controller may summon to affected sites")
                        .when(filter),
                );
            } else if policy == "MidsummerFaerieMortal" {
                if key.starts_with("Static/") {
                    t.extend([
                        continuous(write(Each, R::Disabled, Set), Layer::Ability)
                            .at(Scope::Here)
                            .when("Mortals"),
                        read(Each, R::Type, Observe)
                            .at(Scope::Here)
                            .when("Mortals counted"),
                        continuous(write(Each, R::Power, Add).n(1), Layer::Power)
                            .at(Scope::Here)
                            .branch(Branch::PerItem)
                            .when("Faeries gain power per Mortal"),
                    ]);
                } else {
                    t.push(
                        read(Each, R::Type, Absent)
                            .at(Scope::Here)
                            .when("no Faeries"),
                    );
                    dispel(t, "when no Faeries are present", Branch::Success);
                }
            } else {
                t.push(
                    continuous(write(Ally, R::Power, Add).n(1), Layer::Power)
                        .at(Scope::Here)
                        .when(filter),
                );
            }
        }
        "single_site_placement" => {
            let &(_, _, policy) = d::SINGLE_SITE_PLACEMENTS
                .iter()
                .find(|&&(kind, text, _)| c.kind == kind && c.text == text)?;
            let qualifier = match policy {
                "EliteOrUniqueSite" => "Elite or Unique site",
                "OrdinaryOrExceptionalSite" => "Ordinary or Exceptional site",
                "EmptyVoid" => "empty void square",
                "NearbySite" => "nearby site",
                "AnySite" => "site",
                _ => return None,
            };
            t.extend([
                choice(Controller).when(qualifier),
                read(
                    Location,
                    R::Site,
                    if policy == "EmptyVoid" {
                        Absent
                    } else {
                        Present
                    },
                )
                .when(qualifier),
                write(Source, R::Location, Set)
                    .n(1)
                    .when("one affected square"),
            ]);
        }
        "terrain_power" => {
            use layers::ops::TerrainPower::*;
            let rule = layers::contributions(c).find_map(|(printed, rule)| match rule {
                layers::Rule::Terrain(rule) if printed == clause => Some(rule),
                _ => None,
            })?;
            let (resource, scope, selector) = match rule {
                VoidInRow => (R::Region, Scope::Horizontal, "void in unit's row"),
                BodyOfWater => (R::Water, Scope::Region, "sites in connected body of water"),
                SpanOfLand => (R::Site, Scope::Region, "sites in connected span of land"),
                AdjacentSites => (R::Site, Scope::Adjacent, "adjacent sites"),
                NearbyEarthSites => (R::Threshold, Scope::Nearby, "Earth sites"),
            };
            t.extend([
                read(Location, resource, Observe).at(scope).when(selector),
                continuous(write(Source, R::Power, Add).n(1), Layer::Power)
                    .branch(Branch::PerItem)
                    .when(selector),
            ]);
        }
        "is_seasonal_river"
            if c.kind == "Site" && clause == SEASONAL_RIVER_CLAUSE && c.clause(clause) =>
        {
            t.extend([
                read(Controller, R::Spellbook, Observe).n(1).at(Scope::Top),
                Term::new(Controller, Op::Reveal).when("private view of top spell"),
                choice(Controller).branch(Branch::Optional),
                write(Controller, R::DeckOrder, Reorder)
                    .n(1)
                    .branch(Branch::Optional)
                    .when("move viewed top spell to bottom"),
            ])
        }
        "reactivates_desert_genesis"
            if c.kind == "Site" && clause == REACTIVATE_DESERT_GENESIS_TEXT && c.clause(clause) =>
        {
            t.extend([
                read(Ally, R::Type, Present)
                    .at(Scope::Nearby)
                    .when("Desert site"),
                emit(Ally, E::Genesis)
                    .at(Scope::Nearby)
                    .branch(Branch::PerItem)
                    .when("each nearby allied Desert"),
            ]);
        }
        "temporary_genesis_affinity" if c.text == clause => {
            let value = temp_genesis_affinity_rule(c)?;
            for (element,n) in crate::catalog::ELEMENTS.into_iter().zip(value) {
                if n > 0 {
                    t.push(
                        write(Controller, R::Threshold, Add)
                            .n(n as i32)
                            .until(Lifetime::Turn)
                            .when(element),
                    );
                }
            }
        }
        _ => return None,
    }
    Some(true)
}

fn dispel(t: &mut Vec<Term>, condition: &str, branch: Branch) {
    t.extend([
        write(Source, R::Existence, Remove)
            .when(condition)
            .branch(branch),
        transfer(Owner, R::Realm, R::Cemetery, 1)
            .when("physical aura")
            .when(condition)
            .branch(branch),
    ]);
}

fn behavior(t: &mut Vec<Term>, policy: d::AuraBehaviorSpec, key: &str) {
    use d::AuraBehaviorSpec::*;
    match policy {
        CombatShield if key.starts_with("Static/") => t.push(
            continuous(write(Each, R::Attack, Prevent), Layer::Restriction)
                .at(Scope::Here)
                .when("attacks or interceptions against affected sites or surface units atop them"),
        ),
        CombatShield => {
            t.push(listen(Controller, E::Start));
            dispel(t, "at controller's turn start", Branch::Always);
        }
        EntangleTerrain => t.extend([
            continuous(write(Each, R::Keyword, Remove), Layer::Ability)
                .at(Scope::Here)
                .when("Airborne for minions"),
            continuous(write(Each, R::Keyword, Grant), Layer::Ability)
                .at(Scope::Here)
                .when("Immobile for minions"),
        ]),
        SummonThenStrikeOnExpiry if key == "Trigger/1" => t.extend([
            choice(Controller)
                .when("eligible minion and affected site")
                .branch(Branch::Optional),
            transfer(Controller, R::Hand, R::Realm, 1)
                .at(Scope::Here)
                .when("minion enters surface from hand")
                .branch(Branch::Success),
            emit(Selected, E::Summoned).branch(Branch::Success),
            emit(Selected, E::Genesis).branch(Branch::Success),
        ]),
        SummonThenStrikeOnExpiry => t.extend([
            choice(Controller)
                .branch(Branch::Optional)
                .when("choose among multiple valid landing sites occupied by the summoned minion"),
            emit(Selected, E::Strike)
                .at(Scope::AtDestination)
                .branch(Branch::OnArrival),
            write(Each, R::Damage, Add)
                .at(Scope::AtDestination)
                .branch(Branch::OnArrival)
                .when("struck units other than the summoned minion"),
            emit(Each, E::Death)
                .at(Scope::AtDestination)
                .branch(Branch::Success)
                .when("a landing strike kills the recipient"),
        ]),
        SummonFootSoldiers => {
            t.extend([
                listen(Controller, E::End),
                read(Enemy, R::Site, Present)
                    .at(Scope::Here)
                    .when("affected enemy site"),
                read(Each, R::Existence, Absent)
                    .at(Scope::Here)
                    .when("no unit of either player occupies that square"),
            ]);
            t.extend(summon(Ally).map(|term| {
                term.at(Scope::Here)
                    .branch(Branch::PerItem)
                    .when("Foot Soldier at each eligible site")
            }));
        }
        DamageRandomThenMayStep { damage: amount } => {
            t.push(listen(Controller, E::End));
            random(t);
            t.extend(
                damage(Selected, amount.into())
                    .map(|term| term.at(Scope::Here).when("random unit atop affected site")),
            );
            t.extend([
                choice(Controller)
                    .branch(Branch::Optional)
                    .when("aura step"),
                write(Source, R::Location, Set)
                    .at(Scope::Adjacent)
                    .branch(Branch::Success),
            ]);
        }
    }
}

fn eruption(t: &mut Vec<Term>, [center, orthogonal, diagonal]: [i16; 3]) {
    for (amount, scope, condition) in [
        (center, Scope::Here, "at source square"),
        (orthogonal, Scope::Adjacent, "orthogonally adjacent"),
        (diagonal, Scope::Nearby, "only diagonally adjacent"),
    ] {
        t.extend(damage(Each, amount.into()).map(|term| {
            term.at(scope)
                .branch(Branch::PerItem)
                .when(condition)
                .when("unit at a site outside void")
        }));
    }
    t.extend([
        write(Each, R::Existence, Remove).at(Scope::Here).when(
            "non-Avatar units and artifacts outside Void at center; also all auras covering center",
        ),
        emit(Each, E::Death)
            .at(Scope::Here)
            .branch(Branch::Success)
            .when("non-Avatar unit destroyed at center"),
        emit(Location, E::Destroy)
            .at(Scope::Here)
            .branch(Branch::Success)
            .when("site destruction at center"),
        write(Location, R::Site, Replace)
            .at(Scope::Here)
            .when("destroyed site becomes Rubble"),
        transfer(Owner, R::Realm, R::Cemetery, 1)
            .at(Scope::Here)
            .branch(Branch::PerItem)
            .when("destroyed physical card"),
    ]);
}

fn submerge(t: &mut Vec<Term>, occupants: &str) {
    t.extend([
        write(Each, R::Region, Set)
            .at(Scope::Here)
            .when(occupants)
            .when("submerge where legal"),
        write(Each, R::Equipment, Clear)
            .at(Scope::Here)
            .when("affected surface artifact detaches if its bearer did not move it"),
        emit(Each, E::Move)
            .at(Scope::Here)
            .branch(Branch::Success)
            .when("unit or prisoner changes depth"),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invasion_requires_no_units_and_emits_summon_events() {
        let mut terms = Vec::new();
        behavior(
            &mut terms,
            d::AuraBehaviorSpec::SummonFootSoldiers,
            "Trigger/0",
        );
        assert!(
            terms
                .iter()
                .any(|term| term.role == Each && term.op == Op::Read(R::Existence, Absent))
        );
        assert!(terms.iter().any(|term| term.op == Op::Emit(E::Summoned)));
        assert!(terms.iter().any(|term| term.op == Op::Emit(E::Genesis)));
    }
}
