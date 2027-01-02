//! What an ability does, as a player would say it.
//!
//! [`Ability::terms`] holds every step the rules take, including checks, payments and
//! upkeep. [`Ability::does`] keeps one act for each effect, so a tool can ask which
//! abilities banish a card without knowing which steps amount to banishing.
use super::{Ability, Bounds, Branch, Change, Event, Lifetime, Need, Op, Resource, Role, Term};
use serde::{Deserialize, Serialize};
use {Change as C, Event as E, Resource as R};

domain!(Verb {
    Damage,
    Heal,
    Kill,
    Destroy,
    Sacrifice,
    Banish,
    // To a hand or a deck.
    Return,
    Draw,
    Discard,
    Search,
    // A private look. Showing a card to the other player is Reveal.
    Look,
    Reveal,
    Summon,
    Conjure,
    Play,
    Cast,
    Strike,
    Attack,
    Move,
    Tap,
    Untap,
    Disable,
    Silence,
    Control,
    Transform,
    Flood,
    // Go into another card's hands. A card that picks something up is Give Equipment.
    Attach,
    // Use an ability of a card that is already in the realm.
    Trigger,
    // Make a copy of a spell.
    Copy,
    // Record the realm, to bring it back later.
    Archive,
    // The rest act on `Act::resource`, as in Give Ward, Stop Damage or Raise Power.
    Give,
    Take,
    Stop,
    Raise,
    Lower,
    Change
});

/// One effect of an ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    pub verb: Verb,
    /// What the verb changes, or the pile the card comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<Resource>,
    pub role: Role,
    /// The card says "target" here, so anything that stops targeting stops this.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub targeted: bool,
    /// Never negative: losing 2 power is `Lower Power` with a quantity of 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<Bounds>,
    /// Index in [`Ability::terms`], for the scope, duration, branch and conditions.
    pub step: usize,
}

impl Ability {
    /// The effects in the order of their steps. Checks, triggers, upkeep and what follows
    /// from another effect are left out. So are the mana and tapping paid to use the ability.
    /// Other costs stay, such as a sacrifice, because other cards react to them.
    pub fn does(&self) -> Vec<Act> {
        let steps = Steps { terms: &self.terms, key: &self.key };
        let mut acts = Vec::<Act>::new();
        for (step, term) in self.terms.iter().enumerate() {
            for act in steps.acts(step, term) {
                let same = |a: &Act| Act { step: act.step, ..*a } == act && alike(&self.terms[a.step], &self.terms[act.step]);
                if !acts.iter().any(same) {
                    acts.push(act);
                }
            }
        }
        // Cargo and occupants travel with whatever was moved.
        let moved: Vec<_> = acts.iter()
            .filter(|a| matches!(a.role, Role::Selected | Role::Source | Role::Location))
            .map(|a| (a.verb, a.resource))
            .collect();
        acts.retain(|a| {
            !matches!((a.verb, a.resource), (Verb::Move, _) | (Verb::Change, Some(R::Region)))
                || !matches!(a.role, Role::Each | Role::Bearer)
                || !moved.contains(&(a.verb, a.resource))
        });
        acts
    }
}

/// Both steps say the same about where, when and to what an effect applies.
fn alike(a: &Term, b: &Term) -> bool {
    (a.scope, a.duration, a.branch, &a.conditions) == (b.scope, b.duration, b.branch, &b.conditions)
}

struct Steps<'a> {
    terms: &'a [Term],
    key: &'a str,
}

impl Steps<'_> {
    fn has(&self, op: Op) -> bool {
        self.terms.iter().any(|t| t.op == op)
    }

    fn on(&self, role: Role, op: Op) -> bool {
        self.terms.iter().any(|t| t.role == role && t.op == op)
    }

    fn emits(&self, event: Event) -> bool {
        self.has(Op::Emit(event))
    }

    fn suffers(&self, role: Role, event: Event) -> bool {
        self.on(role, Op::Emit(event))
    }

    fn removes(&self, role: Role) -> bool {
        self.on(role, Op::Write(R::Existence, C::Remove))
    }

    /// The steps that bring a card into the realm from a pile, as (step, pile).
    fn arrivals(&self) -> impl Iterator<Item = (usize, Resource)> {
        self.terms.iter().enumerate().filter_map(|(i, t)| match t.op {
            Op::Transfer(from, R::Realm) => Some((i, from)),
            _ => None,
        })
    }

    fn enters(&self) -> bool {
        self.emits(E::Summoned) || self.arrivals().next().is_some()
    }

    /// A card goes to a pile other than the cemetery.
    fn leaves(&self) -> bool {
        self.terms.iter().any(|t| match t.op {
            Op::Transfer(R::Realm, to) => to != R::Cemetery,
            Op::Write(R::Banished, C::Add | C::Create) => true,
            _ => false,
        })
    }

    fn targeted(&self, role: Role) -> bool {
        self.on(role, Op::Read(R::Targetable, Need::Present))
    }

    /// Tapping is the price of an activated ability when it checks for an untapped unit.
    fn pays_by_tapping(&self, role: Role) -> bool {
        (self.has(Op::Listen(E::Activated)) || self.has(Op::Write(R::Abilities, C::Grant)))
            && self.on(role, Op::Read(R::Tapped, Need::Absent))
    }

    /// Something else happens to this card, so losing Ward or Stealth only follows from it.
    fn affected(&self, role: Role) -> bool {
        self.targeted(role) || self.terms.iter().any(|t| t.role == role && match t.op {
            Op::Read(r, need) => (r, need) == (R::Ward, Need::Observe),
            Op::Write(r, _) => !matches!(r, R::Ward | R::Stealth),
            Op::Emit(_) | Op::Transfer(..) => true,
            _ => false,
        })
    }

    /// The card leaves its place, so it is dropped on the way. An artifact that leaves takes
    /// its bearer's hold along.
    fn departs(&self, role: Role) -> bool {
        let who = if role == Role::Bearer { Role::Source } else { role };
        self.terms.iter().any(|t| t.role == who && matches!(t.op,
            Op::Write(R::Existence, C::Remove)
                | Op::Write(R::Location | R::Region | R::Form, C::Set | C::Replace)
                | Op::Transfer(R::Realm, _)))
    }

    /// Casting or playing a card puts it somewhere, which is not a move.
    fn settles(&self, role: Role) -> bool {
        role == Role::Source && !self.has(Op::Listen(E::Activated))
            && ["Cast/", "Static/", "Ability/"].iter().any(|hook| self.key.starts_with(hook))
    }

    fn arrives(&self, role: Role) -> bool {
        self.suffers(role, E::Summoned) || self.on(role, Op::Write(R::Existence, C::Create))
    }

    /// Whether the card died by being removed, rather than from damage.
    fn killed(&self, step: usize, role: Role) -> bool {
        self.terms[..step].iter().rev().filter(|t| t.role == role).find_map(|t| match t.op {
            Op::Write(R::Existence, C::Remove) => Some(true),
            Op::Emit(E::Damage) => Some(false),
            _ => None,
        }) == Some(true)
    }

    /// A player sees cards that the other player doesn't, without searching for one.
    fn looks(&self) -> bool {
        (self.has(Op::Hidden) || self.has(Op::Reveal)) && !self.emits(E::Reveal)
            && !self.has(Op::Read(R::Search, Need::Observe))
    }

    fn plays_site(&self) -> bool {
        self.emits(E::SitePlay) || self.arrivals().any(|(_, from)| from == R::Atlas)
    }

    fn acts(&self, step: usize, t: &Term) -> Vec<Act> {
        let act = |verb, resource| self.act(step, t, verb, resource);
        match t.op {
            Op::Emit(E::Summoned) => self.summons(step, t),
            Op::Write(what, C::Add) if !matches!(what, R::Health | R::Banished | R::Location) => self.amount(step, t, what),
            Op::Emit(event) => self.event(step, t.role, event).map(|(v, r)| act(v, r)).into_iter().collect(),
            Op::Transfer(from, to) => self.transfer(t, from, to).map(|(v, r)| act(v, r)).into_iter().collect(),
            Op::Write(what, change) => self.write(t, what, change).map(|(v, r)| act(v, r)).into_iter().collect(),
            Op::Read(R::Search, Need::Observe) => vec![act(Verb::Search, None)],
            Op::Read(pile @ (R::Spellbook | R::Atlas | R::Collection), Need::Observe) if self.looks() => {
                let seen = self.terms.iter().find(|t| t.op == Op::Hidden).and_then(|t| t.quantity);
                vec![Act { quantity: t.quantity.or(seen), ..act(Verb::Look, Some(pile)) }]
            }
            Op::Read(R::Realm, Need::Observe) if self.has(Op::Write(R::Realm, C::Grant)) => vec![act(Verb::Archive, None)],
            Op::ResolveCopiedMagic => vec![act(Verb::Copy, None)],
            Op::Read(R::Form, Need::Observe) if self.emits(E::Cast) => vec![act(Verb::Copy, None)],
            Op::ForceStep if !self.suffers(t.role, E::Move) => vec![act(Verb::Move, None)],
            _ => vec![],
        }
    }

    fn act(&self, step: usize, t: &Term, verb: Verb, resource: Option<Resource>) -> Act {
        // A card that leaves goes to its owner's pile. The act is about the card.
        let role = match t.op {
            Op::Transfer(R::Realm, _) if t.role == Role::Owner => {
                self.cause(step, |x| x.op == Op::Write(R::Existence, C::Remove)).map_or(t.role, |at| self.terms[at].role)
            }
            _ => t.role,
        };
        // The removal says which minion dies. Its death says only that one did.
        let step = match verb {
            Verb::Kill => self.cause(step, |x| x.role == role && x.op == Op::Write(R::Existence, C::Remove)),
            _ => None,
        }.unwrap_or(step);
        // An artifact that attaches itself targets the card that will carry it.
        let targeted = self.targeted(role)
            || verb == Verb::Attach && [Role::Selected, Role::Enemy, Role::Ally].into_iter().any(|r| self.targeted(r));
        Act { verb, resource, role, targeted, quantity: t.quantity, step }
    }

    /// The step that caused this one: the closest match before it, or else the first match after it.
    fn cause(&self, step: usize, is: impl Fn(&Term) -> bool) -> Option<usize> {
        self.terms[..step].iter().rposition(&is).or_else(|| self.terms.iter().position(&is))
    }

    /// One act for each pile the minions come from, at the step that says which and how many.
    fn summons(&self, step: usize, t: &Term) -> Vec<Act> {
        let from = |(at, pile): (usize, Resource)| Act {
            quantity: t.quantity.or(self.terms[at].quantity),
            step: at,
            ..self.act(step, t, Verb::Summon, Some(pile))
        };
        let summoned: Vec<_> = self.arrivals().map(from).collect();
        if !summoned.is_empty() {
            return summoned;
        }
        let created = self.cause(step, |x| x.role == t.role && x.op == Op::Write(R::Existence, C::Create));
        vec![Act { step: created.unwrap_or(step), ..self.act(step, t, Verb::Summon, None) }]
    }

    /// A range that crosses zero can go either way, so it gives two acts.
    fn amount(&self, step: usize, t: &Term, what: Resource) -> Vec<Act> {
        let damages = [E::Damage, E::Strike, E::Attack].map(|e| self.emits(e)).contains(&true);
        if upkeep(what) || what == R::Damage && (damages || self.has(Op::Write(R::Damage, C::Replace))) {
            return vec![];
        }
        let up = if what == R::Life { (Verb::Heal, None) } else { (Verb::Raise, Some(what)) };
        let act = |(verb, resource), quantity| Act { quantity, ..self.act(step, t, verb, resource) };
        let Some(Bounds { min, max }) = t.quantity.filter(|q| (q.min, q.max) != (0, Some(0))) else {
            return vec![act(up, None)];
        };
        let mut acts = vec![];
        if max.is_none_or(|max| max > 0) {
            acts.push(act(up, Some(Bounds { min: min.max(0), max })));
        }
        if min < 0 {
            let least = max.map_or(0, |max| (-max).max(0));
            // The lowest number stands for no limit.
            acts.push(act((Verb::Lower, Some(what)), Some(Bounds { min: least, max: min.checked_neg() })));
        }
        acts
    }

    fn event(&self, step: usize, role: Role, event: Event) -> Option<(Verb, Option<Resource>)> {
        let resized = |r, changes: [Change; 2]| changes.into_iter().any(|c| self.on(role, Op::Write(r, c)));
        let verb = match event {
            E::Damage => Verb::Damage,
            E::Strike => Verb::Strike,
            E::Attack => Verb::Attack,
            E::Sacrifice => Verb::Sacrifice,
            E::Cast => Verb::Cast,
            E::Transform => Verb::Transform,
            E::Destroy if role == Role::Location => return Some((Verb::Destroy, Some(R::Site))),
            E::Destroy => Verb::Destroy,
            // Showing the card itself is how some abilities are paid for.
            E::Reveal if role != Role::Source => Verb::Reveal,
            E::Death if self.killed(step, role) && !self.suffers(role, E::Sacrifice) => Verb::Kill,
            E::Draw if !self.terms.iter().any(|t| matches!(t.op, Op::Transfer(R::Spellbook | R::Atlas | R::Collection, R::Hand))) => Verb::Draw,
            E::Discard => {
                let from = self.terms.iter().find_map(|t| match t.op {
                    Op::Transfer(from, R::Cemetery) if from != R::Realm => Some(from),
                    _ => None,
                });
                return Some((Verb::Discard, from.or(Some(R::Hand))));
            }
            E::SitePlay => return Some((Verb::Play, Some(R::Site))),
            // A card that arrives triggers its own Genesis.
            E::Genesis | E::Activated if !self.enters() && !self.plays_site() && !self.arrives(role) => Verb::Trigger,
            // Submerging and burrowing are changes of region, and arriving is not a move.
            E::Move if !self.emits(E::Transform) && !self.suffers(role, E::Summoned)
                && (resized(R::Location, [C::Set, C::Replace]) || !resized(R::Region, [C::Set, C::Replace])) => Verb::Move,
            E::Tap if !self.on(role, Op::Write(R::Tapped, C::Set)) && !self.pays_by_tapping(role) => Verb::Tap,
            E::Untap if !self.on(role, Op::Write(R::Tapped, C::Clear)) => Verb::Untap,
            _ => return None,
        };
        Some((verb, None))
    }

    fn transfer(&self, t: &Term, from: Resource, to: Resource) -> Option<(Verb, Option<Resource>)> {
        match (from, to) {
            // Escrow only holds dead minions. The alternative branch cleans up after a cancelled spell.
            (R::Escrow, R::Banished) if t.branch != Branch::Alternative => return Some((Verb::Banish, Some(R::Cemetery))),
            // Other cards that were set aside go back where the ability found them.
            (R::PrivateSpell | R::Escrow, _) => return None,
            _ => {}
        }
        let verb = match to {
            // A card that took another form is not banished as such, nor is a spell cast from a cemetery.
            R::Banished if from == R::Realm && self.emits(E::Transform) => return None,
            R::Banished if from != R::Realm && t.branch == Branch::Alternative && self.enters() => return None,
            R::Banished => Verb::Banish,
            R::Hand if matches!(from, R::Spellbook | R::Atlas | R::Collection) && self.emits(E::Draw) => Verb::Draw,
            R::Hand | R::Spellbook | R::Atlas | R::Collection => Verb::Return,
            R::Cemetery if matches!(from, R::Spellbook | R::Hand) && !self.emits(E::Discard) => Verb::Discard,
            R::Realm if self.emits(E::Summoned) || self.emits(E::SitePlay) || self.emits(E::Transform) => return None,
            R::Realm if from == R::Atlas => return Some((Verb::Play, Some(R::Site))),
            R::Realm => Verb::Conjure,
            _ => return None,
        };
        Some((verb, Some(from)))
    }

    fn write(&self, t: &Term, what: Resource, change: Change) -> Option<(Verb, Option<Resource>)> {
        let role = t.role;
        let transforms = self.emits(E::Transform);
        // A card that arrives or changes form is placed by that, so its new place is not a move.
        let placed = transforms || self.arrives(role);
        let verb = match (what, change) {
            (R::Banished, C::Add | C::Create) => Verb::Banish,
            (R::Health, C::Add) | (R::Damage, C::Clear | C::Remove) => Verb::Heal,
            (R::Life, C::Remove | C::Spend) => {
                // Damage to a site costs its controller life.
                if role == Role::Any && self.suffers(Role::Location, E::Damage) { return None }
                return Some((Verb::Lower, Some(what)));
            }
            (R::Mana, C::Spend) => {
                // Your own mana pays for the ability. Anybody else's is an effect.
                let taxed = matches!(role, Role::Each | Role::Any | Role::Enemy | Role::Opponent)
                    && !self.on(role, Op::Write(R::CastCost, C::Add));
                return taxed.then_some((Verb::Lower, Some(what)));
            }
            (R::CastCost, C::Remove) => return Some((Verb::Lower, Some(what))),
            (R::Damage, C::Set) => return None,
            (R::Existence | R::Realm, C::Create) if transforms || self.enters() || self.removes(role) => return None,
            (R::Existence | R::Realm, C::Create) => Verb::Conjure,
            (R::Existence, C::Remove) => {
                let told = [E::Death, E::Destroy, E::Sacrifice].into_iter().any(|e| self.suffers(role, e));
                let swapped = self.on(role, Op::Write(R::Existence, C::Create));
                if told || swapped || self.leaves() { return None }
                Verb::Destroy
            }
            (R::Site, C::Remove | C::Replace) if self.razes(change) => {
                if self.suffers(role, E::Destroy) || self.suffers(role, E::Sacrifice) { return None }
                return Some((Verb::Destroy, Some(what)));
            }
            (R::Site, C::Create | C::Set) if self.plays_site() => return None,
            (R::Site, C::Create) => return Some((Verb::Change, Some(what))),
            (R::Tapped, C::Set) if self.pays_by_tapping(role) || self.on(role, Op::Write(R::Existence, C::Create)) => return None,
            (R::Tapped, C::Set) => Verb::Tap,
            (R::Tapped, C::Clear) if transforms || self.on(role, Op::Write(R::Existence, C::Create)) => return None,
            (R::Tapped, C::Clear) => Verb::Untap,
            (R::Disabled, C::Set) => Verb::Disable,
            // A granted ability is taken back when its time is up.
            (R::Abilities, C::Clear | C::Remove) if self.on(role, Op::Write(what, C::Grant)) => return None,
            (R::Abilities, C::Clear | C::Remove) => Verb::Silence,
            (R::Control, C::Set | C::Replace) if transforms || self.enters() => return None,
            (R::Control, C::Set | C::Replace) => Verb::Control,
            (R::Form, _) if transforms => return None,
            (R::Location, C::Set) if t.duration != Lifetime::Instant || self.settles(role) => return None,
            (R::Location, C::Set | C::Replace) if placed || self.suffers(role, E::Move) => return None,
            // A carried unit goes along with its carrier, which is part of being carried.
            (R::Location, C::Replace) if role != Role::Source
                && self.on(Role::Source, Op::Write(R::Cargo, C::Grant))
                && self.on(Role::Source, Op::Listen(E::Move)) => return None,
            (R::Location, C::Set | C::Replace) => Verb::Move,
            (R::Region, C::Set | C::Replace) => {
                // A card that moves ends up in the region of its destination.
                let moved = self.terms.iter().any(|x| (x.role, x.branch) == (role, t.branch)
                    && matches!(x.op, Op::Write(R::Location, C::Set | C::Replace)));
                if placed || moved { return None }
                return Some((Verb::Change, Some(what)));
            }
            (R::Ward | R::Stealth, C::Clear | C::Remove) if self.affected(role) => return None,
            // Using an ability costs a unit its own Stealth.
            (R::Stealth, C::Clear | C::Remove) if self.has(Op::Listen(E::Activated))
                && matches!(role, Role::Source | Role::Bearer | Role::Ally) => return None,
            (_, C::Attach) => Verb::Attach,
            (R::Equipment | R::Cargo, C::Clear | C::Remove) if self.departs(role) => return None,
            // Using an ability costs an Avatar its Drop this turn.
            (R::Cargo, C::Prevent) if t.duration == Lifetime::Turn => return None,
            // The shuffle that ends a search.
            (R::DeckOrder, _) if self.has(Op::Read(R::Search, Need::Observe)) && self.has(Op::Rng) => return None,
            (R::Water, C::Set | C::Grant) => Verb::Flood,
            // A flood that moves dries the site it leaves.
            (R::Water, C::Clear | C::Remove) if self.has(Op::Write(what, C::Grant)) || self.has(Op::Write(what, C::Set)) => return None,
            (_, C::Prevent) => return Some((Verb::Stop, Some(what))),
            (what, _) if upkeep(what) => return None,
            (_, C::Grant | C::Create) => return Some((Verb::Give, Some(what))),
            (_, C::Set) => return Some((if measured(what) { Verb::Change } else { Verb::Give }, Some(what))),
            (_, C::Clear | C::Remove) => return Some((Verb::Take, Some(what))),
            (_, C::Spend) => return Some((Verb::Lower, Some(what))),
            (_, C::Add | C::Multiply | C::Replace | C::Reorder) => return Some((Verb::Change, Some(what))),
        };
        Some((verb, None))
    }

    /// Whether replacing a site destroys the old one, rather than moving or covering it.
    fn razes(&self, change: Change) -> bool {
        change == C::Remove
            || !self.leaves() && (self.emits(E::Destroy)
                || self.terms.iter().any(|t| matches!(t.op, Op::Write(R::Existence | R::Site, C::Remove))))
    }
}

/// Values that only keep track of something the rules need.
fn upkeep(what: Resource) -> bool {
    matches!(what, R::Activation | R::Banished | R::Escrow | R::Expiry | R::Hand | R::KillCredit
        | R::Owner | R::PrivateSpell | R::Realm | R::ReferenceCard | R::SettledDamage)
}

/// Values that are a number or a name. Setting one changes it. Setting any other turns it on.
fn measured(what: Resource) -> bool {
    matches!(what, R::CastCost | R::Counter | R::Damage | R::Elements | R::Form | R::Health | R::Life
        | R::MaxLife | R::Power | R::Site | R::Threshold | R::Type)
}
