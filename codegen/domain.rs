//! Shared wire vocabulary. Nothing in this file is part of simulation state.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
macro_rules! domain {($name:ident {$($v:ident),* $(,)?})=>{
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord,Hash,Serialize,Deserialize)]
pub enum $name {$($v),*}
}}
domain!(Role {
    Source,
    Selected,
    Secondary,
    Controller,
    Owner,
    Opponent,
    Bearer,
    Ally,
    Enemy,
    Location,
    Any,
    Each,
    Host
});
domain!(Resource {
    Power,
    Health,
    Damage,
    Tapped,
    Disabled,
    Control,
    Owner,
    Location,
    Region,
    Existence,
    Keyword,
    Ward,
    Stealth,
    Targetable,
    Abilities,
    Hand,
    Atlas,
    Spellbook,
    Cemetery,
    Collection,
    Banished,
    Realm,
    Mana,
    Life,
    Random,
    Activation,
    Equipment,
    Type,
    Threshold,
    PrintedThreshold,
    CastThreshold,
    Initiative,
    Site,
    Attack,
    Movement,
    SelfMovement,
    Water,
    SkipUntap,
    DeckOrder,
    Form,
    Expiry,
    CastCost,
    Search,
    Victory,
    Facing,
    Range,
    Intercept,
    Spellcasting,
    KillCredit,
    Projectile,
    Elements,
    BearerPrevention,
    PrintedPrevention,
    SettledDamage,
    DeathsDoor,
    MaxLife,
    Defence,
    Cargo,
    Escrow,
    PrivateSpell,
    ReferenceCard,
    Counter,
    TurnEnd
});
domain!(Event {
    Cast,
    Activated,
    Summoned,
    Genesis,
    Death,
    Start,
    End,
    Strike,
    Attack,
    Damage,
    Draw,
    Random,
    Entry,
    Move,
    Discard,
    Destroy,
    Reveal,
    Tap,
    Untap,
    SitePlay,
    Sacrifice,
    Replacement,
    Transform,
    Deathrite
});
domain!(Change {
    Set,
    Clear,
    Add,
    Multiply,
    Replace,
    Remove,
    Prevent,
    Grant,
    Reorder,
    Spend,
    Create,
    // Put into another card's hands. Every other change to Equipment is about what a card carries.
    Attach
});
domain!(Need {
    Present,
    Absent,
    AtMost,
    AtLeast,
    Observe
});
domain!(Scope {
    Here,
    Nearby,
    Adjacent,
    Realm,
    OuterRows,
    AtDestination,
    AlongPath,
    ConnectedRivers,
    Horizontal,
    Forward,
    Region,
    Top,
    Unspecified
});
domain!(Lifetime {
    Instant,
    Continuous,
    Turn,
    NextTurn,
    Permanent,
    SourcePresent,
    UntilReplaced,
    NextUntap,
    Resolution,
    Delayed,
    Unknown
});
domain!(Layer {
    Power,
    Control,
    Ability,
    Restriction,
    Replacement
});
// When an operation samples its input. Missing timing makes no ordering claim.
// These are named boundaries, not a total order on all effects.
domain!(ReadAt {
    BeforePayment,
    OnCast,
    BeforeEqualization,
    BeforeUntap,
    BeforeConditionalControl,
    DuringConditionalControl,
    Current,
    ResolutionStart,
    EachStep
});
domain!(Mode {
    Must,
    May,
    Cannot,
    Unknown
});
domain!(Coverage {
    Exact,
    Conservative,
    Partial,
    Unsupported,
    Inert,
    Characteristics
});
// Link a delayed read to one application of a resource on the same subject.
// The origin is the clause key within this resolution, never a card name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Application {
    Begin,
    RequireSame { origin: String },
}

domain!(Branch {
    Always,
    Success,
    Alternative,
    Optional,
    OnArrival,
    PerItem,
    Delayed
});
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    Read(Resource, Need),
    Write(Resource, Change),
    Emit(Event),
    Listen(Event),
    Transfer(Resource, Resource),
    ForceStep,
    ResolveCopiedMagic,
    UnlessKeyword(u32),
    Choice,
    Rng,
    Reveal,
    Hidden,
    Unknown,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounds {
    pub min: i32,
    pub max: Option<i32>,
}
// A closed assignment at this boundary makes no claim about later settlement.
domain!(ExactAt { UnitConstruction, ChoiceCommit, PowerContribution });
/// A single damage operand before rotation and board clipping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageCell {
    /// One of several directions chosen for the same origin.
    Grid { packet: u8, lateral: i8, forward: i8 },
    /// Relative to a single origin and the effect's facing.
    Centred { lateral: i8, forward: i8 },
    /// Relative to the indexed site in an ordered list of targets.
    AtSite { index: u8, lateral: i8, forward: i8 },
    Edge { column: u8 },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    /// Exact only at the named execution boundary. Ability coverage is independent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact_at: Option<ExactAt>,
    /// Single printed keyword which contributed this term, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printed_flag: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_cell: Option<DamageCell>,
    pub role: Role,
    pub op: Op,
    /// Snapshot or live evaluation point of an explicit read, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<ReadAt>,
    /// An explicit input to an action or follow-up, independent of sibling grants.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local_read: bool,
    pub mode: Mode,
    pub scope: Scope,
    pub duration: Lifetime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application: Option<Application>,
    pub branch: Branch,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enclosing: Vec<Branch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<Bounds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// For a read, the layer consuming it. For a write, the layer producing it.
    pub layer: Option<Layer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
}
impl Term {
    pub(crate) fn valid_input(&self) -> bool {
        if self.local_read && self.layer.is_some() {
            return false;
        }
        matches!(self.op, Op::Read(..)) || (!self.local_read && self.read_at.is_none())
    }

    /// Reject incompatible exactness claims even when the aggregate effects match.
    pub(crate) fn valid_boundary(&self) -> bool {
        use Resource::*;
        let Some(boundary) = self.exact_at else { return true };
        if self.mode != Mode::May {
            return false;
        }
        match boundary {
            ExactAt::UnitConstruction => {
                self.duration == Lifetime::Instant && self.layer.is_none()
                    && self.role == Role::Source && self.branch == Branch::Always
                    && self.printed_flag.is_some_and(u32::is_power_of_two)
                    && matches!(self.op, Op::Write(Stealth | Ward, Change::Set))
                    && self.quantity.is_none()
            }
            ExactAt::ChoiceCommit => {
                self.duration == Lifetime::Instant && self.layer.is_none()
                    && self.branch == Branch::Success
                    && self.quantity == Some(Bounds { min: 1, max: Some(1) })
                    && matches!((self.role, self.op),
                        (Role::Controller, Op::Transfer(Spellbook | Collection, Hand)
                            | Op::Transfer(Hand, Collection))
                            | (Role::Opponent, Op::Transfer(Hand, Banished)))
            }
            ExactAt::PowerContribution => {
                self.duration == Lifetime::SourcePresent
                    && self.layer == Some(Layer::Power)
                    && self.branch == Branch::Always
                    && self.op == Op::Write(Power, Change::Add)
                    && self.quantity.is_some_and(|b| b.max == Some(b.min))
                    && matches!(self.role, Role::Ally | Role::Each)
            }
        }
    }

    /// Explicit state read or prior value needed for the mutation.
    pub fn input_resource(&self) -> Option<Resource> {
        match self.op {
            Op::Read(r, _) => Some(r),
            Op::UnlessKeyword(_) => Some(Resource::Keyword),
            _ => self.mutation_input(),
        }
    }

    /// Prior value needed by a mutation. Continuous contributions register
    /// a modifier without inspecting the accumulated value.
    pub fn mutation_input(&self) -> Option<Resource> {
        match self.op {
            Op::Transfer(source, _) | Op::Write(source, Change::Spend) => Some(source),
            Op::Write(r, Change::Add | Change::Multiply)
                if !matches!(self.duration, Lifetime::Continuous | Lifetime::SourcePresent) =>
            {
                Some(r)
            }
            _ => None,
        }
    }


    pub fn new(role: Role, op: Op) -> Self {
        Self {
            exact_at: None,
            printed_flag: None,
            damage_cell: None,
            role,
            op,
            read_at: None,
            local_read: false,
            mode: Mode::May,
            scope: Scope::Unspecified,
            duration: Lifetime::Instant,
            application: None,
            branch: Branch::Always,
            enclosing: Vec::new(),
            quantity: None,
            layer: None,
            conditions: vec![],
        }
    }
    pub fn read_at(mut self, at: ReadAt) -> Self {
        assert!(matches!(self.op, Op::Read(..)), "timing requires a read");
        self.read_at = Some(at);
        self
    }
    pub fn local(mut self) -> Self {
        assert!(matches!(self.op, Op::Read(..)) && self.layer.is_none());
        self.local_read = true;
        self
    }
    pub fn must(mut self) -> Self {
        self.mode = Mode::Must;
        self
    }
    pub fn n(self, n: impl Into<i32>) -> Self {
        let n = n.into();
        self.range(n, Some(n))
    }
    pub fn range(mut self, min: i32, max: Option<i32>) -> Self {
        self.quantity = Some(Bounds { min, max });
        self
    }
    pub fn at(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }
    pub fn until(mut self, duration: Lifetime) -> Self {
        self.duration = duration;
        self
    }
    pub fn application(mut self, link: Application) -> Self {
        self.application = Some(link);
        self
    }
    pub fn when(mut self, condition: impl Into<String>) -> Self {
        self.conditions.push(condition.into());
        self
    }
    pub fn branch(mut self, b: Branch) -> Self {
        if self.branch != Branch::Always && self.branch != b {
            self.enclosing.push(self.branch);
        }
        self.branch = b;
        self
    }
    pub fn layer(mut self, l: Layer) -> Self {
        self.layer = Some(l);
        self
    }
}
pub fn read(r: Role, k: Resource, n: Need) -> Term {
    Term::new(r, Op::Read(k, n))
}
pub fn write(r: Role, k: Resource, c: Change) -> Term {
    Term::new(r, Op::Write(k, c))
}
pub fn emit(r: Role, e: Event) -> Term {
    Term::new(r, Op::Emit(e))
}
pub fn choice(r: Role) -> Term {
    Term::new(r, Op::Choice)
}
pub fn transfer(r: Role, from: Resource, to: Resource, n: i32) -> Term {
    Term::new(r, Op::Transfer(from, to)).n(n)
}
pub fn draw(r: Role, n: i32) -> [Term; 3] {
    [
        transfer(r, Resource::Spellbook, Resource::Hand, n),
        Term::new(r, Op::Hidden),
        emit(r, Event::Draw).n(n),
    ]
}
pub fn damage(r: Role, n: i32) -> [Term; 3] {
    [
        emit(r, Event::Damage).n(n),
        write(r, Resource::Damage, Change::Add).range(0, None),
        emit(r, Event::Death).branch(Branch::Success),
    ]
}
pub fn summon(r: Role) -> [Term; 3] {
    [
        write(r, Resource::Existence, Change::Create),
        emit(r, Event::Summoned),
        emit(r, Event::Genesis).branch(Branch::Success),
    ]
}
/// An external step never consults the unit's voluntary movement allowance.
/// Arrival still depends on destination legality and forced-movement immunity.
pub fn forced_step(r: Role) -> [Term; 4] {
    [
        Term::new(r, Op::ForceStep).n(1),
        write(r, Resource::Location, Change::Replace).at(Scope::Adjacent),
        emit(r, Event::Move),
        emit(r, Event::Entry).branch(Branch::OnArrival),
    ]
}
pub fn movement(r: Role) -> [Term; 4] {
    [
        read(r, Resource::Movement, Need::Observe),
        write(r, Resource::Location, Change::Replace),
        emit(r, Event::Move),
        emit(r, Event::Entry).branch(Branch::OnArrival),
    ]
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ability {
    pub card: String,
    pub kind: String,
    pub printed_cost: Option<u8>,
    pub thresholds: [u8; 4],
    pub key: String,
    pub binding: String,
    /// Card-local lowering group. Repeated occurrences can describe one execution.
    pub program: String,
    /// Whole printing, never a per-clause keyword assignment.
    pub printed_keywords: u32,
    pub consumer: String,
    pub checkpoint: String,
    pub tests: String,
    pub coverage: Coverage,
    pub terms: Vec<Term>,
}
impl Ability {
    /// A listener and the ordinary cast quote alone do not describe resolution.
    pub fn has_effect_body(&self) -> bool {
        self.terms.iter().any(|t| match t.op {
            Op::Listen(_) => false,
            Op::Read(Resource::Mana | Resource::Threshold, Need::AtLeast)
            | Op::Read(Resource::CastThreshold, Need::Observe) => !self.key.starts_with("Cast/"),
            _ => true,
        })
    }

    pub fn unknown(&self) -> bool {
        matches!(self.coverage, Coverage::Partial | Coverage::Unsupported)
    }
    pub fn event(&self, event: Event) -> Mode {
        if self.terms.iter().any(|t| t.op == Op::Emit(event)) {
            Mode::May
        } else if matches!(self.coverage, Coverage::Exact | Coverage::Inert) {
            Mode::Cannot
        } else {
            Mode::Unknown
        }
    }
}

#[path = "acts.rs"]
mod acts;
pub use acts::*;

/// Conservative dependencies for a single occurrence, derived from its ordered terms.
/// Check Ability::coverage before interpreting absent effects.
#[derive(Default, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct EffectSummary {
    pub reads: BTreeSet<Resource>,
    pub writes: BTreeSet<Resource>,
    pub emits: BTreeSet<Event>,
    pub listens: BTreeSet<Event>,
    pub durations: BTreeSet<Lifetime>,
    pub choice: bool,
    pub hidden: bool,
    pub reveal: bool,
    pub random: bool,
    pub forced_step: bool,
    pub copied_magic: bool,
    // Inputs whose changes can invalidate a persistent result.
    pub depends_on: BTreeSet<Resource>,
}

impl Ability {
    /// Explicit reads are shared unless scoped. A mutation's old value
    /// belongs to that operation, even if another write has the same layer.
    pub(crate) fn inputs_for(&self, output: usize) -> impl Iterator<Item = (usize, Resource)> {
        let layer = self.terms[output].layer;
        self.terms.iter().enumerate().filter_map(move |(i, t)| {
            let shared = matches!(t.op, Op::Read(..) | Op::UnlessKeyword(_))
                && !t.local_read && (t.layer.is_none() || t.layer == layer);
            if i == output || shared { Some((i, t.input_resource()?)) } else { None }
        })
    }

    pub fn effect_summary(&self) -> EffectSummary {
        use Resource as R;
        let mut f = EffectSummary::default();
        for (index, t) in self.terms.iter().enumerate() {
            if let (Some(Application::RequireSame { .. }), Op::Read(r, _)) = (&t.application, t.op)
            {
                f.depends_on.extend([r, R::Existence]);
            }
            f.durations.insert(t.duration);
            let ongoing = matches!(t.duration, Lifetime::Continuous | Lifetime::SourcePresent);
            if ongoing {
                f.depends_on.extend(self.inputs_for(index).map(|(_, r)| r));
            }
            if ongoing && !matches!(t.scope, Scope::Unspecified | Scope::Realm | Scope::Top) {
                f.depends_on.insert(R::Location);
            }
            if t.duration == Lifetime::SourcePresent {
                f.depends_on.insert(R::Existence);
            }
            f.reads.extend(t.input_resource());
            match t.op {
                Op::Read(..) | Op::UnlessKeyword(_) => {}
                Op::Write(r, _) => {
                    f.writes.insert(r);
                }
                Op::Transfer(from, to) => {
                    f.writes.extend([from, to]);
                }
                Op::Listen(e) => {
                    f.listens.insert(e);
                }
                Op::Emit(e) => {
                    f.emits.insert(e);
                }
                Op::ForceStep => {
                    f.forced_step = true;
                    // Movement is a separate term. A forced step bypasses voluntary movement.
                }
                Op::ResolveCopiedMagic => f.copied_magic = true,
                Op::Hidden => f.hidden = true,
                Op::Reveal => f.reveal = true,
                Op::Rng => f.random = true,
                Op::Choice => f.choice = true,
                Op::Unknown => {}
            }
        }
        f
    }
}
