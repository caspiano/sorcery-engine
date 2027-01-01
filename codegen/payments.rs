//! Lower cast declarations into the existing static offer tables. Only the
//! result and the rule used for announcement are exposed to the simulation.
use super::core_plans::{Definition, Scoped, bind, grid_literal, ops::Grid, review};
use crate::{Card, declarations::Target};
use std::fmt::Write;
#[derive(Clone, Copy, Debug)]
enum Zone {
    Realm,
    Hand,
    Artifacts,
    Cemetery,
    EitherCemetery,
}
#[derive(Clone, Copy, Debug)]
enum Select {
    AtDestination,
    Minion,
    CarriedTreasure,
    KnightSirOrDame,
    AccordOrMortal,
}
#[derive(Clone, Copy, Debug)]
enum Fate {
    Sacrifice,
    Banish,
}
#[derive(Clone, Copy, Debug)]
enum Tribe {
    Demon,
}
#[derive(Clone, Copy, Debug)]
enum Terms {
    RandomDiscardInsteadOfMana,
    Offer {
        zones: &'static [Zone],
        select: Select,
        fate: Fate,
        less: u16,
        limit: u8,
        copy: bool,
    },
    LifeOrSacrificeThenSearch {
        life: u16,
        zones: &'static [Zone],
        select: Select,
        cap: Tribe,
    },
    NearbyChain {
        damage: i16,
        mana_each: u16,
        max: u8,
    },
    NonBorderingSites {
        atop: &'static [&'static [&'static [i16]]],
    },
    NextSpellThisTurn {
        life_per_mana: u8,
    },
}
use {Fate::*, Select::*, Terms::*, Tribe::*, Zone::*};
#[path = "dsl/families/payments.rs"]
mod payments_rules;
static RULES: Scoped<'static, Terms> = Scoped::new(payments_rules::RULES, "payment", "Terms");
pub(super) fn projection(c: &Card, key: &str, line: &str) -> Option<String> {
    review(c, key, line, &RULES)
}
pub(crate) fn target(c: &Card) -> Option<Target> {
    match bind(c, &RULES)?.3 {
        NearbyChain { .. } => Some(Target::NearbyUnit),
        NonBorderingSites { .. } => Some(Target::None),
        _ => None,
    }
}
pub(crate) fn spell(c: &Card) -> bool {
    c.kind == "Magic" && bind(c, &RULES).is_some()
}
fn offer(zones: &[Zone], select: Select, fate: Fate, less: u16, limit: u8) -> String {
    assert!(!zones.is_empty() && limit > 0);
    format!(
        "Offering {{zones:&{zones:?}, subject:CostSubject::{select:?}, fate:Fate::{fate:?}, reduces:{less}, max:{limit}}}"
    )
}
pub(super) fn emit(out: &mut String, cards: &[Card]) {
    let mut results = String::new();
    out.push_str(
        "impl crate::cards::CardId {
 pub(crate) fn payment(self)->Option<&'static crate::casting::costs::CostRule>{
 use crate::casting::costs::{CostRule,Pay,Zone::*,Fate,Offering,Extra,ExtraDomain,CostSubject};
 Some(match self.0 {\n",
    );
    for (id, c) in cards.iter().enumerate() {
        let Some(&(_, _, _, terms)) = bind(c, &RULES) else {
            continue;
        };
        let mut required = String::new();
        let mut optional = String::new();
        let mut extra = "None".to_owned();
        let mut random = false;
        let result = match terms {
            RandomDiscardInsteadOfMana => {
                random = true;
                None
            }
            Offer {
                zones,
                select,
                fate,
                less,
                limit,
                copy,
            } => {
                optional = offer(zones, select, fate, less, limit);
                copy.then(|| "CopyOffered".into())
            }
            LifeOrSacrificeThenSearch {
                life,
                zones,
                select,
                cap,
            } => {
                required = format!(
                    "Pay::Life({life}),Pay::Offer({})",
                    offer(zones, select, Sacrifice, 0, 1)
                );
                Some(format!(
                    "RevealToHandThenShuffle {{ cap:crate::generated_cards::{}_MINION_TYPE }}",
                    format!("{cap:?}").to_uppercase()
                ))
            }
            NearbyChain {
                damage,
                mana_each,
                max,
            } => {
                extra = format!(
                    "Some(Extra{{mana_each:{mana_each},min:0,max:{max},domain:ExtraDomain::NearbyChain}})"
                );
                Some(format!("DamageChosen({damage})"))
            }
            NonBorderingSites { atop } => {
                let n = atop.len();
                assert!((1..=20).contains(&n));
                extra = format!(
                    "Some(Extra{{mana_each:0,min:{n},max:{n},domain:ExtraDomain::OrderedSites}})"
                );
                let grids = atop.iter()
                    .map(|grid| grid_literal(Grid::centred(grid)))
                    .collect::<Vec<_>>().join(",");
                Some(format!("AtopSites(&[{grids}])"))
            }
            NextSpellThisTurn { life_per_mana } => {
                assert!(life_per_mana > 0);
                Some(format!("NextSpellLife({life_per_mana})"))
            }
        };
        if let Some(result) = result {
            writeln!(results, "{id}=>Some(CastResult::{result}), // {}", c.name).unwrap();
        }
        if !matches!(terms, NextSpellThisTurn { .. }) {
            writeln!(out,"{id}=> &CostRule{{required:&[{required}],optional:&[{optional}],discard_random_for_mana:{random},extra_targets:{extra}}}, // {}",c.name).unwrap();
        }
    }
    out.push_str("_=>return None,})\n }\n pub(crate) fn payment_result(self)->Option<crate::catalog::cast_costs::CastResult>{ use crate::catalog::cast_costs::CastResult; match self.0 {\n");
    out.push_str(&results);
    out.push_str("_=>None,}\n }\n");
    let accord = super::ids(cards, |c| is_token_of_accord(&c.name));
    assert!(!accord.is_empty(), "missing payment objects");
    writeln!(
        out,
        "pub(crate) fn accord_object(self)->bool{{matches!(self.0,{accord})}}"
    )
    .unwrap();
    // Payment and creation must refer to the same token, including for physical copies.
    out.push_str("pub(crate) fn treasure_token(self) -> bool { self == TREASURE_TOKEN }\n");
    out.push_str("}\n");
}
/// The noun a name is about: "Goat for Azazel" is a goat and "Treasure Map" is a map.
fn is_token_of_accord(name: &str) -> bool {
    let name = name.split(" (").next().unwrap_or(name);
    let head = name.split(" for ").next().unwrap_or(name);
    let head = head.split(" of ").next().unwrap_or(head);
    let noun = head.rsplit(' ').next().unwrap_or(head).to_ascii_lowercase();
    let noun = noun.strip_suffix('s').unwrap_or(&noun);
    matches!(
        noun,
        "coin" | "egg" | "frog" | "gem" | "goat" | "rune" | "treasure"
    )
}

#[test]
fn payment_rules_bind_exact_occurrences_after_reordering() {
    for &(kind, text, keys, _) in RULES.rows.iter().rev() {
        let mut card: Card = serde_json::from_value(
            serde_json::json!({"name":"Renamed","type":kind,"text":text,"keywords":{},"script":{}}),
        )
        .unwrap();
        for key in keys.iter() {
            let clause = crate::dsl::printed::fragment(kind, text, key).unwrap();
            assert!(projection(&card, key, clause).is_some());
            assert!(projection(&card, key, "stale").is_none());
        }
        card.kind.clear();
        assert!(bind(&card, &RULES).is_none());
    }
}

/// The same cast plan can have separate printed instructions for payment,
/// selection and resolution. Use the declared key, never the order of the
/// review rows (the copy route can precede the original cast).
pub(super) fn analyse(c: &Card, key: &str, t: &mut Vec<crate::domain::Term>) -> bool {
    let Some(&(_, _, clauses, terms)) = bind(c, &RULES) else {
        return false;
    };
    if !clauses.contains(key) {
        return false;
    }
    project(terms, key, clauses.len(), t)
}

fn project(terms: Terms, key: &str, count: usize, t: &mut Vec<crate::domain::Term>) -> bool {
    use crate::domain::{Change::*, Need::*, Resource as R, Role::*, *};
    match terms {
        RandomDiscardInsteadOfMana => t.extend([
            choice(Controller),
            read(Controller, R::Hand, Present).when("another card available"),
            emit(Controller, Event::Random),
            Term::new(Controller, Op::Rng),
            transfer(Controller, R::Hand, R::Cemetery, 1).branch(Branch::Alternative),
            emit(Controller, Event::Discard).branch(Branch::Alternative),
            write(Controller, R::CastCost, Replace)
                .n(0)
                .when("random discard paid instead of mana"),
        ]),
        Offer {
            zones,
            select,
            fate,
            less,
            limit,
            copy,
        } => {
            if key == "Cast/0" {
                // You sacrifice your own cards. A banished card may come from either cemetery.
                let offered = if matches!(fate, Sacrifice) { Ally } else { Selected };
                t.extend([
                    choice(Controller)
                        .branch(Branch::Optional)
                        .range(0, Some(limit.into())),
                    read(offered, R::Type, Observe).when(format!("{select:?}")),
                ]);
                if matches!(select, AtDestination) {
                    t.push(read(offered, R::Location, Observe).at(Scope::AtDestination));
                }
                if matches!(select, CarriedTreasure) {
                    t.push(read(offered, R::Equipment, Present));
                }
                for zone in zones {
                    let src = match zone {
                        Realm | Artifacts => R::Realm,
                        Hand => R::Hand,
                        Cemetery | EitherCemetery => R::Cemetery,
                    };
                    let holder = if matches!(zone, EitherCemetery) { Owner } else { Controller };
                    t.push(read(holder, src, Present).when(format!("eligible {zone:?}")));
                    if src == R::Realm {
                        t.extend([
                            read(offered, R::Control, Present),
                            write(offered, R::Existence, Remove).branch(Branch::PerItem),
                        ]);
                    }
                    // The executable selector matches treasure tokens only.
                    // Removing one clears its bearer link without creating a
                    // physical card in the owner's cemetery.
                    if matches!(select, CarriedTreasure) {
                        t.push(write(offered, R::Equipment, Clear).branch(Branch::PerItem));
                        continue;
                    }
                    let dest = match fate {
                        Sacrifice => R::Cemetery,
                        Banish => R::Banished,
                    };
                    t.push(
                        transfer(Owner, src, dest, 1)
                            .branch(Branch::PerItem)
                            .when("offered physical card"),
                    );
                }
                if matches!(fate, Sacrifice) {
                    t.push(emit(offered, Event::Sacrifice).branch(Branch::PerItem));
                    if !matches!(select, CarriedTreasure) {
                        t.push(emit(offered, Event::Death).when("sacrificed minion"));
                    }
                }
            }
            if key != "Cast/0" && key != "Cast/1" {
                return false;
            }
            if count > 1 && key == "Cast/0" {
                return true;
            }
            if less > 0 {
                t.push(
                    write(Controller, R::CastCost, Remove)
                        .n(less)
                        .branch(Branch::PerItem)
                        .when("discount per accepted offering, floor zero"),
                );
            }
            if copy {
                t.extend([
                    write(Source, R::Form, Replace).when("copy banished minion on summon"),
                    write(Source, R::Abilities, Replace).branch(Branch::Success),
                ]);
            }
        }
        LifeOrSacrificeThenSearch {
            life,
            zones,
            select,
            cap,
        } => match key {
            "Cast/0" => t.extend([
                read(Controller, R::Search, Observe),
                choice(Controller),
                Term::new(Controller, Op::Hidden),
                Term::new(Controller, Op::Reveal).when("chosen spell"),
                emit(Controller, Event::Reveal).when("chosen spell"),
                transfer(Controller, R::Spellbook, R::Hand, 1).when("within rarity cap"),
                write(Controller, R::DeckOrder, Reorder),
                Term::new(Controller, Op::Rng),
                emit(Controller, Event::Random),
            ]),
            "Cast/1" => t.extend([
                read(Ally, R::Type, Observe).when(format!("rarity ceiling set by {cap:?}")),
                read(Selected, R::Type, Observe).when("spell within rarity cap"),
            ]),
            "Cast/2" => t.extend([
                choice(Controller),
                write(Controller, R::Life, Spend)
                    .n(life)
                    .branch(Branch::Alternative),
                emit(Ally, Event::Sacrifice)
                    .when(format!("{zones:?}/{select:?}"))
                    .branch(Branch::Alternative),
                write(Ally, R::Existence, Remove).branch(Branch::Alternative),
                emit(Ally, Event::Death)
                    .when("Mortal offered")
                    .branch(Branch::Alternative),
                transfer(Owner, R::Realm, R::Cemetery, 1).branch(Branch::Alternative),
            ]),
            _ => return false,
        },
        NearbyChain {
            damage: amount,
            mana_each,
            max,
        } => {
            let repeat = match key {
                "Cast/0" => false,
                "Cast/1" => true,
                _ => return false,
            };
            if repeat {
                t.extend([
                    choice(Controller)
                        .branch(Branch::Optional)
                        .when(format!("new target near previous, max={max}")),
                    read(Controller, R::Mana, AtLeast)
                        .n(mana_each)
                        .when("extra target"),
                    write(Controller, R::Mana, Spend)
                        .n(mana_each)
                        .when("per additional target")
                        .branch(Branch::PerItem),
                ]);
            } else {
                t.push(choice(Controller));
            }
            let reference = if repeat { "previous target" } else { "caster" };
            t.extend([
                read(Selected, R::Targetable, Present)
                    .at(Scope::Nearby)
                    .when(reference),
                read(Selected, R::Ward, Observe),
                write(Selected, R::Ward, Clear).when("hostile targeted Ward"),
            ]);
            t.extend(damage(Selected, amount.into()).map(|x| {
                let hit = x.at(Scope::Nearby).when("target passing Ward");
                if repeat {
                    hit.branch(Branch::PerItem)
                } else {
                    hit
                }
            }));
        }
        NonBorderingSites { atop } => {
            match key {
                "Cast/0" | "Cast/2" => {
                    let route = if key == "Cast/2" {
                        "copied spell"
                    } else {
                        "original cast"
                    };
                    t.extend([
                        choice(Controller).n(atop.len() as i32).when(route),
                        read(Location, R::Site, Present).when("distinct non-bordering sites"),
                    ]);
                    return true;
                }
                "Cast/1" => t.push(read(Each, R::Location, Observe).when("surface occupants")),
                _ => return false,
            }
            for (site, grid) in atop.iter().enumerate() {
                let index = u8::try_from(site).expect("too many target sites");
                for (lateral, forward, amount) in Grid::centred(grid).cells() {
                    t.extend(damage(Each, amount.into()).map(|mut term| {
                        term.damage_cell = Some(crate::domain::DamageCell::AtSite {
                            index, lateral, forward,
                        });
                        term.at(Scope::AtDestination).branch(Branch::PerItem)
                    }));
                }
            }
        }
        NextSpellThisTurn { life_per_mana } => t.extend([
            Term::new(Controller, Op::Listen(Event::Cast)).until(Lifetime::Turn),
            read(Controller, R::CastCost, Observe),
            write(Controller, R::Mana, Prevent)
                .until(Lifetime::Turn)
                .when("next spell payment only"),
            write(Controller, R::Life, Spend)
                .n(life_per_mana)
                .when("per mana of next spell")
                .branch(Branch::Delayed)
                .until(Lifetime::Turn),
        ]),
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Change as C, Event, Op, Resource as R, Term};

    fn effects(plan: Terms, key: &str, count: usize) -> Vec<Term> {
        let mut terms = Vec::new();
        assert!(project(plan, key, count, &mut terms));
        assert!(!terms.is_empty());
        terms
    }

    #[test]
    fn printed_costs_and_results_own_separate_mutations() {
        for &(_, _, keys, terms) in RULES.rows {
            for key in keys.iter() {
                let ts = effects(terms, key, keys.len());
                let has = |op| ts.iter().any(|t| t.op == op);
                match terms {
                    Terms::LifeOrSacrificeThenSearch { .. } => {
                        assert_eq!(has(Op::Write(R::Life, C::Spend)), key == "Cast/2");
                        assert_eq!(has(Op::Write(R::DeckOrder, C::Reorder)), key == "Cast/0");
                    }
                    Terms::NearbyChain { .. } => {
                        assert_eq!(has(Op::Write(R::Mana, C::Spend)), key == "Cast/1");
                        assert!(has(Op::Emit(Event::Damage)));
                    }
                    Terms::Offer { less, copy, .. } => {
                        if matches!(
                            terms,
                            Terms::Offer {
                                select: CarriedTreasure,
                                ..
                            }
                        ) {
                            assert!(!has(Op::Transfer(R::Realm, R::Cemetery)));
                            assert_eq!(has(Op::Write(R::Equipment, C::Clear)), key == "Cast/0");
                        }
                        assert_eq!(has(Op::Choice), key == "Cast/0");
                        assert_eq!(has(Op::Write(R::Form, C::Replace)), copy && key == "Cast/1");
                        assert_eq!(
                            has(Op::Write(R::CastCost, C::Remove)),
                            less > 0 && (keys.len() == 1 || key == "Cast/1")
                        );
                    }
                    Terms::NonBorderingSites { .. } => {
                        assert_eq!(has(Op::Choice), key != "Cast/1");
                        assert_eq!(has(Op::Write(R::Damage, C::Add)), key == "Cast/1");
                    }
                    Terms::NextSpellThisTurn { .. } | Terms::RandomDiscardInsteadOfMana => {}
                }
            }
        }
    }

    #[test]
    fn extra_target_price_and_damage_vary_independently() {
        let plan = |damage, mana_each| Terms::NearbyChain {
            damage,
            mana_each,
            max: 3,
        };
        for amount in [1, 4, 7] {
            let first = effects(plan(amount, 1), "Cast/0", 2);
            assert_eq!(first, effects(plan(amount, 5), "Cast/0", 2));
            let extra = effects(plan(amount, 5), "Cast/1", 2);
            for terms in [&first, &extra] {
                assert!(terms.iter().any(|x| x.op == Op::Emit(Event::Damage)
                    && x.quantity.is_some_and(|q| q.min == i32::from(amount))));
            }
            assert!(
                extra.iter().any(|x| x.op == Op::Write(R::Mana, C::Spend)
                    && x.quantity.is_some_and(|q| q.min == 5))
            );
        }
    }
}
