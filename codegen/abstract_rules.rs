//! Project typed operands while the compiler still has the occurrence binding.
//! The display description and rendered Rust are never read here.
#[path = "abstract_allocations.rs"]
mod allocation;
#[path = "abstract_casting.rs"]
mod casting;
#[path = "abstract_combat.rs"]
mod combat;
#[path = "abstract_equipment.rs"]
mod equipment;
#[path = "abstract_policies.rs"]
mod policies;
#[path = "abstract_printed.rs"]
mod printed;
#[path = "abstract_magic.rs"]
mod spells;
#[path = "abstract_terrain.rs"]
mod terrain;
#[path = "abstract_units.rs"]
mod units;
#[path = "abstract_resolutions.rs"]
mod resolutions;
#[cfg(test)]
use resolutions::resolution;
#[path = "abstract_zones.rs"]
mod zones;
use self::core::ops::{AttackKill, CompanionRule, SpellPlan, SpellSequence, TurnEvent};
use super::{
    Bound, Card, DeckOwner, Entry, Rest, Slots, allocations,
    core_plans as core, layers, prevention, zone_plan,
};
use crate::declarations::{
    Cast, ImmediateMagicRuleSpec as Immediate, Instruction, RandomRule,
    resolutions::{DEFINITIONS, ops::*},
    sequences::ops::Op as SequenceOp,
};
use crate::domain::{Change::*, Event as E, Need::*, Resource as R, Role::*, *};
use crate::effects::ProgramEvidence;
use crate::operand::{Duration, Operand, Recipient, Subject as Target};


/// Keep a printed occurrence together with its binding across projector fallbacks.
#[derive(Clone, Copy)]
struct RuleInput<'a> {
    card: &'a Card,
    slots: &'a Slots,
    clause: &'a str,
    key: &'a str,
    binding: &'a str,
    source: Option<&'a Bound>,
}

#[cfg(test)]
impl<'a> RuleInput<'a> {
    fn fixture(card: &'a Card, slots: &'a Slots, clause: &'a str, key: &'a str, binding: &'a str) -> Self {
        Self { card, slots, clause, key, binding, source: None }
    }
}

fn characteristics(c: &Card) -> Ability {
    Ability {
        card: c.name.clone(),
        kind: c.kind.clone(),
        printed_cost: c.cost,
        printed_keywords: super::keywords(c),
        thresholds: super::ELEMENTS.map(|k| c.thresholds[k].as_u64().unwrap_or(0) as u8),
        key: String::new(),
        program: String::new(),
        binding: String::new(),
        consumer: String::new(),
        checkpoint: String::new(),
        tests: String::new(),
        coverage: Coverage::Characteristics,
        terms: vec![],
    }
}

pub(super) fn base(out: &mut Vec<Ability>, c: &Card) {
    out.push(Ability {
        key: "-".into(),
        program: "-".into(),
        binding: "characteristics".into(),
        consumer: "generated_cards".into(),
        checkpoint: "-".into(),
        ..characteristics(c)
    });
}

pub(super) fn record(
    out: &mut Vec<Ability>,
    c: &Card,
    slots: &Slots,
    ev: &ProgramEvidence,
    instruction: &super::rule::Instruction<'_>,
) -> &'static str {
    let mut path = "inactive";
    let printed = characteristics(c);
    let &super::rule::Instruction { row, key, binding, source, prevention, rule, .. } = instruction;
    let mut terms = vec![];
    let coverage = if row.route == "Inert" {
        Coverage::Inert
    } else {
        let input = RuleInput { card: c, slots, clause: row.clause, key, binding, source };
        let complete = if binding == "generated_cards" {
            path = "printed";
            printed::project(&mut terms, c, row.clause)
        } else if policies::spatial(&mut terms, slots, row.clause, binding) {
            path = "spatial";
            true
        } else if let Some(rule) = prevention {
            path = combat::defence(&mut terms, rule);
            true
        } else if let Some(ok) = equipment::project(&mut terms, input) {
            path = "equipment";
            ok
        } else if let Some(ok) = casting::project(&mut terms, input) {
            path = "casting";
            ok
        } else if let Some(ok) = terrain::project(&mut terms, input) {
            path = "terrain";
            ok
        } else if let Some(ok) = units::project(&mut terms, input) {
            path = "units";
            ok
        } else if let Some(ok) = combat::project(&mut terms, c, slots, key, binding) {
            path = "combat";
            ok
        } else {
            interpret(&mut terms, c, slots, instruction, ev, &mut path)
        };
        let modeled = !terms.is_empty();
        // A static ability only describes or grants the choice. Checked once, as the choice is made.
        if !matches!(rule, super::rule::Rule::Passive) && !checks_target(&terms)
            && let Some(role) = c.target(row.clause)
        {
            terms.insert(0, read(role, R::Targetable, Present).local());
        }
        if matches!(rule, super::rule::Rule::Cast) {
            if let Some(mana) = c.cost {
                terms.insert(
                    0,
                    read(Controller, R::Mana, AtLeast)
                        .read_at(ReadAt::BeforePayment).local().n(mana)
                        .when("standard payment before modifiers"),
                )
            }
            if printed.thresholds != [0; 4] {
                for (element, n) in super::ELEMENTS.into_iter().zip(printed.thresholds) {
                    if n > 0 {
                        terms.insert(
                            0,
                            read(Controller, R::Threshold, AtLeast)
                                .read_at(ReadAt::BeforePayment).local().n(i32::from(n)).when(element),
                        );
                    }
                }
                terms.insert(0, cast_requirement());
            }
        }
        rule.listeners(&mut terms);
        if !complete {
            terms.push(Term {
                mode: Mode::Unknown,
                ..Term::new(Any, Op::Unknown)
            });
        }
        if !modeled {
            Coverage::Unsupported
        } else if !complete {
            Coverage::Partial
        } else {
            Coverage::Conservative
        }
    };
    out.push(Ability {
        key: key.into(),
        program: instruction.program(c),
        binding: binding.into(),
        consumer: format!("{}#{}", row.source, row.handler),
        checkpoint: row.checkpoint.into(),
        tests: row.scenarios.into(),
        coverage,
        terms,
        ..printed
    });
    path
}

fn checks_target(terms: &[Term]) -> bool {
    terms.iter().any(|t| t.op == Op::Read(R::Targetable, Present))
}

// A waiver changes this cast's requirement. It cannot change player supply.
fn cast_requirement() -> Term {
    read(Controller, R::CastThreshold, Observe).read_at(ReadAt::BeforePayment).local()
}

fn current_input(role: Role, resource: Resource, need: Need, layer: Layer) -> Term {
    read(role, resource, need).read_at(ReadAt::Current).layer(layer)
}

fn successful_ally_entry_here() -> [Term; 2] {
    [E::Summoned, E::Genesis].map(|event| emit(Ally, event).at(Scope::Here).branch(Branch::Success))
}

// An Avatar cannot gain Stealth. Interacting still prevents the Drop
// basic ability for the rest of the turn.
fn avatar_interaction() -> Term {
    write(Source, R::Cargo, Prevent)
        .until(Lifetime::Turn)
        .when("activating a special ability prevents Drop this turn")
}
fn tap(t: &mut Vec<Term>) {
    t.extend([
        read(Source, R::Tapped, Absent),
        read(Source, R::Disabled, Absent),
        write(Source, R::Tapped, Set).must(),
        emit(Source, E::Tap),
    ]);
}
/// A damaged site keeps no damage. Its controller loses that much life.
fn damage_site(amount: impl Into<i32>) -> [Term; 3] {
    let n = amount.into();
    [
        emit(Location, E::Damage).n(n),
        write(Location, R::Ward, Clear).when("warded site"),
        write(Any, R::Life, Remove).range(0, Some(n)).when("site controller"),
    ]
}
fn kill(t: &mut Vec<Term>, r: Role) {
    t.extend([write(r, R::Existence, Remove), emit(r, E::Death)]);
}
/// Shared by immediate, movement and prompted Genesis. A hostile Ward
/// stops targeting before the chosen outcome or movement can start.
fn target_checks<T: Copy>(
    t: &mut Vec<Term>,
    selection: crate::dsl::selection::Selection<T>,
    area: Scope,
    branch: Branch,
) {
    if selection.targeted() {
        t.push(read(Selected, R::Targetable, Present).at(area).branch(branch));
        target_ward(t, Selected, area, branch);
    }
}

/// All sources of site protection confer the same restrictions on the recipient.
fn site_protection(role: Role, scope: Scope) -> [Term; 3] {
    [
        write(role, R::Targetable, Prevent).layer(Layer::Restriction).when("targeted by a site"),
        write(role, R::Damage, Prevent).layer(Layer::Replacement).when("damage from sites"),
        write(role, R::Abilities, Prevent).layer(Layer::Restriction).when("effects of site abilities"),
    ].map(|term| term.at(scope).until(Lifetime::SourcePresent))
}

fn target_ward(t: &mut Vec<Term>, role: Role, area: Scope, branch: Branch) {
    t.extend([
        read(role, R::Ward, Observe).at(area).branch(branch).when("enemy target"),
        write(role, R::Ward, Clear)
            .at(area)
            .branch(Branch::Alternative)
            .when("targeted effect stopped by enemy Ward"),
    ]);
}

// All trap families use the same access and payment paths. Reactivating a
// revealed trap can discount its base cost. A collection surcharge is separate.
fn trap_access(t: &mut Vec<Term>, mana: u8) {
    t.extend([
        read(Source, R::Site, Present).when("face down or eligible for reactivation"),
        read(Source, R::Control, Present).when("current controller or reactivating player"),
        read(Source, R::Disabled, Absent),
        read(Source, R::Abilities, Present).when("trap not suppressed"),
        read(Controller, R::Mana, AtLeast).n(mana).when("normal activation before surcharge"),
        read(Controller, R::CastCost, Observe).when("adjacent reactivation discount, floor zero"),
        choice(Controller).branch(Branch::Optional).when("spring trap"),
        write(Controller, R::Mana, Spend)
            .range(0, Some(mana.into()))
            .when("after applicable discounts")
            .branch(Branch::Optional),
        emit(Source, E::Reveal).when("face down").branch(Branch::Optional),
    ]);
}

fn select(t: &mut Vec<Term>, r: Role) {
    t.extend([
        read(r, R::Existence, Present),
        read(r, R::Targetable, Present),
        choice(Controller),
    ]);
}
/// Codex, Target: a choice is a target only if the card says so.
fn choose(t: &mut Vec<Term>, r: Role) {
    t.extend([read(r, R::Existence, Present), choice(Controller)]);
}
fn random(t: &mut Vec<Term>) {
    random_for(t, Controller);
}
fn random_for(t: &mut Vec<Term>, player: Role) {
    t.extend([
        emit(player, E::Random),
        Term::new(player, Op::Rng),
        read(player, R::Random, Observe),
    ]);
}
fn time(d: Duration) -> Lifetime {
    match d {
        Duration::EndOfTurn => Lifetime::Turn,
        Duration::Permanent => Lifetime::Permanent,
    }
}
fn counted_draw(t: &mut Vec<Term>, rule: crate::operand::Draw) {
    use crate::operand::Draw::*;
    let (deck, min, max, condition) = match rule {
        SpellPerVoidMinion => {
            t.push(read(Each, R::Region, Present).when("minion in void"));
            (R::Spellbook, 0, None, "one per void minion")
        }
        SitesWhenBehind(n) => {
            t.push(read(Each, R::Site, Observe).when("compare controlled sites"));
            (
                R::Atlas,
                i32::from(n),
                Some(i32::from(n)),
                "controller has fewer sites than opponent",
            )
        }
        SpellPerAdjacentSiteCopy => {
            t.push(
                read(Location, R::Site, Present)
                    .at(Scope::Adjacent)
                    .when("non-Rubble site with same printing as source"),
            );
            (R::Spellbook, 0, None, "one per adjacent matching site")
        }
    };
    t.extend(
        [
            Term::new(Controller, Op::Transfer(deck, R::Hand)).range(min, max),
            Term::new(Controller, Op::Hidden),
            emit(Controller, E::Draw).range(min, max),
        ]
        .map(|term| term.when(condition)),
    );
}

fn flood_front(t: &mut Vec<Term>) {
    t.extend([
        read(Location, R::Water, Present).at(Scope::Adjacent),
        read(Location, R::Site, Present).when("land bordering initial water snapshot"),
        write(Location, R::Water, Set).until(Lifetime::Turn),
    ]);
}

fn submerge_occupants(t: &mut Vec<Term>) {
    t.extend([
        read(Each, R::Location, Observe).when("surface of any water site after flood"),
        write(Each, R::Region, Replace).when("submerge minions and artifacts"),
        emit(Each, E::Move).when("successful submersion"),
    ]);
}

fn project_clause(t: &mut Vec<Term>, ops: &[Operand], ordinal: &str) -> bool {
    match ops {
        [Operand::WrathOfTheSea] => {
            match ordinal {
                "0" => flood_front(t),
                "1" => submerge_occupants(t),
                _ => panic!("unexpected flood clause {ordinal}"),
            }
            true
        }
        selected => project_program(t, selected),
    }
}

fn project_program(terms: &mut Vec<Term>, ops: &[Operand]) -> bool {
    let start = terms.len();
    for op in ops {
        if !operand(terms, op) {
            return false;
        }
    }
    terms.len() > start
}

fn flood_realm(t: &mut Vec<Term>) {
    t.push(write(Location, R::Water, Set).at(Scope::Realm).until(Lifetime::Permanent));
}
fn submerge_realm(t: &mut Vec<Term>, spare_one_per_type: bool) {
    if spare_one_per_type {
        t.push(choice(Controller).when("spare one minion of each type"));
    }
    t.extend([
        write(Each, R::Region, Replace).at(Scope::Realm)
            .when(if spare_one_per_type { "unspared occupants" } else { "all occupants" }),
        emit(Each, E::Move).branch(Branch::Success),
    ]);
}

fn operand(t: &mut Vec<Term>, op: &Operand) -> bool {
    use Operand::*;
    let who = |r: &Recipient| match r {
        Recipient::Controller => Controller,
        Recipient::Opponent => Opponent,
        Recipient::Dynamic => Any,
    };
    let target = |r: &Target| match r {
        Target::ChosenUnit => Selected,
        Target::SelfUnit | Target::SelfWithoutNearbyEnemies => Source,
        Target::AllAllyMinions | Target::NearbyAllies(_) => Ally,
        Target::AllEnemyUnits => Enemy,
        _ => Each,
    };
    match op {
        WrathOfTheSea => {
            flood_front(t);
            submerge_occupants(t);
        }
        Damage(n) => {
            select(t, Selected);
            t.extend(damage(Selected, *n as i32))
        }
        Area(n, s) => t.extend(damage(target(s), *n as i32).map(|x| x.when(format!("{s:?}")))),
        Heal(n) => t.push(write(Selected, R::Health, Add).n(*n)),
        GainLife(n, r) | LoseLife(n, r) => t.push(write(who(r), R::Life, Add).n(
            if matches!(op, LoseLife(..)) {
                -i32::from(*n)
            } else {
                i32::from(*n)
            },
        )),
        DrawSpellbook(n) => t.extend(draw(Controller, i32::from(*n))),
        DrawAtlas(n) => t.extend([
            transfer(Controller, R::Atlas, R::Hand, (*n).into()),
            emit(Controller, E::Draw),
        ]),
        MillSpellbook(n) => t.push(transfer(Controller, R::Spellbook, R::Cemetery, (*n).into())),
        GainMana(n) => t.push(write(Controller, R::Mana, Add).n(*n)),
        DamageSite(n) => t.extend(damage_site(*n).map(|x| x.at(Scope::Here))),
        DiscardRandom(n, r) => {
            random(t);
            t.extend([
                transfer(who(r), R::Hand, R::Cemetery, (*n).into()),
                emit(who(r), E::Discard),
            ])
        }
        SummonToken(name) => t.extend(
            summon(Ally).map(|term| term.at(Scope::Here).when(format!("token {name}"))),
        ),
        KillUnit => kill(t, Selected),
        BanishUnit | BounceUnit => t.push(transfer(
            Selected,
            R::Realm,
            if matches!(op, BanishUnit) {
                R::Banished
            } else {
                R::Hand
            },
            1,
        )),
        TapUnit(s) | UntapUnit(s) => {
            let set = matches!(op, TapUnit(_));
            t.extend([
                write(target(s), R::Tapped, if set { Set } else { Clear }).when(format!("{s:?}")),
                emit(target(s), if set { E::Tap } else { E::Untap }),
            ]);
        }
        ModifyPower(n, d) => t.push(write(Selected, R::Power, Add).n(*n).until(time(*d))),
        GrantKeyword(k, d, s) => t.push(
            write(target(s), R::Keyword, Grant)
                .when(k.symbol())
                .until(time(*d))
                .layer(Layer::Ability),
        ),
        RemoveStealth(s) => t.push(write(target(s), R::Stealth, Clear).when(format!("{s:?}"))),
        DepthSite(_) | DepthTarget(_) => {
            let (role, region, scope) = match op {
                Operand::DepthTarget(region) => (Selected, region, Scope::AtDestination),
                Operand::DepthSite(region) => (Each, region, Scope::Here),
                _ => unreachable!(),
            };
            t.extend([
                read(role, R::Region, Observe)
                    .at(scope)
                    .when("surface occupant within target scope"),
                read(role, R::Movement, Present)
                    .when("terrain and footprint permit depth relocation; forced-movement immunity can block units"),
                write(role, R::Region, Set)
                    .at(scope)
                    .when(format!("relocate to {region:?} if able")),
                write(Each, R::Region, Set).at(scope)
                    .when("eligible cargo of relocated unit or prisoners in relocated cage follow"),
                write(Each, R::Equipment, Clear).at(scope)
                    .when("affected artifact detaches when its bearer cannot follow"),
                write(Selected, R::Ward, Clear)
                    .when("protected target consumes Ward where applicable"),
                emit(role, E::Move).at(scope).branch(Branch::Success),
                emit(role, E::Entry).at(scope).branch(Branch::Success),
            ]);
            if matches!(op, Operand::DepthTarget(_)) {
                t.push(write(Bearer, R::Region, Set).at(scope)
                    .when("targeted artifact may bring its eligible bearer"));
            }
        }
        DestroySite => t.extend([write(Location, R::Site, Remove), emit(Location, E::Destroy)]),
        DestroyRandomArtifact => {
            random(t);
            t.extend([
                write(Selected, R::Equipment, Remove),
                write(Selected, R::Existence, Remove),
                transfer(Owner, R::Realm, R::Cemetery, 1).when("non-token"),
                emit(Selected, E::Destroy),
            ])
        }
        FloodSite => t.push(
            write(Location, R::Water, Set)
                .at(Scope::AtDestination)
                .until(Lifetime::Permanent),
        ),
        RealmFlood | TheFlood => {
            flood_realm(t);
            if matches!(op, TheFlood) {
                submerge_realm(t, true);
            }
        }
        Dispel => spells::destroy_nonunits(t, Scope::AtDestination, "auras and artifacts at target location"),
        DrawCounted(rule) => counted_draw(t, *rule),
    }
    true
}
// One simultaneous strike snapshots the attacker's power for the group.
// A path starts at the origin, but only becomes active after a step.
// At the destination, an ally can strike even if it declined to move.
fn group_strike(t: &mut Vec<Term>, recipient: Role, scope: Scope) {
    t.extend([
        read(Ally, R::Power, Observe),
        read(recipient, R::Location, Present),
        emit(Ally, E::Strike),
        emit(recipient, E::Damage).range(0, None),
        write(recipient, R::Damage, Add).range(0, None),
        emit(recipient, E::Death).branch(Branch::Success).when("lethal"),
    ].map(|mut term| {
        if scope == Scope::AlongPath {
            term = term.branch(Branch::OnArrival);
        }
        term.at(scope).branch(Branch::PerItem)
    }));
}

// A validated selection moves one actual card before any follow-up.
// Draws, replacements and transfers through escrow do not have this guarantee.
fn committed_transfer(role: Role, from: R, to: R) -> Term {
    let mut term = transfer(role, from, to, 1).branch(Branch::Success);
    term.exact_at = Some(ExactAt::ChoiceCommit);
    term
}

fn sequence(t: &mut Vec<Term>, ops: &[SequenceOp]) -> bool {
    use crate::declarations::sequences::ops::{Audience, Damage, HandFilter, Relation, Side, Ward};
    use SequenceOp::*;
    let subjects = |a: &Audience| match a {
        Audience::Allies => Role::Ally,
        Audience::Enemies => Enemy,
        Audience::Everyone => Each,
    };
    use crate::declarations::sequences::ops::{Actor, Striker};
    let ward_check = |role| {
        [
            read(role, R::Ward, Observe),
            write(role, R::Ward, Clear)
                .when("hostile Ward replaces target effect")
                .branch(Branch::Alternative),
        ]
    };
    for (index, a) in ops.iter().enumerate() {
        match a {
            // The relative choice owns the pair. Mechanical resumptions have
            // no independent effects beyond their associated operation.
            ChooseAlly(Actor::With(_)) | StartPath(_) | OfferStep(_) | TakeStep
            | RecordArrival(_) | FinishPath(..) | StepActor | SelectPortion | BindPortion
            | ChooseEquipment | Approach | FlyStep | ChooseCloser | ChooseContact
            | ChoosePush | PushOne | CollectMore | CommonStep | ChooseDestination(_)
            | SelectFits | TeleportTogether | FreezeBurrowed | ChooseAbove | BindSites
            | ChooseCorpseSite | ChooseDeadMinion | HoldForSite | EqualRarity | PlayAdjacent => {}
            ChooseSummonLocation(_) => t.push(choice(Controller)),
            SummonTokens(token, count) => t.extend(
                summon(Ally).map(|x| x.n(*count).when(format!("{token:?} at the chosen location"))),
            ),
            ChooseAlly(actor) => {
                t.push(choice(Controller));
                t.push(read(Role::Ally, R::Control, Present).when(format!("{actor:?}")))
            }
            ChooseRelative(rel, ward) => {
                t.push(choice(Controller));
                t.push(read(Role::Ally, R::Control, Present));
                if matches!(ward, Ward::CheckWard) {
                    select(t, Secondary)
                } else {
                    t.push(choice(Controller))
                }
                if matches!(rel, Relation::WeakerMinion) {
                    t.extend([
                        read(Role::Ally, R::Power, Observe),
                        read(Secondary, R::Power, Observe),
                    ])
                }
                t.push(read(Secondary, R::Location, Observe).when(format!("{rel:?}/{ward:?}")));
                if matches!(ward, Ward::CheckWard) {
                    t.extend(ward_check(Secondary));
                }
                t.push(
                    read(Secondary, R::Existence, Present)
                        .when("revalidate participants and relation on resumption"),
                );
            }
            MayStep => {
                t.push(choice(Controller).branch(Branch::Optional));
                t.extend(movement(Role::Ally).map(|x| x.branch(Branch::Optional).range(0, Some(1))))
            }
            StrikeHere(audience) => group_strike(t, subjects(audience), Scope::AtDestination),
            ChooseWalker(actors) => {
                let [StartPath(strikes), OfferStep(n), TakeStep, RecordArrival(arrival), FinishPath(end,finish), ..] = &ops[index+1..] else {return false};
                if strikes != arrival || strikes != finish || actors != end { return false }
                t.extend([
                    choice(Controller),
                    read(Role::Ally, R::Control, Present),
                    choice(Controller).branch(Branch::Optional),
                ]);
                t.extend(movement(Role::Ally).map(|term| term
                    .range(0, Some(i32::from(*n)))
                    .branch(Branch::Optional)
                    .when(format!("{actors:?}"))));
                if let crate::declarations::sequences::ops::Strikes::AlongPath(audience) = strikes {
                    group_strike(t, subjects(audience), Scope::AlongPath);
                }
            }
            Strike(guard, actor) => {
                let striker = match actor { Striker::DeclaredMover=>Selected, Striker::AllyActor=>Role::Ally };
                t.extend(
                    [
                        read(striker, R::Power, Observe),
                        emit(striker, E::Strike),
                        emit(Secondary, E::Damage).range(0, None),
                        write(Secondary, R::Damage, Add).range(0, None),
                        emit(Secondary, E::Death).when("lethal"),
                    ]
                    .map(|x| x.when(format!("{guard:?}"))),
                );
            }
            SummonAtAlly => {
                t.push(transfer(Controller, R::Hand, R::Realm, 1).branch(Branch::Success));
                t.extend(summon(Selected).map(|x| x.at(Scope::Here).branch(Branch::Success)));
                t.push(transfer(Controller, R::Hand, R::Banished, 1)
                    .branch(Branch::Alternative)
                    .when("summon replaced or entry fails after leaving hand"));
            }
            SubmergeHere => t.extend([
                read(Location, R::Water, Present).at(Scope::Here),
                transfer(Controller, R::Hand, R::Realm, 1).branch(Branch::Success),
                write(Selected, R::Region, Replace).when("artifact underwater here"),
                emit(Selected, E::Entry).branch(Branch::Success),
                transfer(Controller, R::Hand, R::Banished, 1)
                    .branch(Branch::Alternative)
                    .when("failed artifact placement"),
            ]),
            CheckCastPair => {
                // Both targets are bound before the spell checks hostile
                // wards. Either ward stops the move and the strike.
                select(t, Selected);
                select(t, Secondary);
                for role in [Selected, Secondary] {
                    t.extend(ward_check(role));
                }
                t.extend([
                    read(Secondary, R::Tapped, Present),
                    read(Secondary, R::Location, Observe).when("same or adjacent, distinct minion"),
                ])
            }
            BreakEquipment => t.extend([
                choice(Controller),
                read(Secondary, R::Equipment, Present),
                write(Secondary, R::Equipment, Remove),
                // The artifact breaks, not the enemy that carries it.
                write(Selected, R::Existence, Remove).when("artifact the enemy carries"),
                transfer(Owner, R::Realm, R::Cemetery, 1).when("non-token"),
                emit(Selected, E::Destroy),
            ]),
            StepTarget => t.extend(movement(Secondary).map(|x| x.when("one step closer"))),
            GrantFlight => {
                t.push(
                    write(Role::Ally, R::Keyword, Grant)
                        .when("Airborne")
                        .until(Lifetime::Resolution),
                );
                t.extend(movement(Role::Ally));
                t.push(
                    choice(Controller)
                        .when("shortest legal flight steps toward live target")
                        .branch(Branch::PerItem),
                );
            }
            PushToContact => {
                t.extend(movement(Selected).map(|x| x.when("if apart").at(Scope::Adjacent)))
            }
            MoveTogether => {
                t.extend(movement(Selected).map(|x| x.at(Scope::Adjacent).branch(Branch::PerItem)))
            }
            SwapSteps => {
                for role in [Role::Ally, Secondary] {
                    t.extend(movement(role).map(|x| x.when("exchange positions")))
                }
                t.push(
                    read(Secondary, R::Location, Observe)
                        .when("passing requires both movement legs"),
                );
            }
            FightIfBothArrived => {
                for role in [Role::Ally, Secondary] {
                    t.push(emit(role, E::Strike).at(Scope::AlongPath).when("pass"))
                }
                for role in [Role::Ally, Secondary] {
                    t.extend(
                        [
                            read(role, R::Power, Observe),
                            emit(role, E::Damage).range(0, None),
                            write(role, R::Damage, Add).range(0, None),
                            emit(role, E::Death).when("lethal"),
                        ]
                        .map(|term| term.when("fight only on passing")),
                    );
                }
            }
            SelectAtTarget(a) => t.extend([
                choice(Controller).branch(Branch::PerItem),
                read(subjects(a), R::Location, Present).at(Scope::AtDestination),
            ]),
            FreezeObjects(a) => {
                // The participant list is fixed, but each step uses the live board.
                let role = subjects(a);
                t.extend([
                    read(role, R::Location, Present).at(Scope::AtDestination)
                        .read_at(ReadAt::ResolutionStart),
                    read(role, R::Location, Observe).at(Scope::Adjacent)
                        .read_at(ReadAt::EachStep).branch(Branch::PerItem),
                    choice(Controller).branch(Branch::PerItem),
                ]);
                t.extend(forced_step(role).map(|x| x.branch(Branch::PerItem)))
            }
            ChooseOrigin(offset) => {
                t.extend([
                    choice(Controller),
                    read(Location, R::Location, Observe).when(format!("offset {offset:?}")),
                    choice(Controller),
                    read(Role::Ally, R::Control, Present),
                ]);
                t.extend(movement(Role::Ally).map(|x| {
                    x.branch(Branch::Optional)
                        .branch(Branch::PerItem)
                        .when("teleport")
                }))
            }
            Drag(w) => {
                t.extend([
                    read(Role::Ally, R::Region, Present).when("burrowed"),
                    choice(Controller)
                        .branch(Branch::Optional)
                        .branch(Branch::PerItem),
                ]);
                if matches!(w, Ward::CheckWard) {
                    t.push(read(Selected, R::Targetable, Present))
                }
                t.push(
                    write(Selected, R::Region, Replace)
                        .when("drag down")
                        .branch(Branch::Success),
                );
                if matches!(w, Ward::CheckWard) {
                    t.extend(ward_check(Selected));
                }
                t.extend([
                    read(Selected, R::Region, Observe).when("minion or artifact above"),
                    emit(Selected, E::Move).branch(Branch::Success),
                    emit(Selected, E::Entry).branch(Branch::OnArrival),
                ]);
            }
            ChooseArea => {
                t.extend([
                    choice(Controller),
                    read(Location, R::Site, Present),
                    read(Any, R::Cemetery, Present),
                    choice(Controller).branch(Branch::PerItem),
                ]);
                t.extend([
                    read(Selected, R::Type, Present).when("dead minion per site in 2 by 2 area"),
                    Term::new(Owner, Op::Transfer(R::Cemetery, R::Escrow)).range(0, Some(4)),
                    transfer(Owner, R::Escrow, R::Banished, 1)
                        .branch(Branch::Alternative)
                        .when("cancellation cleanup per reserved card"),
                ]);
            }
            DamageSites(amount, a) => {
                let amount = match amount {
                    Damage::PrintedPower => {
                        t.push(read(Selected, R::Power, Observe).when("printed"));
                        emit(subjects(a), E::Damage).range(0, None)
                    }
                    Damage::Fixed(n) => emit(subjects(a), E::Damage).n(*n),
                };
                t.extend(
                    [
                        amount,
                        read(subjects(a), R::Location, Observe).when("occupies associated site"),
                        write(subjects(a), R::Damage, Add)
                            .range(0, None)
                            .when("after prevention"),
                        emit(subjects(a), E::Death).when("lethal"),
                        transfer(Owner, R::Escrow, R::Banished, 1),
                    ]
                    .map(|x| x.branch(Branch::PerItem)),
                );
            }
            ChooseHand(filter) => {
                if let HandFilter::SubmersibleArtifact(n) = filter {
                    t.push(read(Controller, R::Threshold, AtLeast).n(*n).when("water"))
                }
                t.extend([
                    read(Controller, R::Hand, Present).when(format!("{filter:?}")),
                    choice(Controller).branch(Branch::Optional),
                ]);
                t.extend([
                    read(Selected, R::Type, Observe).when(format!("eligible {filter:?}")),
                    read(Selected, R::Existence, Present).when("still in hand on commit"),
                ]);
            }
            Exchange => t.extend([
                read(Controller, R::Collection, Present).when("equal rarity artifact"),
                Term::new(Controller, Op::Reveal).when("exchanged cards"),
                choice(Controller),
                committed_transfer(Controller, R::Hand, R::Collection),
                committed_transfer(Controller, R::Collection, R::Hand).when("equal rarity"),
            ]),
            OfferAdjacent(order) => {
                for side in order {
                    let player = match side {
                        Side::Controller => Controller,
                        Side::Opponent => Opponent,
                    };
                    t.extend([
                        choice(player).branch(Branch::Optional),
                        read(player, R::Hand, Present),
                        write(Location, R::Site, Create)
                            .at(Scope::Adjacent)
                            .branch(Branch::Optional),
                        emit(player, E::SitePlay).branch(Branch::Success),
                    ]);
                    t.extend([
                        read(Location, R::Site, Observe)
                            .at(Scope::Adjacent)
                            .when("open and same source site"),
                        transfer(player, R::Hand, R::Realm, 1).branch(Branch::Success),
                        emit(player, E::Genesis).branch(Branch::Success),
                    ]);
                }
            }
        }
    }
    true
}
fn interpret(
    t: &mut Vec<Term>,
    c: &Card,
    slots: &Slots,
    instruction: &super::rule::Instruction<'_>,
    ev: &ProgramEvidence,
    path: &mut &'static str,
) -> bool {
    let &super::rule::Instruction { source, key, binding, .. } = instruction;
    let (hook, ordinal) = key.split_once('/').unwrap();
    *path = "program_evidence";
    if binding == "CARD_IR" {
        let i = match hook {
            "Static" => {
                for (r, n) in [
                    (R::Mana, ev.static_extra_mana),
                    (R::Mana, ev.aura_extra_mana),
                    (R::Power, ev.static_power),
                ] {
                    if n != 0 {
                        t.push(
                            write(Source, r, Add)
                                .n(n as i32)
                                .until(Lifetime::Continuous),
                        );
                    }
                }
                return !t.is_empty();
            }
            _ => match super::hook_slot(hook) { Some((slot, _)) => slot, None => return false },
        };
        let ops = &ev.operations[i];
        return project_clause(t, &ops[instruction.operation_range(ops.len())], ordinal) && !ev.incomplete[i];
    }
    if binding == "CAST_PROGRAMS" {
        match ev.cast {
            Some(Cast::Damage(n, domain, any)) => {
                select(t, Selected);
                spells::ward(t);
                t.push(
                    read(Selected, R::Location, Observe).when(format!("{domain:?} any_ally={any}")),
                );
                t.extend(damage(Selected, n.into()));
            }
            Some(Cast::Aboveground(n)) => {
                t.extend(damage(Each, n.into()).map(|x| x.when("aboveground minions")))
            }
            Some(Cast::Heal(n)) => t.push(write(Controller, R::Health, Add).n(n)),
            Some(Cast::Search) => {
                t.extend([
                    choice(Controller),
                    Term::new(Controller, Op::Hidden),
                    transfer(Controller, R::Spellbook, R::Hand, 1),
                ]);
                t.extend([
                    read(Controller, R::Search, Observe),
                    read(Selected, R::Type, Observe).when("Ordinary"),
                    Term::new(Controller, Op::Reveal),
                    emit(Controller, E::Reveal),
                    write(Controller, R::DeckOrder, Reorder),
                ]);
                random(t);
            }
            Some(Cast::Dispel) => {
                select(t, Location);
                t.push(read(Location, R::Location, AtMost).n(2));
                spells::destroy_nonunits(t, Scope::AtDestination, "auras and artifacts at target location");
            }
            Some(cast @ (Cast::Shrink | Cast::Control | Cast::Transform(_))) => {
                select(t, Selected);
                spells::ward(t);
                t.push(read(Selected, R::Location, Observe).at(Scope::Nearby));
                match cast {
                    Cast::Shrink => t.push(
                        write(Selected, R::Power, Set)
                            .n(0)
                            .when("base power")
                            .until(Lifetime::NextTurn),
                    ),
                    Cast::Control => t.push(
                        write(Selected, R::Control, Replace)
                            .layer(Layer::Control)
                            .until(Lifetime::UntilReplaced),
                    ),
                    Cast::Transform(token) => t.extend([
                        transfer(Owner, R::Realm, R::Banished, 1).when("non-token original"),
                        write(Selected, R::Form, Replace).when(token),
                        read(Selected, R::Control, Observe).when("retain controller"),
                        emit(Selected, E::Transform),
                    ]),
                    _ => unreachable!(),
                }
            }
            None => return false,
        }
        return true;
    }
    *path = "bound_operand";
    match (source, binding) {
        (Some(Bound::Aim(plan)), "aim") => units::aim(t, *plan),
        (Some(Bound::Delayed(program)), "delayed_program") => {
            return project_sleep(t, *program, key);
        }
        (Some(Bound::Resolution(i)), "resolution") => return resolutions::project(t, DEFINITIONS[*i].1, key),
        (Some(Bound::Sequence(i)), "sequence") => {
            let plan = &crate::declarations::sequences::PLANS[*i];
            let Some((range, draw)) = plan.part(ordinal) else { return false };
            if !sequence(t, &plan.ops[range]) {return false}
            zones::declared_draw(t, draw);
            return true;
        }
        (Some(Bound::Grant(g)), "minion_grants" | "minion_grants+allies_wrap_vertical") => {
            use sorcery_engine::ongoing::{Area, Grant as Modifier};
            let selector = super::selectors::selector(*g);
            let at = match selector.area {
                Area::Realm => Scope::Realm,
                Area::Nearby => Scope::Nearby,
                Area::OuterRowSites => Scope::OuterRows,
            };
            let role = if selector.allied { Ally } else { Each };
            let layer = match *g {
                Modifier::Control(..) => Layer::Control,
                Modifier::Power(..) => Layer::Power,
            };
            t.push(read(Source, R::Abilities, Present).read_at(ReadAt::Current));
            if at != Scope::Realm {
                t.push(current_input(role, R::Location, Observe, layer).at(at));
            }
            // Selector::matches compares both controllers before conditional
            // control. Eligibility by power is evaluated at each source's turn.
            if selector.allied {
                for subject in [Source, role] {
                    t.push(read(subject, R::Control, Present)
                        .read_at(ReadAt::BeforeConditionalControl).layer(layer).when("ally"));
                }
            }
            if let Modifier::Control(_, Some(n)) = *g {
                t.push(read(role, R::Power, AtMost).n(n)
                    .read_at(ReadAt::DuringConditionalControl).layer(layer));
            }
            if let Some(filter) = selector.subtype {
                t.push(current_input(role, R::Type, Present, layer)
                    .when(super::selectors::predicate(filter)))
            }
            let mut term = match *g {
                Modifier::Control(..) => write(role, R::Control, Replace),
                Modifier::Power(_, n) => write(role, R::Power, Add).n(n),
            };
            if matches!(*g, Modifier::Power(..)) {
                term.exact_at = Some(ExactAt::PowerContribution);
            }
            t.push(
                term.layer(layer).at(at)
                    .until(Lifetime::SourcePresent)
                    .when(format!("exclude_self={}", selector.other)),
            );
            if binding == "minion_grants+allies_wrap_vertical" {
                for subject in [Source, Ally] {
                    t.push(read(subject, R::Control, Present)
                        .read_at(ReadAt::Current).layer(Layer::Ability).when("vertical movement"));
                }
                t.push(
                    write(Ally, R::SelfMovement, Grant)
                        .layer(Layer::Ability)
                        .at(Scope::Realm)
                        .until(Lifetime::SourcePresent)
                        .when("allies can wrap north and south edges while source enabled"),
                );
            }
            return true;
        }
        (Some(Bound::Direct(Instruction::Lives(_))), "death_preventions") => t.extend([
            Term::new(Source, Op::Listen(E::Death)),
            write(Source, R::Existence, Prevent)
                .n(slots.preventions.unwrap())
                .layer(Layer::Replacement)
                .until(Lifetime::SourcePresent),
        ]),
        (Some(Bound::Direct(Instruction::Determine(rule))), _) if binding == rule.method() => {
            let (r, who) = match rule {
                RandomRule::OpposingByUnitController => (Opponent, Controller),
                RandomRule::AllByBearerController => (Any, Bearer),
            };
            t.extend([
                Term::new(r, Op::Listen(E::Random)),
                write(r, R::Random, Replace)
                    .layer(Layer::Replacement)
                    .until(Lifetime::SourcePresent),
                choice(who),
            ])
        }
        (Some(Bound::Reveal(i)), "end_reveal" | "genesis_reveal") => {
            let v = slots.reveals[*i].as_ref().unwrap();
            let who = match v.deck {
                DeckOwner::Opponent => Opponent,
                DeckOwner::Controller => Controller,
            };
            t.extend([
                read(who, R::Spellbook, Present).at(Scope::Top),
                Term::new(who, Op::Reveal),
                emit(who, E::Reveal),
            ]);
            if matches!(v.entry, Entry::MaySummonHere) {
                t.push(choice(Controller).branch(Branch::Optional))
            }
            t.push(read(who, R::Owner, Observe));
            t.push(
                write(Selected, R::Control, Replace)
                    .when("summoner")
                    .branch(Branch::Success),
            );
            t.push(
                transfer(who, R::Spellbook, R::Realm, 1)
                    .when(format!("minion {:?}", v.filter))
                    .branch(Branch::Success),
            );
            t.extend(summon(Selected).map(|x| x.at(Scope::Here).branch(Branch::Success)));
            if matches!(v.rest, Rest::Bottom) {
                t.push(write(who, R::DeckOrder, Reorder).branch(Branch::Alternative))
            }
        }
        (Some(Bound::When(cond, kw)), "conditional_keywords") => t.push(
            write(Source, R::Keyword, Grant)
                .when(format!("{cond:?}/{kw:?}"))
                .until(Lifetime::Continuous),
        ),
        (Some(Bound::Require(a)), "zero_unless_adjacent") => t.push(
            write(Source, R::Power, Set)
                .n(0)
                .at(Scope::Adjacent)
                .when(format!("without {a:?}"))
                .until(Lifetime::Continuous),
        ),
        (Some(Bound::TakeThenBottom(n)), "take_then_bottom") => return project_look(t, *n, key),
        _ => {
            *path = "specialist";
            if let (Some(Bound::ZonePlan(plan)), "zone_plan") = (source, binding) {
                zones::apply(t, key, *plan);
                return true;
            }
            return specialist(t, c, key, binding, source, slots);
        }
    }
    true
}
fn specialist(t: &mut Vec<Term>, c: &Card, key: &str, binding: &str, source: Option<&Bound>, slots: &Slots) -> bool {
    let reach = |diagonal| {
        if diagonal {
            Scope::Nearby
        } else {
            Scope::Adjacent
        }
    };
    macro_rules! policy {
        ($table:ident) => {
            match core::bind(c, core::$table) {
                Some(x) => x.3,
                None => return false,
            }
        };
    }
    match binding {
        "companion_rule" => {
            let CompanionRule::SummonThenFlip {
                first_turn_site_action,
                tap: companion,
                enemy_entry_damage,
            } = policy!(COMPANION_RULE);
            match key {
                "Activated/0" => {
                    units::site_action(t, true);
                    t.extend(summon(Ally).map(|x| {
                        x.when(format!("first turn site action {first_turn_site_action:?}"))
                            .at(Scope::Here)
                    }))
                }
                "Activated/1" => {
                    tap(t);
                    t.extend(
                        summon(Ally)
                            .map(|x| x.when(format!("{companion:?}")).at(Scope::Here)),
                    );
                    t.push(write(Source, R::Form, Replace))
                }
                "Activated/2" => units::site_action(t, true),
                "Static/0" => {
                    t.push(
                        Term::new(Enemy, Op::Listen(E::Entry))
                            .at(Scope::Nearby)
                            .when("allied site"),
                    );
                    t.extend(damage(Enemy, enemy_entry_damage.into()))
                }
                _ => return false,
            }
        }
        "attack_kill" => {
            t.extend([
                Term::new(Source, Op::Listen(E::Attack)),
                Term::new(Enemy, Op::Listen(E::Death)).when("killed by attack"),
            ]);
            match policy!(ATTACK_KILL) {
                AttackKill::DrawSpells { count, optional } => {
                    if optional {
                        t.push(choice(Controller))
                    }
                    t.extend(draw(Controller, count as i32).map(|x| {
                        x.branch(if optional {
                            Branch::Optional
                        } else {
                            Branch::Success
                        })
                    }))
                }
                AttackKill::UntapBearer { enemy_only } => {
                    t.push(write(Bearer, R::Tapped, Clear).when(format!("enemy_only={enemy_only}")))
                }
            }
        }
        "turn_event" => match policy!(TURN_EVENT) {
            TurnEvent::StartDrawIfEquipped { cards } => {
                t.push(read(Source, R::Equipment, Present));
                zones::declared_draw(t, cards)
            }
            TurnEvent::StartMoveKillOtherMinions { tap, diagonal } => {
                if tap {
                    t.push(write(Source, R::Tapped, Set))
                }
                t.push(choice(Controller).at(reach(diagonal)));
                t.extend(movement(Source));
                t.extend([
                    write(Each, R::Existence, Remove)
                        .when("other minions")
                        .branch(Branch::OnArrival),
                    emit(Each, E::Death).branch(Branch::OnArrival),
                ])
            }
            TurnEvent::EndAttachIfAbandoned { diagonal } => t.extend([
                read(Source, R::Equipment, Absent),
                choice(Controller).at(reach(diagonal)),
                write(Selected, R::Equipment, Grant),
            ]),
            TurnEvent::EndDieUnlessAttacked { unless_fought } => {
                t.push(read(Source, R::Attack, Absent).when(format!("fought={unless_fought}")));
                kill(t, Source)
            }
        },
        "printed_redirection" => {
            let Some((_, r, after)) = slots.redirect else {
                return false;
            };
            if key == "Death/0" && after {
                t.push(Term::new(Source, Op::Listen(E::Death)).when("fatal redirected damage"));
                t.extend(zones::declared_for(Controller, 1).map(|x| x.when("death from redirected damage")));
                return true;
            }
            if key != "Static/0" {
                return false;
            }
            use crate::declarations::Reach as Range;
            let at = match r.reach {
                Range::Anywhere => Scope::Realm,
                Range::Adjacent => Scope::Adjacent,
                Range::Nearby => Scope::Nearby,
            };
            t.push(
                Term::new(Selected, Op::Listen(E::Damage))
                    .at(at)
                    .when(format!("{:?}", r.protected)),
            );
            use crate::declarations::Protected;
            let replacement = Layer::Replacement;
            t.push(current_input(Source, R::Control, Observe, replacement).when("redirect chooser"));
            match r.protected {
                Protected::Ally | Protected::Avatar => t.push(
                    current_input(Selected, R::Control, Observe, replacement).when("same controller"),
                ),
                Protected::AvatarOrRoyalty => t.push(
                    current_input(Selected, R::Type, Observe, replacement).when("Avatar or royalty"),
                ),
            }
            if !matches!(r.reach, Range::Anywhere) {
                t.push(current_input(Selected, R::Location, Present, replacement).at(at));
            }
            if r.optional {
                t.push(choice(Controller).branch(Branch::Optional))
            }
            t.extend([
                write(Selected, R::Damage, Replace).layer(Layer::Replacement),
                write(Source, R::Damage, Add).range(0, None),
            ]);
        }
        "payment" => return super::payments::analyse(c, key, t),
        "targeted" => {
            use super::targeted::ops::Rule::*;
            let Some(&Bound::Targeted((selection, caster, op), part)) = source else {
                return false;
            };
            let domain = crate::declarations::Target::of(selection);
            let targeted = selection.is_some_and(|selection| selection.targeted());
            let pick = if targeted { select } else { choose };
            use super::targeted::Part;
            match part {
                Part::Permission => {
                    t.push(read(Source, R::Abilities, Present).when(format!("caster={caster:?}")));
                    return true;
                }
                Part::Cast => t.push(read(Source, R::Abilities, Present)
                    .when(format!("caster={caster:?} selector={domain:?}"))),
                Part::Effect => t.push(read(Selected, R::Location, Observe)
                    .when(format!("selector={domain:?}"))),
            }
            // Ward only blocks a hostile target, not an independent
            // continuation. Disabled minions and artifacts have no Ward.
            if targeted && matches!(op, ControlThisTurn { .. } | KillTarget | BurrowTarget
                | Banish { .. } | Transform { .. } | SilenceThisTurn { .. }
                | SummonAdjacent { .. } | KillTribeAndTarget { .. } | RandomLanding { .. })
            {
                spells::ward(t);
            }
            match op {
                DamageUnit { amount, untap } => {
                    pick(t, Selected);
                    t.extend(damage(Selected, amount.into()));
                    if untap {
                        t.push(write(Selected, R::Tapped, Clear))
                    }
                }
                ControlThisTurn { untap } => {
                    pick(t, Selected);
                    t.push(write(Selected, R::Control, Replace).until(Lifetime::Turn));
                    if untap {
                        t.push(write(Selected, R::Tapped, Clear))
                    }
                }
                WardTarget => {
                    pick(t, Selected);
                    t.push(write(Selected, R::Ward, Set))
                }
                KillTarget => {
                    pick(t, Selected);
                    kill(t, Selected)
                }
                BurrowTarget => {
                    pick(t, Selected);
                    t.push(write(Selected, R::Region, Replace).when("underground"))
                }
                Banish { include_carried } => t.push(
                    transfer(Selected, R::Realm, R::Banished, 1)
                        .when(format!("carried={include_carried}")),
                ),
                Transform { form } => t.extend([
                    write(Selected, R::Form, Replace).when(format!("{form:?}")),
                    emit(Selected, E::Transform),
                ]),
                SacrificeSite { draw_sites } => t.extend([
                    emit(Location, E::Sacrifice),
                    write(Location, R::Site, Remove),
                    transfer(Controller, R::Atlas, R::Hand, draw_sites as i32),
                    emit(Controller, E::Draw).n(draw_sites as i32),
                ]),
                Boost {
                    keyword,
                    power,
                    heal,
                    draw: n,
                } => {
                    if power != 0 {
                        t.push(
                            write(Selected, R::Power, Add)
                                .n(power)
                                .until(Lifetime::Turn),
                        )
                    }
                    if heal != 0 {
                        t.push(write(Controller, R::Health, Add).n(heal))
                    }
                    if !matches!(keyword, super::targeted::ops::KeywordEffect::NoKeyword) {
                        t.push(
                            write(Selected, R::Keyword, Grant)
                                .when(format!("{keyword:?}"))
                                .until(Lifetime::Turn),
                        )
                    }
                    if n > 0 {
                        t.extend(draw(Controller, n as i32))
                    }
                }
                Summon {
                    at,
                    token,
                    count,
                    draw: n,
                } => {
                    t.extend(
                        summon(Ally).map(|x| x.n(count).when(format!("At{at:?}/{token:?}"))),
                    );
                    if n > 0 {
                        t.extend(draw(Controller, n as i32))
                    }
                }
                SummonAdjacent { token, count } => t.extend(
                    summon(Ally)
                        .map(|x| x.n(count).at(Scope::Adjacent).when(format!("{token:?}"))),
                ),
                SilenceThisTurn { tap, draw: n } => {
                    t.push(write(Selected, R::Abilities, Clear).until(Lifetime::Turn));
                    if tap {
                        t.push(write(Selected, R::Tapped, Set))
                    }
                    if n > 0 {
                        t.extend(draw(Controller, n as i32))
                    }
                }
                AirborneUntilStart { draw: n } => {
                    t.push(
                        write(Selected, R::Keyword, Grant)
                            .when("Airborne")
                            .until(Lifetime::NextTurn),
                    );
                    if n > 0 {
                        t.extend(draw(Controller, n as i32))
                    }
                }
                MovementAndDraw { steps } => {
                    zones::choose_draw(t, 1);
                    t.push(write(Selected, R::Movement, Add).n(steps).until(Lifetime::Turn));
                }
                RecoverDeadMinion => t.push(transfer(Controller, R::Cemetery, R::Hand, 1)),
                DamageSurface { base, per_site } => {
                    pick(t, Location);
                    t.extend([
                        read(Controller, R::Hand, Observe).when("count sites"),
                        read(Each, R::Region, Present).when("surface of target site"),
                        emit(Each, E::Damage)
                            .range(base.into(), None)
                            .when(format!("single packet, base plus {per_site} per held site")),
                        write(Each, R::Damage, Add).range(0, None),
                        emit(Each, E::Death).when("lethal"),
                    ]);
                }
                Stealth { draw_on_enemy_site } => {
                    t.extend([
                        choice(Controller),
                        write(Ally, R::Stealth, Set).when("allied minion"),
                    ]);
                    if draw_on_enemy_site {
                        t.extend([
                            read(Ally, R::Location, Observe),
                            read(Location, R::Control, Observe),
                        ]);
                        t.extend(draw(Controller, 1).map(|x| x.when("occupying enemy site")));
                        t.push(
                            transfer(Controller, R::Atlas, R::Hand, 1)
                                .branch(Branch::Alternative)
                                .when("site draw instead"),
                        );
                    }
                }
                FloodAndDraw { airborne } => {
                    pick(t, Location);
                    t.extend([
                        read(Location, R::Ward, Observe),
                        write(Location, R::Ward, Clear).when("enemy Ward replaces flood"),
                        write(Location, R::Water, Set).until(Lifetime::Turn),
                    ]);
                    if airborne {
                        t.push(
                            write(Each, R::Keyword, Grant)
                                .until(Lifetime::Turn)
                                .at(Scope::AtDestination)
                                .when("Airborne for surface minions after flood"),
                        );
                    }
                    zones::choose_draw(t, 1);
                }
                DisarmEnemies { strike_first } => {
                    t.extend([
                        read(Enemy, R::Equipment, Observe),
                        write(Enemy, R::Equipment, Clear).when("droppable artifacts"),
                        write(Enemy, R::Cargo, Clear).when("drop at carrier location"),
                        read(Enemy, R::Location, Observe).when("remain at bearer location"),
                    ]);
                    if strike_first {
                        t.push(
                            write(Ally, R::Initiative, Grant)
                                .until(Lifetime::Turn)
                                .when("strike first"),
                        );
                    }
                }
                MinionsDamageSites { amount, skip_untap } => {
                    t.extend(
                        [
                            read(Each, R::Location, Observe),
                            read(Location, R::Site, Present),
                        ]
                        .into_iter()
                        .chain(damage_site(amount))
                        .chain([
                            choice(Controller).when("artifact there"),
                            emit(Selected, E::Destroy),
                            write(Selected, R::Existence, Remove).when("artifact there"),
                            transfer(Owner, R::Realm, R::Cemetery, 1).when("artifact there"),
                            write(Each, R::Tapped, Set),
                        ])
                        .map(|x| x.branch(Branch::PerItem).when("each minion")),
                    );
                    if skip_untap {
                        t.push(write(Each, R::SkipUntap, Set).until(Lifetime::NextUntap));
                    }
                }
                DivideMaxLife { divisor } => t.extend([
                    read(Each, R::MaxLife, Observe),
                    write(Each, R::MaxLife, Replace)
                        .when(format!("Avatar maximum divided by {divisor}, minimum one")),
                    write(Each, R::Life, Set).when("clamp to lower maximum"),
                ]),
                SurfaceAll { from, token, count } => {
                    pick(t, Location);
                    t.extend([
                        read(Each, R::Region, Observe).when(format!("from {from:?}")),
                        write(Each, R::Region, Replace)
                            .at(Scope::AtDestination)
                            .when("surface all occupants"),
                        emit(Each, E::Move),
                    ]);
                    t.extend(summon(Ally).map(|x| {
                        x.n(count)
                            .when(format!("{token:?}"))
                            .at(Scope::AtDestination)
                    }));
                }
                SummonCollectionPair { first, second } => {
                    t.extend([read(Location, R::Control, Present), choice(Controller)]);
                    for token in [first, second] {
                        t.push(
                            transfer(Controller, R::Collection, R::Realm, 1)
                                .when(format!("{token:?} available")),
                        );
                        t.extend(summon(Ally).map(|x| {
                            x.at(Scope::AtDestination)
                                .branch(Branch::Success)
                                .when(format!("{token:?}"))
                        }));
                    }
                }
                SacrificeMinions { power_each } => {
                    t.extend(
                        [
                            read(Each, R::Control, Observe),
                            emit(Each, E::Sacrifice),
                            emit(Each, E::Death),
                            write(Each, R::Existence, Remove),
                            transfer(Owner, R::Realm, R::Cemetery, 1).when("non-token"),
                            write(Any, R::Power, Add)
                                .n(power_each)
                                .until(Lifetime::Permanent)
                                .when("sacrificing Avatar"),
                        ]
                        .map(|x| x.branch(Branch::PerItem).when("per sacrificed minion")),
                    );
                }
                DestroyOccupiedSiteAndArtifacts => {
                    t.extend([
                        choice(Controller),
                        read(Ally, R::Location, Observe),
                        write(Location, R::Site, Replace).when("rubble"),
                    ]);
                    spells::destroy_nonunits(t, Scope::AtDestination, "ally's site and artifacts there");
                }
                KillTribeAndTarget { tribe } => {
                    pick(t, Selected);
                    t.push(read(Selected, R::Type, Absent).when(format!("outside {tribe:?}")));
                    spells::remove(t, Scope::Realm, &format!("all {tribe:?}"), R::Cemetery);
                    kill(t, Selected);
                }
                DestroyArtifactOrDisabledMinion => {
                    pick(t, Selected);
                    t.push(read(Selected, R::Disabled, Present).when("if minion"));
                    spells::destroy_chosen(t, Scope::Nearby, "one targeted artifact or disabled minion");
                }
                TapAlliesToRevealAndCast => {
                    t.extend([
                        choice(Controller).branch(Branch::PerItem),
                        read(Ally, R::Tapped, Absent).at(Scope::Nearby),
                        write(Ally, R::Tapped, Set).at(Scope::Nearby),
                        read(Controller, R::Spellbook, Observe).at(Scope::Top),
                        Term::new(Controller, Op::Reveal)
                            .range(0, None)
                            .when("one per tapped ally"),
                        emit(Controller, E::Reveal),
                        choice(Controller),
                        write(Controller, R::CastCost, Set)
                            .n(0)
                            .when("one legal revealed spell"),
                        emit(Controller, E::Cast).branch(Branch::Success),
                        write(Controller, R::DeckOrder, Reorder).when("rest to bottom"),
                    ]);
                }
                RandomLanding { include_self } => {
                    pick(t, Selected);
                    random(t);
                    t.extend([
                        read(Location, R::Site, Observe).when("uniform square"),
                        read(Selected, R::Keyword, Observe).when("Voidwalk"),
                        transfer(Selected, R::Realm, R::Banished, 1)
                            .when("void without Voidwalk")
                            .branch(Branch::Alternative),
                        write(Selected, R::Region, Replace).when("surface or void"),
                        read(Selected, R::Power, Observe).when("after landing"),
                    ]);
                    t.extend(movement(Selected).map(|x| x.when("legal forced landing")));
                    t.extend(
                        [
                            emit(Each, E::Damage).range(0, None),
                            write(Each, R::Damage, Add).range(0, None),
                            emit(Each, E::Death).when("lethal"),
                        ]
                        .map(|x| {
                            x.branch(Branch::OnArrival).when(format!(
                                "surface occupants, landing power, include self={include_self}"
                            ))
                        }),
                    );
                }
            }
        }
        "spell_plan" => {
            let Some(op) = core::spell(c) else { return false };
            return spells::plan(t, key, op);
        }
        "spell_sequence" => match policy!(SPELL_SEQUENCE) {
            SpellSequence::RandomFreeCopyThenOffer {
                magic_only,
                next_player,
            } => {
                random(t);
                t.extend([
                    read(Selected, R::Form, Observe).when("copy source"),
                    emit(Controller, E::Cast).when(format!("free copy magic_only={magic_only}")),
                ]);
                if next_player {
                    t.extend([
                        choice(Opponent).branch(Branch::Optional),
                        read(Source, R::Form, Observe)
                            .branch(Branch::Delayed)
                            .when("copy source"),
                        emit(Opponent, E::Cast)
                            .branch(Branch::Delayed)
                            .when("accepted offer to copy spell"),
                    ]);
                }
                t.extend([
                    write(Controller, R::CastCost, Set).n(0).when("random copy"),
                    write(Controller, R::CastThreshold, Prevent)
                        .when("ignore requirements for random copy"),
                    choice(Controller).when("legal targets of copy"),
                ]);
            }
            SpellSequence::SacrificeCasterOrLoseHalf { round_up, draw: n } => {
                t.extend([
                    choice(Controller),
                    emit(Source, E::Sacrifice),
                    write(Source, R::Existence, Remove).when("caster sacrificed"),
                    emit(Source, E::Death).when("caster sacrificed"),
                    transfer(Owner, R::Realm, R::Cemetery, 1).when("physical caster sacrificed"),
                    write(Controller, R::Life, Remove)
                        .when(format!("half round_up={round_up}"))
                        .branch(Branch::Alternative),
                ]);
                zones::declared_draw(t, n);
            }
            SpellSequence::FloodRealmAndSubmerge { spare_one_per_type } => match key {
                "Cast/0" => flood_realm(t),
                "Cast/1" => submerge_realm(t, spare_one_per_type),
                _ => return false,
            },
            SpellSequence::RearrangeTwoByTwo { burrow } => match key {
                "Cast/0" => t.extend([
                    choice(Controller),
                    write(Location, R::Site, Reorder).n(4).branch(Branch::Optional),
                    read(Each, R::Location, Observe)
                        .when("normal-size occupants before permutation"),
                    write(Each, R::Location, Replace)
                        .when("follow rearranged site")
                        .branch(Branch::Optional),
                    read(Location, R::Site, Observe).when("occupied squares in chosen two by two"),
                ]),
                "Cast/1" if burrow => t.extend([
                    write(Each, R::Region, Replace).when("burrow"),
                    emit(Each, E::Move).branch(Branch::Success),
                ]),
                _ => return false,
            },
        },
        "allocation" => return slots.allocation.is_some_and(|plan| allocation::project(t, plan, key)),
        "immediate_magic" => {
            let Some(&Bound::Immediate(id)) = source else {
                return false;
            };
            let (_, selection, op) = crate::declarations::IMMEDIATE_MAGIC_RULES[id];
            spells::immediate(t, crate::declarations::Target::of(selection), op);
        }
        "magic_rule" => {
            let Some(&Bound::Magic((target, rule))) = source else {
                return false;
            };
            spells::spell(t, target, rule);
        }
        "turn_power_factor" => {
            let Some(n) = slots.layers.iter().find_map(|(_, rule)| match rule {
                layers::Rule::MultiplyThisTurn(n) => Some(*n),
                _ => None,
            }) else { return false };
            t.extend([
                read(Selected, R::Power, Observe),
                write(Selected, R::Power, Multiply)
                    .n(n)
                    .until(Lifetime::Turn)
                    .layer(Layer::Power),
            ]);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redirect_eligibility_follows_reach_and_recipient_without_reading_accumulated_damage() {
        use crate::declarations::{Protected, Reach, REDIRECTIONS};
        for &(kind, text, rule) in REDIRECTIONS {
            let card: Card = serde_json::from_value(serde_json::json!({
                "name": "Renamed", "type": kind, "text": text, "keywords": {}, "script": {}
            })).unwrap();
            let mut terms = vec![];
            let slots = crate::catalog::instructions(&card);
            assert!(specialist(&mut terms, &card, "Static/0", "printed_redirection", None, &slots));
            let reads = |resource| terms.iter().any(|t| t.role == Selected
                && matches!(t.op, Op::Read(r, _) if r == resource)
                && t.layer == Some(Layer::Replacement)
                && t.read_at == Some(ReadAt::Current));
            let royalty = matches!(rule.protected, Protected::AvatarOrRoyalty);
            assert_eq!(reads(R::Type), royalty);
            assert_eq!(reads(R::Control), !royalty);
            assert_eq!(reads(R::Location), !matches!(rule.reach, Reach::Anywhere));
            assert!(!terms.iter().any(|t| matches!(t.op, Op::Read(R::Damage, _))));
            assert!(terms.iter().any(|t| t.op == Op::Write(R::Damage, Add) && t.layer.is_none()));
        }
    }

    #[test]
    fn group_strikes_follow_scope_audience_and_successful_movement() {
        use crate::declarations::sequences::ops::{Actors, Audience, Strikes::*};
        use SequenceOp::{ChooseWalker, FinishPath, OfferStep, RecordArrival, StartPath, StrikeHere, TakeStep};
        for (audience, victim) in [
            (Audience::Enemies, Enemy), (Audience::Everyone, Each), (Audience::Allies, Ally),
        ] {
            for (effect, scope) in [(NoStrikes, None), (AlongPath(audience), Some(Scope::AlongPath))] {
                let mut t = vec![];
                assert!(sequence(&mut t, &[
                    ChooseWalker(Actors::One), StartPath(effect), OfferStep(3), TakeStep,
                    RecordArrival(effect), FinishPath(Actors::One, effect),
                ]));
                assert!(t.iter().any(|x| x.op == Op::Write(R::Location, Replace)
                    && x.quantity == Some(Bounds { min: 0, max: Some(3) })));
                let damage = t.iter().find(|x| x.op == Op::Write(R::Damage, Add));
                assert_eq!(damage.map(|x| x.scope), scope);
                if let Some(hit) = damage {
                    assert_eq!(hit.role, victim);
                    assert_eq!(hit.branch, Branch::PerItem);
                    assert!(hit.enclosing.contains(&Branch::OnArrival));
                }
            }
            let mut t = vec![];
            assert!(sequence(&mut t, &[StrikeHere(audience)]));
            for op in [Op::Emit(E::Damage), Op::Write(R::Damage, Add), Op::Emit(E::Death)] {
                let hit = t.iter().find(|x| x.op == op).unwrap();
                assert_eq!((hit.role, hit.scope), (victim, Scope::AtDestination));
                assert!(!hit.enclosing.contains(&Branch::OnArrival));
            }
        }
    }

    #[test]
    fn damage_amount_does_not_duplicate_site_mutations() {
        use crate::declarations::sequences::ops::{Audience, Damage};
        for (amount, limit) in [(Damage::PrintedPower, None), (Damage::Fixed(3), Some(3))] {
            let mut t = vec![];
            assert!(sequence(&mut t, &[SequenceOp::DamageSites(amount, Audience::Enemies)]));
            for op in [Op::Emit(E::Damage), Op::Write(R::Damage, Add), Op::Emit(E::Death)] {
                let mut hits = t.iter().filter(|x| x.op == op);
                let term = hits.next().unwrap();
                assert_eq!((term.role, term.branch), (Enemy, Branch::PerItem));
                if op == Op::Emit(E::Damage) {
                    assert_eq!(term.quantity.unwrap().max, limit);
                }
                assert!(hits.next().is_none(), "duplicate {op:?}");
            }
            assert_eq!(t.iter().filter(|term| term.op == Op::Transfer(R::Escrow, R::Banished)).count(), 1);
        }
    }

    #[test]
    fn batch_membership_and_step_legality_have_distinct_read_times() {
        use crate::declarations::sequences::ops::Audience;
        use SequenceOp::*;
        for (audience, role) in [
            (Audience::Allies, Role::Ally),
            (Audience::Enemies, Enemy),
            (Audience::Everyone, Each),
        ] {
            let mut terms = Vec::new();
            sequence(&mut terms, &[FreezeObjects(audience), ChoosePush, PushOne]);
            let timed: Vec<_> = terms.iter().filter_map(|term| {
                Some((term.read_at?, term.op, term.role, term.scope, term.branch))
            }).collect();
            assert_eq!(timed, [
                (ReadAt::ResolutionStart, Op::Read(R::Location, Present), role,
                    Scope::AtDestination, Branch::Always),
                (ReadAt::EachStep, Op::Read(R::Location, Observe), role,
                    Scope::Adjacent, Branch::PerItem),
            ]);
        }
    }

    #[test]
    fn sequence_roles_and_nested_guards_follow_the_operations() {
        use crate::declarations::sequences::ops::{Side, StrikeGuard};
        let mut t = vec![];
        sequence(
            &mut t,
            &[
                SequenceOp::CheckCastPair,
                SequenceOp::ChooseContact, SequenceOp::PushToContact,
                SequenceOp::Strike(StrikeGuard::Together, crate::declarations::sequences::ops::Striker::DeclaredMover),
            ],
        );
        assert_eq!(
            t.iter()
                .filter(|x| x.op == Op::Read(R::Tapped, Present))
                .map(|x| x.role)
                .collect::<Vec<_>>(),
            [Secondary]
        );
        assert!(
            t.iter()
                .any(|x| x.op == Op::Emit(E::Strike) && x.role == Selected)
        );
        assert_eq!(
            t.iter()
                .filter(|term| term.op == Op::Write(R::Ward, Clear) && term.branch == Branch::Alternative)
                .map(|term| term.role)
                .collect::<Vec<_>>(),
            [Selected, Secondary]
        );
        for sides in [
            [Side::Controller, Side::Opponent],
            [Side::Opponent, Side::Controller],
        ] {
            t.clear();
            sequence(&mut t, &[SequenceOp::OfferAdjacent(sides), SequenceOp::PlayAdjacent]);
            assert_eq!(
                t.first().unwrap().role == Controller,
                sides[0] == Side::Controller
            );
        }
        t.clear();
        sequence(&mut t, &[SequenceOp::MayStep, SequenceOp::StepActor]);
        let entry = t.iter().find(|x| x.op == Op::Emit(E::Entry)).unwrap();
        assert_eq!(
            (entry.branch, entry.enclosing.as_slice()),
            (Branch::Optional, &[Branch::OnArrival][..])
        );
    }
    #[test]
    fn only_targeting_an_artifact_can_pull_its_bearer_down() {
        use crate::operand::Region::*;
        for region in [Underground, Underwater] {
            for (op, brings_bearer) in [
                (Operand::DepthSite(region), false),
                (Operand::DepthTarget(region), true),
            ] {
                let mut terms = Vec::new();
                assert!(operand(&mut terms, &op));
                assert_eq!(terms.iter().any(|term| term.role == Bearer), brings_bearer);
                assert!(terms.iter().any(|term| term.op == Op::Write(R::Equipment, Clear)));
            }
        }
    }

    #[test]
    fn primitive_operands_survive_ordered_composition() {
        use crate::operand::{Draw::*, Region::*};
        use Operand::*;
        let primitives = |n: u8| {
            let amount = i16::from(n);
            let target = if n == 1 {
                Target::ChosenUnit
            } else {
                Target::SelfUnit
            };
            let depth = if n == 1 { Underwater } else { Underground };
            let duration = if n == 1 {
                Duration::Permanent
            } else {
                Duration::EndOfTurn
            };
            vec![
                Damage(amount),
                Area(amount, target),
                Heal(amount),
                GainLife(amount, Recipient::Controller),
                LoseLife(amount, Recipient::Opponent),
                DrawAtlas(n),
                DrawSpellbook(n),
                DrawCounted(SitesWhenBehind(n)),
                MillSpellbook(n),
                DamageSite(amount),
                GainMana(n),
                DiscardRandom(n, Recipient::Opponent),
                SummonToken(if n == 1 { "Foot Soldier" } else { "Skeleton" }.into()),
                TapUnit(target),
                UntapUnit(target),
                ModifyPower(n as i8, duration),
                GrantKeyword(crate::operand::GrantedKeyword::Ward, duration, target),
                RemoveStealth(target),
                DepthSite(depth),
                DepthTarget(depth),
            ]
        };
        let project = |ops: &[Operand]| {
            let mut terms = vec![];
            assert!(project_program(&mut terms, ops), "{ops:?}");
            terms
        };
        let render = |ops: &[Operand]| crate::operand::Hook::fixed(ops).render();
        let changed = |a: &Operand, b: &Operand| {
            let before = std::slice::from_ref(a);
            let after = std::slice::from_ref(b);
            assert_ne!(project(before), project(after), "{a:?} vs {b:?}");
            assert_ne!(render(before), render(after), "{a:?} vs {b:?}");
        };
        let mut all = primitives(1);
        for (a, b) in all.iter().zip(primitives(2)) {
            changed(a, &b);
        }
        for (a, b) in [
            (
                GainLife(1, Recipient::Controller),
                GainLife(1, Recipient::Opponent),
            ),
            (
                LoseLife(1, Recipient::Controller),
                LoseLife(1, Recipient::Opponent),
            ),
            (
                DiscardRandom(1, Recipient::Controller),
                DiscardRandom(1, Recipient::Opponent),
            ),
            (
                Area(1, Target::NearbyAllies(true)),
                Area(1, Target::NearbyAllies(false)),
            ),
            (
                ModifyPower(1, Duration::Permanent),
                ModifyPower(1, Duration::EndOfTurn),
            ),
            (
                GrantKeyword(crate::operand::GrantedKeyword::Ward, Duration::Permanent, Target::ChosenUnit),
                GrantKeyword(crate::operand::GrantedKeyword::Stealth, Duration::Permanent, Target::ChosenUnit),
            ),
        ] {
            changed(&a, &b);
        }
        all.extend([
            KillUnit,
            BanishUnit,
            BounceUnit,
            DestroySite,
            FloodSite,
            Dispel,
            WrathOfTheSea,
            TheFlood,
            RealmFlood,
            DestroyRandomArtifact,
            DrawCounted(SpellPerVoidMinion),
            DrawCounted(SpellPerAdjacentSiteCopy),
        ]);
        for a in &all {
            let left = project(std::slice::from_ref(a));
            for b in &all {
                let mut expected = left.clone();
                expected.extend(project(std::slice::from_ref(b)));
                let first = render(std::slice::from_ref(a));
                let second = render(std::slice::from_ref(b));
                assert_eq!(
                    render(&[a.clone(), b.clone()]),
                    format!(
                        "{}, {}",
                        first.strip_suffix(']').unwrap(),
                        second.strip_prefix("&[").unwrap()
                    )
                );
                assert_eq!(
                    project(&[a.clone(), b.clone()]),
                    expected,
                    "{a:?} then {b:?}"
                );
            }
        }
    }

    #[test]
    fn every_damage_operand_changes_the_requested_amount() {
        for amount in 1..=255 {
            let mut v = vec![];
            assert!(operand(&mut v, &Operand::Damage(amount)));
            let request = v.iter().find(|t| t.op == Op::Emit(E::Damage)).unwrap();
            assert_eq!(
                request.quantity,
                Some(Bounds {
                    min: amount.into(),
                    max: Some(amount.into())
                })
            );
            assert!(v.iter().any(|t| t.op == Op::Read(R::Targetable, Present)));
        }
    }
    #[test]
    fn renamed_selection_is_bound_by_its_program_and_operands() {
        let mut card:Card=serde_json::from_value(serde_json::json!({"name":"A","type":"Avatar","text":core::AVATAR_ACTIVATION.rows[0].1, "keywords":{},"script":{}})).unwrap();
        let mut terms = vec![];
        let mut second = vec![];

        let project = |terms: &mut Vec<Term>, card: &Card| {
            assert_eq!(
                units::project(terms, RuleInput::fixture(
                    card, &crate::catalog::instructions(card), &card.text, "Activated/0", "avatar_activation",
                )),
                Some(true)
            );
        };
        project(&mut terms, &card);
        card.name = "Fresh printing".into();
        project(&mut second, &card);
        assert!(terms.iter().any(|t| t.op == Op::Emit(E::Summoned)));
        assert_eq!(terms, second);
    }
    #[test]
    fn declarations_retain_decision_order_and_targeting() {
        let mut before = vec![];
        let mut after = vec![];
        resolution(
            &mut before,
            Program::Order(&[
                DeckOp::MayBottom,
                DeckOp::OpponentMayExchange,
                DeckOp::Draw(1),
            ]),
        );
        resolution(
            &mut after,
            Program::Order(&[
                DeckOp::OpponentMayExchange,
                DeckOp::MayBottom,
                DeckOp::Draw(2),
            ]),
        );
        assert_eq!(before[0].role, Controller);
        assert_eq!(after[0].role, Opponent);
        assert_ne!(before.last(), after.last());
        for targeted in [false, true] {
            let mut v = vec![];
            let c = Choice {
                reach: Reach::Adjacent,
                select: if targeted {
                    crate::dsl::selection::Selection::Target(Subject::EnemyMinion)
                } else {
                    crate::dsl::selection::Selection::Choose(Subject::EnemyMinion)
                },
                outcome: Outcome::Untap,
                heal_instead: None,
            };
            assert!(resolution(&mut v, Program::Select(c)));
            assert_eq!(
                v.iter().any(|x| x.op == Op::Read(R::Targetable, Present)),
                targeted
            );
        }
    }
}

// Looking reveals a private prefix. Only the second clause consumes the
// selection. The actual window is capped by the remaining spellbook.
fn project_look(t: &mut Vec<Term>, n: u8, key: &str) -> bool {
    use super::flow::{look, Step};
    match look(n, key) {
        Some(Step::Look(n)) => {
            let limit = Some(i32::from(n));
            t.extend([
                read(Controller, R::Spellbook, Observe).at(Scope::Top).range(0, limit),
                read(Controller, R::DeckOrder, Observe).at(Scope::Top),
                Term::new(Controller, Op::Hidden).at(Scope::Top).range(0, limit),
            ]);
        }
        Some(Step::TakeAndBottom(n)) => {
            t.extend([
                choice(Controller).branch(Branch::Success),
                committed_transfer(Controller, R::Spellbook, R::Hand),
            ]);
            if n > 1 {
                t.push(write(Controller, R::DeckOrder, Reorder)
                    .range(0, Some(i32::from(n) - 1))
                    .branch(Branch::Success));
            }
        }
        _ => return false,
    }
    true
}

#[test]
fn private_window_and_selection_have_disjoint_effects() {
    for n in [1, 3, 7, u8::MAX] {
        let mut look = vec![];
        let mut take = vec![];
        assert!(project_look(&mut look, n, "Cast/0"));
        assert!(project_look(&mut take, n, "Cast/1"));
        assert!(!project_look(&mut take, n, "Cast/2"));
        assert!(look.iter().all(|term| term.scope == Scope::Top
            && matches!(term.op, Op::Read(_, _) | Op::Hidden)));
        let hidden = look.iter().find(|term| term.op == Op::Hidden).unwrap();
        assert_eq!(hidden.quantity, Some(Bounds { min: 0, max: Some(n.into()) }));
        assert!(take.iter().all(|term| term.branch == Branch::Success));
        let moved = take.iter().filter(|term| term.op == Op::Transfer(R::Spellbook, R::Hand));
        assert_eq!(moved.count(), 1);
        let order = take.iter().find(|term| term.op == Op::Write(R::DeckOrder, Reorder));
        assert_eq!(order.and_then(|term| term.quantity), (n > 1).then_some(Bounds {
            min: 0, max: Some(i32::from(n) - 1),
        }));
    }
}

fn project_sleep(
    t: &mut Vec<Term>,
    program: super::delayed::ops::SleepUntilHurt,
    key: &str,
) -> bool {
    use super::flow::Step;
    match program.step(key) {
        Some(Step::Sleep(program)) => {
            choose(t, Ally);
            match program.choose {
                super::delayed::ops::Sleeper::AlliedSpellcaster => {
                    t.push(read(Ally, R::Keyword, Present).when("Spellcaster eligible for disable"))
                }
                super::delayed::ops::Sleeper::AlliedMinion => {
                    t.push(read(Ally, R::Type, Present).when("minion"))
                }
            }
            t.push(
                write(Ally, R::Disabled, Set)
                    .until(Lifetime::Delayed)
                    .application(Application::Begin)
                    .when("asleep until hurt or awakened"),
            );
            if program.next_start.is_some() {
                t.push(
                    write(Ally, R::Activation, Set)
                        .branch(Branch::Success)
                        .until(Lifetime::NextTurn)
                        .when("schedule wake choice"),
                );
            }
        }
        Some(Step::Wake(search)) => {
            t.extend([
                read(Ally, R::Disabled, Present)
                    .application(Application::RequireSame { origin: "Cast/0".into() })
                    .when("original sleep application still active"),
                choice(Controller).branch(Branch::Optional).when("may wake"),
                write(Ally, R::Disabled, Clear)
                    .branch(Branch::Optional)
                    .when("awaken"),
            ]);
            let Some(search) = search else { return true };
            if search.filter == super::delayed::ops::SearchFilter::MinionOnly {
                t.push(
                    read(Controller, R::Type, Present)
                        .branch(Branch::Optional)
                        .when("minion in spellbook"),
                );
            }
            t.extend([
                read(Controller, R::Search, Observe)
                    .branch(Branch::Optional)
                    .when("spellbook"),
                Term::new(Controller, Op::Hidden)
                    .branch(Branch::Optional)
                    .when("private search"),
                choice(Controller)
                    .branch(Branch::Optional)
                    .when(format!("spellbook card: {:?}", search.filter)),
                transfer(Controller, R::Spellbook, R::Hand, 1)
                    .branch(Branch::Optional)
                    .branch(Branch::Success),
            ]);
        }
        Some(Step::Shuffle) => {
            let start = t.len();
            t.push(
                write(Controller, R::DeckOrder, Reorder)
                    .branch(Branch::Success)
                    .when("shuffle spellbook after searching if needed"),
            );
            random(t);
            for term in &mut t[start..] {
                term.enclosing.extend([Branch::Delayed, Branch::Optional]);
                term.branch = Branch::Success;
            }
        }
        _ => return false,
    }
    true
}

#[test]
fn sleep_projection_only_includes_declared_continuations() {
    use super::delayed::bind;
    let sleep = "An allied minion falls asleep and is disabled until hurt.";
    let wake =
        format!("{sleep} At the start of your next turn, if it's still asleep, you may wake it up");
    let bare = bind(sleep).unwrap();
    let mut terms = vec![];
    assert_eq!(bare.keys(), &["Cast/0"]);
    assert!(project_sleep(&mut terms, bare, "Cast/0"));
    assert!(!terms.iter().any(|t| t.duration == Lifetime::NextTurn));
    let optional = bind(&format!("{wake}.")).unwrap();
    terms.clear();
    assert!(project_sleep(&mut terms, optional, "StartOfTurn/1"));
    assert!(!terms.iter().any(|t| t.op == Op::Hidden));
    let filtered = bind(&format!(
        "{wake} to search your spellbook for a minion and put it into your hand."
    ))
    .unwrap();
    terms.clear();
    assert!(project_sleep(&mut terms, filtered, "StartOfTurn/1"));
    assert!(terms.iter().any(|t| t.op == Op::Hidden));
    assert!(terms.iter().any(|t| t.op == Op::Read(R::Type, Present)));
    assert!(!project_sleep(&mut terms, filtered, "Cast/2"));
    let full = bind(crate::dsl::DREAM_QUEST_TEXT).unwrap();
    terms.clear();
    assert!(project_sleep(&mut terms, full, "Cast/2"));
    assert!(terms.iter().any(|t| t.op == Op::Rng));
    assert!(
        terms
            .iter()
            .all(|t| t.branch == Branch::Success
                && t.enclosing == [Branch::Delayed, Branch::Optional])
    );
}
