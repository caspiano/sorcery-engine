//! Compile-time vocabulary for reviewed abilities. Builders are consumed by
//! value so an unfinished selection cannot be installed as a declaration.
pub(crate) struct Spell;
pub(crate) const fn spell() -> Spell {
    Spell
}

impl Spell {
    pub(crate) const fn choose(self, target: Allied) -> Choice {
        Choice(target)
    }
    pub(crate) const fn look(self, _: YourSpellbook, count: u8) -> Look {
        Look(count)
    }
}
#[derive(Clone, Copy)]
pub(crate) enum UnitKind {
    Spellcaster,
    Minion,
}
pub(crate) use UnitKind::*;
#[derive(Clone, Copy)]
pub(crate) struct Allied(pub UnitKind);
#[derive(Clone, Copy)]
pub(crate) struct Choice(Allied);
impl Choice {
    pub(crate) const fn asleep(self) -> Is<Selected, Asleep> {
        Selected.is(Asleep)
    }
    pub(crate) const fn wake(self) -> Wake {
        wake(Selected)
    }
}
pub(crate) struct Sleep;
pub(crate) struct Hurt;
pub(crate) struct SleepEffect {
    pub until: Hurt,
    pub on_applied: Option<NextStart>,
}
impl Sleep {
    pub(crate) const fn until(self, until: Hurt) -> SleepEffect {
        SleepEffect {
            until,
            on_applied: None,
        }
    }
}
impl SleepEffect {
    pub(crate) const fn on_applied(self, trigger: NextStart) -> Self {
        assert!(self.on_applied.is_none(), "duplicate sleep trigger");
        Self {
            on_applied: Some(trigger),
            ..self
        }
    }
}

pub(crate) struct SleepRule {
    pub target: Allied,
    pub effect: SleepEffect,
}
impl Choice {
    pub(crate) const fn apply(self, effect: SleepEffect) -> SleepRule {
        SleepRule {
            target: self.0,
            effect,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct StartOfYourNextTurn;
#[derive(Clone, Copy)]
pub(crate) struct Selected;
#[derive(Clone, Copy)]
pub(crate) struct Asleep;
#[derive(Clone, Copy)]
pub(crate) struct Is<Subject, State>(pub Subject, pub State);
pub(crate) struct At<Event>(Event);
pub(crate) struct When<Event, Condition>(Event, Condition);
pub(crate) struct May<Event, Condition, Effect>(pub Event, pub Condition, pub Effect);

pub(crate) type NextStart = May<StartOfYourNextTurn, Is<Selected, Asleep>, Wake>;

pub(crate) const fn at<E>(event: E) -> At<E> {
    At(event)
}
impl Selected {
    pub(crate) const fn is<S>(self, state: S) -> Is<Self, S> {
        Is(self, state)
    }
}
impl<E: Copy> At<E> {
    pub(crate) const fn when<C>(self, condition: C) -> When<E, C> {
        When(self.0, condition)
    }
}
impl<E: Copy, C: Copy> When<E, C> {
    pub(crate) const fn may<A>(self, action: A) -> May<E, C, A> {
        May(self.0, self.1, action)
    }
}
pub(crate) struct Wake(pub Selected, pub Option<ToHand<Search>>);
pub(crate) const fn wake(target: Selected) -> Wake {
    Wake(target, None)
}
impl Wake {
    pub(crate) const fn then(self, next: ToHand<Search>) -> Self {
        assert!(self.1.is_none(), "duplicate wake effect");
        Wake(self.0, Some(next))
    }
}

pub(crate) struct YourSpellbook;
pub(crate) struct YourHand;
#[derive(Clone, Copy)]
pub(crate) struct Look(pub u8);
#[derive(Clone, Copy)]
pub(crate) struct Search {
    pub minions_only: bool,
    pub shuffle: bool,
}
pub(crate) const fn search(_: YourSpellbook) -> Search {
    Search {
        minions_only: false,
        shuffle: false,
    }
}
impl Search {
    pub(crate) const fn minions(self) -> Self {
        Self {
            minions_only: true,
            ..self
        }
    }
    pub(crate) const fn take_one_into(self, _: YourHand) -> ToHand<Search> {
        ToHand(self)
    }
}
impl Look {
    pub(crate) const fn take_one_into(self, _: YourHand) -> ToHand<Look> {
        ToHand(self)
    }
}
pub(crate) struct ToHand<S>(pub S);
impl ToHand<Search> {
    pub(crate) const fn shuffle_after_pick(self) -> Self {
        Self(Search {
            shuffle: true,
            ..self.0
        })
    }
}
pub(crate) struct BottomRest(pub ToHand<Look>);
impl ToHand<Look> {
    pub(crate) const fn bottom_rest_in_any_order(self) -> BottomRest {
        BottomRest(self)
    }
}
