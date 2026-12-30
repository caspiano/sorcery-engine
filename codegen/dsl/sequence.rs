//! The lowering pass has one actor slot and one relative slot. Bind both
//! together so a later action cannot accidentally introduce another subject.
use crate::declarations::sequences::{
    Action::{self, *},
    ops::{
        Actor, Actors, Audience, Damage, HandFilter, Relation, Side, StrikeGuard, Strikes, Token, Ward,
    },
};
pub(crate) use crate::declarations::sequences::{
    Definition,
    ops::{
        Actor::{AnyAlly, OrdinaryMortal},
        Audience::*,
        Damage::*,
        HandFilter::*,
        Relation::*,
        Side::*,
        Token::Frog,
    },
};

#[derive(Clone, Copy)]
pub(crate) struct Unit(());
#[derive(Clone, Copy)]
pub(crate) struct Other(());
#[derive(Clone, Copy)]
pub(crate) struct Group(());
#[derive(Clone, Copy)]
pub(crate) struct CardInHand(());
#[derive(Clone, Copy)]
pub(crate) struct Corpses(());
pub(crate) struct Selection<T>(pub Action, pub T);

pub(crate) const fn choose(actor: Actor) -> Selection<Unit> {
    Selection(Ally(actor), Unit(()))
}
pub(crate) const fn target_pair(relation: Relation) -> Selection<(Unit, Other)> {
    Selection(AllyWithTarget(relation, Ward::CheckWard), (Unit(()), Other(())))
}
pub(crate) const fn choose_pair(relation: Relation) -> Selection<(Unit, Other)> {
    Selection(AllyWithTarget(relation, Ward::Untargeted), (Unit(()), Other(())))
}
pub(crate) const fn target_minion_and_tapped_minion() -> Selection<(Unit, Other)> {
    Selection(TargetTappedPair, (Unit(()), Other(())))
}
impl Unit {
    pub(crate) const fn may_step(self) -> Action {
        MayStepOnce
    }
    pub(crate) const fn strike_each_here(self, who: Audience) -> Action {
        StrikeAtDestination(who)
    }
    pub(crate) const fn approach(self, _: Other) -> Action {
        MoveIntoContact
    }
    pub(crate) const fn fly_to(self, _: Other) -> Action {
        FlyToTarget
    }
    pub(crate) const fn strike_if_together(self, _: Other) -> Action {
        Strike(StrikeGuard::Together)
    }
    pub(crate) const fn strike(self, _: Other) -> Action {
        Strike(StrikeGuard::Always)
    }
    pub(crate) const fn swap_steps(self, _: Other) -> Action {
        SwapByStepping
    }
    pub(crate) const fn fight_if_passed(self, _: Other) -> Action {
        FightOnPass
    }
    pub(crate) const fn summon_here(self) -> Action {
        SummonHere
    }
}
impl Other {
    pub(crate) const fn step_toward(self, _: Unit) -> Action {
        StepCloser
    }
    pub(crate) const fn destroy_carried_artifact(self) -> Action {
        DestroyCarriedArtifact
    }
}
pub(crate) const fn choose_any_at_target(who: Audience) -> Selection<Group> {
    Selection(ChooseAtTarget(who), Group(()))
}
impl Group {
    pub(crate) const fn step_together(self) -> Action {
        StepTogether
    }
}
pub(crate) const fn deal_dead_minions() -> Selection<Corpses> {
    Selection(DealDeadMinions, Corpses(()))
}
impl Corpses {
    pub(crate) const fn damage_each_site(self, amount: Damage, who: Audience) -> Action {
        DamageEachSite(amount, who)
    }
}
pub(crate) const fn may_choose_from_hand(filter: HandFilter) -> Selection<CardInHand> {
    Selection(MayChooseHand(filter), CardInHand(()))
}
impl CardInHand {
    pub(crate) const fn submerge_here(self) -> Action {
        Submerge
    }
    pub(crate) const fn trade_for_equal_rarity(self) -> Action {
        TradeEqualRarity
    }
}
pub(crate) const fn may_summon_from_hand(filter: HandFilter) -> Action {
    MayChooseHand(filter)
}
pub(crate) const fn teleport_allies(offset: [u8; 2]) -> Action {
    TeleportAllies(offset)
}
pub(crate) const fn summon_tokens(token: Token, count: u8) -> Action {
    SummonTokens(token, count)
}
pub(crate) const fn draw(count: u8) -> Action {
    Draw(count)
}
pub(crate) const fn each_burrowed_ally_may_drag_target_above() -> Action {
    EachBurrowedMayDrag(Ward::CheckWard)
}
pub(crate) const fn may_play_adjacent(order: [Side; 2]) -> Action {
    MayPlayAdjacent(order)
}
pub(crate) const fn push_each_at_target(who: Audience) -> Action {
    PushEach(who)
}
pub(crate) const fn each_ally_may_walk(steps: u8) -> Action {
    Walk(Actors::Each, steps, Strikes::NoStrikes)
}
pub(crate) const fn ally_may_walk_then_strike_along_path(steps: u8, who: Audience) -> Action {
    Walk(Actors::One, steps, Strikes::AlongPath(who))
}

// Schema 1 replay labels predate the catalogue symbols.
macro_rules! replay_label {
    (CorpseExplosion) => {
        "Corpse"
    };
    (DozmaryPool) => {
        "Dozmary"
    };
    (FlankingManeuver) => {
        "Flanking"
    };
    (GraspingGround) => {
        "Grasping"
    };
    (HarpyonUrge) => {
        "Harpyon"
    };
    (ImperialRoad) => {
        "Imperial"
    };
    (TacticalMove) => {
        "Tactical"
    };
    (TradeEncampment) => {
        "Trade"
    };
    (WhirlingBlades) => {
        "Whirling"
    };
    ($name:ident) => {
        stringify!($name)
    };
}
macro_rules! steps {
    ({ let $binding:pat = $selection:expr; $($step:expr;)* } $(then { $($next:expr;)+ })?) => {{
        const FIRST: &[$crate::declarations::sequences::Action] = &{
            let selection = $selection;
            #[allow(unused_variables)] let $binding = selection.1;
            [selection.0, $($step),*]
        };
        const THEN: &[$crate::declarations::sequences::Action] = &{
            #[allow(unused_variables)] let $binding = ($selection).1;
            [$($($next),+)?]
        };
        (FIRST, THEN)
    }};
    ({ $($step:expr;)+ } $(then { $($next:expr;)+ })?) => {{
        const FIRST: &[$crate::declarations::sequences::Action] = &[$($step),+];
        const THEN: &[$crate::declarations::sequences::Action] = &[$($($next),+)?];
        (FIRST, THEN)
    }};
}

macro_rules! sequence {
    (Magic $name:ident $steps:expr) => { sequence!(@make Cast $name $steps) };
    (Site $name:ident $steps:expr) => { sequence!(@make Genesis $name $steps) };
    (@make $phase:ident $name:ident $steps:expr) => {{
        let (first, then) = $steps;
        $crate::declarations::sequences::Definition {
            timing: $crate::declarations::sequences::Timing::$phase,
            text: $crate::dsl::book::$name::TEXT,
            replay: replay_label!($name),
            first, then,
        }
    }};
}
pub(crate) use {replay_label, sequence, steps};
