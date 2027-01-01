//! Clause-level authoring. Only the lowering pass knows the prompt/commit boundaries.
#[allow(dead_code)] // also used by synthetic definitions
pub mod ops {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Token {
        Frog,
    }
    include!("sequence_ops.rs");
}
use Action::*;
use ops::{Actor::*, HandFilter::*, *};

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Ally(Actor),
    AllyWithTarget(Relation, Ward),
    Walk(Actors, u8, Strikes),
    MayStepOnce,
    StrikeAtDestination(Audience),
    DestroyCarriedArtifact,
    Strike(StrikeGuard),
    FlyToTarget,
    SwapByStepping,
    FightOnPass,
    StepCloser,
    TargetTappedPair,
    MoveIntoContact,
    PushEach(Audience),
    ChooseAtTarget(Audience),
    StepTogether,
    TeleportAllies([u8; 2]),
    EachBurrowedMayDrag(Ward),
    DealDeadMinions,
    DamageEachSite(Damage, Audience),
    MayChooseHand(HandFilter),
    SummonHere,
    Submerge,
    TradeEqualRarity,
    MayPlayAdjacent([Side; 2]),
    SummonTokens(Token, u8),
    Draw(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Timing {
    Cast,
    Genesis,
}
use Timing::*;

pub struct Definition {
    pub timing: Timing,
    pub text: &'static str,
    pub replay: &'static str,
    pub first: &'static [Action],
    pub then: &'static [Action],
}

pub struct Plan {
    pub ops: Vec<Op>,
    pub draw: u8,
    /// First operation owned by the second printed occurrence, if present.
    then_start: Option<usize>,
}

impl Plan {
    /// A completion draw belongs to the final occurrence. It can own a
    /// printed line even when all the prompt and commit ops are on the first.
    pub(crate) fn part(&self, ordinal: &str) -> Option<(std::ops::Range<usize>, u8)> {
        match (ordinal, self.then_start) {
            ("0", None) => Some((0..self.ops.len(), self.draw)),
            ("0", Some(split)) => Some((0..split, 0)),
            ("1", Some(split)) => Some((split..self.ops.len(), self.draw)),
            _ => None,
        }
    }

    pub(crate) fn operations(&self, ordinal: &str) -> Vec<(usize, String)> {
        let (range, draw) = self.part(ordinal).expect("unbound sequence occurrence");
        let mut ops: Vec<_> = range.map(|i| (i, format!("{:?}", self.ops[i]))).collect();
        if draw > 0 {
            ops.push((self.ops.len(), format!("{:?}", Draw(draw))));
        }
        ops
    }
}

/// Stable replay IDs index the same lowered plans in both emitters.
pub(crate) static PLANS: std::sync::LazyLock<Vec<Plan>> =
    std::sync::LazyLock::new(|| crate::dsl::SEQUENCES.iter().map(Definition::lower).collect());

impl Definition {
    pub fn kind(&self) -> &'static str {
        match self.timing {
            Cast => "Magic",
            Genesis => "Site",
        }
    }

    pub fn keys(&self) -> &'static [&'static str] {
        match (self.timing, self.then.is_empty()) {
            (Cast, true) => &["Cast/0"],
            (Cast, false) => &["Cast/0", "Cast/1"],
            (Genesis, true) => &["Genesis/0"],
            (Genesis, false) => &["Genesis/0", "Genesis/1"],
        }
    }

    pub fn lower(&self) -> Plan {
        assert!(!self.first.is_empty());
        let mut ops = Vec::new();
        let mut draw = 0;
        let mut actor = None;
        let mut relative = false;
        let mut hand = None;
        let mut then_start = None;
        for (index, &action) in self.first.iter().chain(self.then).enumerate() {
            if index == self.first.len() {
                then_start = Some(ops.len());
            }
            assert_eq!(draw, 0, "draw is a completion effect");
            use Op as O;
            // No action may consume an unbound result or silently follow a terminal handoff.
            match ops.last() {
                Some(O::ChooseHand(_)) => {
                    assert!(matches!(action, SummonHere | Submerge | TradeEqualRarity))
                }
                Some(O::CollectMore) => assert!(matches!(action, StepTogether)),
                Some(O::HoldForSite) => assert!(matches!(action, DamageEachSite(..))),
                Some(
                    O::ChooseRelative(..)
                    | O::ChooseAlly(_)
                    | O::CheckCastPair
                    | O::StepActor
                    | O::PushToContact
                    | O::FlyStep
                    | O::BreakEquipment
                    | O::SwapSteps,
                )
                | None => (),
                _ => assert!(
                    matches!(action, Draw(_)),
                    "operation after terminal handoff"
                ),
            }
            match action {
                Ally(a) => {
                    assert!(ops.is_empty());
                    actor = Some(a);
                    ops.push(O::ChooseAlly(a));
                }
                AllyWithTarget(r, w) => {
                    assert!(ops.is_empty());
                    actor = Some(With(r));
                    relative = true;
                    ops.extend([O::ChooseAlly(With(r)), O::ChooseRelative(r, w)]);
                }
                Walk(actors, steps, strikes) => {
                    assert!(steps > 0 && ops.is_empty());
                    ops.extend([
                        O::ChooseWalker(actors),
                        O::StartPath(strikes),
                        O::OfferStep(steps),
                        O::TakeStep,
                        O::RecordArrival(strikes),
                        O::FinishPath(actors, strikes),
                    ]);
                }
                MayStepOnce => {
                    assert!(actor.is_some());
                    ops.extend([O::MayStep, O::StepActor]);
                }
                StrikeAtDestination(a) => {
                    assert!(actor.is_some());
                    ops.extend([O::SelectPortion, O::BindPortion, O::StrikeHere(a)]);
                }
                DestroyCarriedArtifact => {
                    assert!(relative);
                    ops.extend([O::ChooseEquipment, O::BreakEquipment]);
                }
                Strike(g) => {
                    assert!(relative);
                    let striker = if matches!(ops.first(), Some(O::CheckCastPair)) {
                        Striker::DeclaredMover
                    } else {
                        Striker::AllyActor
                    };
                    ops.push(O::Strike(g, striker));
                }
                FlyToTarget => {
                    assert!(relative);
                    ops.extend([O::GrantFlight, O::Approach, O::FlyStep]);
                }
                SwapByStepping => {
                    assert!(relative);
                    ops.push(O::SwapSteps);
                }
                FightOnPass => {
                    assert_eq!(ops.last(), Some(&O::SwapSteps));
                    ops.push(O::FightIfBothArrived);
                }
                StepCloser => {
                    assert!(relative);
                    ops.extend([O::ChooseCloser, O::StepTarget]);
                }
                TargetTappedPair => {
                    assert!(ops.is_empty());
                    relative = true;
                    ops.push(O::CheckCastPair);
                }
                MoveIntoContact => {
                    assert_eq!(ops.last(), Some(&O::CheckCastPair));
                    ops.extend([O::ChooseContact, O::PushToContact]);
                }
                PushEach(a) => ops.extend([O::FreezeObjects(a), O::ChoosePush, O::PushOne]),
                ChooseAtTarget(a) => ops.extend([O::SelectAtTarget(a), O::CollectMore]),
                StepTogether => {
                    assert_eq!(ops.last(), Some(&O::CollectMore));
                    ops.extend([O::CommonStep, O::MoveTogether]);
                }
                TeleportAllies(offset) => ops.extend([
                    O::ChooseOrigin(offset),
                    O::ChooseDestination(offset),
                    O::SelectFits,
                    O::TeleportTogether,
                ]),
                EachBurrowedMayDrag(w) => {
                    ops.extend([O::FreezeBurrowed, O::ChooseAbove, O::Drag(w)])
                }
                DealDeadMinions => ops.extend([
                    O::ChooseArea,
                    O::BindSites,
                    O::ChooseCorpseSite,
                    O::ChooseDeadMinion,
                    O::HoldForSite,
                ]),
                DamageEachSite(d, a) => {
                    assert_eq!(ops.last(), Some(&O::HoldForSite));
                    ops.push(O::DamageSites(d, a));
                }
                MayChooseHand(h) => {
                    hand = Some(h);
                    ops.push(O::ChooseHand(h));
                }
                SummonHere => {
                    assert!(actor.is_some() && hand == Some(KnightSirDame));
                    ops.push(O::SummonAtAlly);
                }
                Submerge => {
                    assert!(matches!(hand, Some(SubmersibleArtifact(_))));
                    ops.push(O::SubmergeHere);
                }
                TradeEqualRarity => {
                    assert_eq!(hand, Some(TradableArtifact));
                    ops.extend([O::EqualRarity, O::Exchange]);
                }
                MayPlayAdjacent(order) => ops.extend([O::OfferAdjacent(order), O::PlayAdjacent]),
                SummonTokens(token, n) => {
                    assert!(n > 0 && ops.is_empty());
                    ops.extend([O::ChooseSummonLocation(token), O::SummonTokens(token, n)]);
                }
                Draw(n) => {
                    assert!(
                        n > 0
                            && self.timing == Cast
                            && !matches!(ops.last(), Some(O::SummonAtAlly)),
                        "completion must return to the spell"
                    );
                    draw = n;
                }
            }
        }
        assert!(!ops.is_empty() && ops.len() < 255);
        assert!(
            !matches!(
                ops.last(),
                Some(
                    Op::ChooseHand(_)
                        | Op::CollectMore
                        | Op::HoldForSite
                        | Op::ChooseRelative(..)
                        | Op::ChooseAlly(_)
                        | Op::CheckCastPair
                )
            ),
            "incomplete selection"
        );
        for (i, op) in ops.iter().enumerate() {
            if matches!(
                op,
                Op::FreezeObjects(_) | Op::SelectAtTarget(_) | Op::CheckCastPair
            ) {
                assert_eq!(self.timing, Cast);
                assert_eq!(i, 0, "cast target must be declared first");
            }
            if matches!(
                op,
                Op::OfferAdjacent(_) | Op::ChooseHand(SubmersibleArtifact(_))
            ) {
                assert_eq!(self.timing, Genesis);
            }
        }
        Plan { ops, draw, then_start }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ops::{
        Actors::*, Audience::*, Damage::*, Relation::*, StrikeGuard::*, Strikes::*, Ward::*,
    };

    fn magic(first: &'static [Action], then: &'static [Action]) -> Definition {
        Definition {
            timing: Cast,
            text: "",
            replay: "Independent",
            first,
            then,
        }
    }

    #[test]
    fn single_step_without_strike() {
        let plan = magic(&[Walk(One, 1, NoStrikes)], &[]).lower();
        assert_eq!(
            plan.ops,
            [
                Op::ChooseWalker(One),
                Op::StartPath(NoStrikes),
                Op::OfferStep(1),
                Op::TakeStep,
                Op::RecordArrival(NoStrikes),
                Op::FinishPath(One, NoStrikes)
            ]
        );
    }

    #[test]
    fn selection_movement_and_completion_vary_separately() {
        let plan = magic(
            &[
                AllyWithTarget(AdjacentEnemy, Untargeted),
                MayStepOnce,
                DestroyCarriedArtifact,
                Strike(Together),
            ],
            &[Draw(2)],
        )
        .lower();
        assert_eq!(
            plan.ops,
            [
                Op::ChooseAlly(With(AdjacentEnemy)),
                Op::ChooseRelative(AdjacentEnemy, Untargeted),
                Op::MayStep,
                Op::StepActor,
                Op::ChooseEquipment,
                Op::BreakEquipment,
                Op::Strike(Together, Striker::AllyActor)
            ]
        );
        assert_eq!(plan.draw, 2);
        assert_eq!(plan.part("0"), Some((0..7, 0)));
        assert_eq!(plan.part("1"), Some((7..7, 2)));
        assert_eq!(plan.operations("1"), [(7, "Draw(2)".into())]);
        let plan = magic(&[DealDeadMinions], &[DamageEachSite(Fixed(3), Allies)]).lower();
        assert_eq!(plan.ops.last(), Some(&Op::DamageSites(Fixed(3), Allies)));
        let split = plan.ops.len() - 1;
        assert_eq!(plan.operations("0").len(), split);
        assert_eq!(plan.operations("1"), [(split, "DamageSites(Fixed(3), Allies)".into())]);
        assert_eq!(plan.part("2"), None);
    }

    #[test]
    fn invalid_dependencies_and_unreachable_actions_fail_during_generation() {
        for rule in [
            magic(&[Strike(Together)], &[]),
            magic(
                &[
                    Ally(With(WeakerMinion)),
                    AllyWithTarget(AdjacentEnemy, CheckWard),
                    Strike(Always),
                ],
                &[],
            ),
            magic(&[ChooseAtTarget(Allies)], &[]),
            magic(&[Ally(AnyAlly), MayStepOnce], &[PushEach(Enemies)]),
            magic(&[MayChooseHand(TradableArtifact), Submerge], &[]),
            magic(&[DealDeadMinions], &[Draw(1)]),
            magic(&[Walk(Each, 0, NoStrikes)], &[]),
            magic(
                &[
                    Ally(OrdinaryMortal),
                    MayChooseHand(KnightSirDame),
                    SummonHere,
                ],
                &[Draw(1)],
            ),
            Definition {
                timing: Genesis,
                ..magic(&[PushEach(Everyone)], &[])
            },
            magic(&[PushEach(Everyone)], &[MayStepOnce]),
        ] {
            assert!(
                std::panic::catch_unwind(|| rule.lower()).is_err(),
                "{:?}",
                rule.first
            );
        }
    }
}
