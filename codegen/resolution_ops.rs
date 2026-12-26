#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach { Adjacent, Nearby }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject { TappedAlly, AnyUnit, EnemyMinion, SpellcasterMinion, Monster, WoundedMinion, Warded }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Untap, Damage(u8), TapAndPull, Kill, Ward, TransferWard }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub reach: Reach,
    pub select: Selection<Subject>,
    pub outcome: Outcome,
    pub heal_instead: Option<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckOp { MayBottom, OpponentMayExchange, Draw(u8) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PileAccess { SearchSpellbook, LookAtCollection }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickFilter { AnyCard, Beasts }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickCount { Required(u8), UpTo(u8) }
impl PickCount {
    pub fn limit(self) -> u8 {
        match self {
            Self::Required(n) | Self::UpTo(n) => n,
        }
    }
    pub fn allows_stop(self) -> bool {
        matches!(self, Self::UpTo(_))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BanishPlan {
    pub access: PileAccess,
    pub count: PickCount,
    pub eligible: PickFilter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter { SameName, Angel, Beast { airborne: bool, max_cost: u8 } }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement { Here, WithinRegion, Anywhere }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchZone { Hand, Cemetery, SpellbookOnRequest, TopThenShuffle(u8) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Search {
    pub zones: &'static [SearchZone],
    pub filter: Filter,
    pub summon: Placement,
    pub bound_to_source: bool,
}
impl Search {
    pub fn top(self) -> Option<u8> {
        self.zones.iter().find_map(|zone| match zone {
            SearchZone::TopThenShuffle(n) => Some(*n),
            _ => None,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Participants { WeakerAllyInRegion, AdjacentMinion, OtherHere }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Travel { FlyTo, PullHere, AlreadyHere }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactEffect { GiveWard, Cocoon, CarryDisabled }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    pub select: Selection<Participants>,
    pub travel: Travel,
    pub optional: bool,
    pub then: ContactEffect,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing { Start, End, StartAndEnd }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnAction {
    PullAdjacentEnemies { require_submerged: bool },
    MayPushEachEnemyHere { allow_void: bool },
    MayTransferWard { reach: Reach, include_sites: bool },
    ChooseFlightOrMonument,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    MayReturnAttackedAllyHere { weaker_only: bool, other: bool },
    MayPushHereAfterMagic { include_caster: bool, allow_void: bool },
    FromCollectionOnDeath { summon: Summoned, death_token: Summoned },
    RiseOnAllyDeath { mortal_only: bool, land_only: bool, tapped: bool },
    DeployAdjacent { top: u8, eligible: DeploymentFilter, also_on_death: bool },
    ReturnAtStart { underground: bool, banish_on_repeat: bool },
    OnTurn(Timing, TurnAction),
    Meet(Contact),
    ForwardStrike { steps: u8 },
    Select(Choice),
    Banish(BanishPlan),
    Order(&'static [DeckOp]),
    Find(Search),
    TapToFind(Search),
}
