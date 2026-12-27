pub mod ops {
    use crate::dsl::selection::Selection;
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Summoned { Ghoul, Skeleton }
    /// The compiler lowers this selection to a slice of eligible card IDs.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct DeploymentFilter {
        pub(super) words: &'static [&'static str],
    }

    impl DeploymentFilter {
        pub fn matches(self, card: &crate::Card) -> bool {
            card.kind == "Minion"
                && card.rarity.as_deref() == Some("Ordinary")
                && card.name.split_whitespace().any(|word| self.words.contains(&word))
        }

        pub fn describe(self) -> String {
            format!("Ordinary minion named with {}", self.words.join(" or "))
        }
    }

    include!("resolution_ops.rs");
}
use crate::dsl::selection::Selection::{Choose, Target};
use ops::{
    ContactEffect::*, DeckOp::*, Filter::*, Outcome::*, Participants::*, PickCount::*, PickFilter::*, PileAccess::*, Placement::*,
    Program::*, Reach::*, SearchZone::*, Subject::*, Timing::*, Travel::*, TurnAction::*, *,
};

pub(crate) const fn ordinary_named(words: &'static [&'static str]) -> DeploymentFilter {
    DeploymentFilter { words }
}

const fn selection(reach: Reach, subject: Subject, outcome: Outcome) -> Choice {
    Choice {
        reach,
        select: Choose(subject),
        outcome,
        heal_instead: None,
    }
}
const fn choose(reach: Reach, subject: Subject, outcome: Outcome) -> Program {
    Select(selection(reach, subject, outcome))
}
const fn target(reach: Reach, subject: Subject, outcome: Outcome) -> Program {
    Select(Choice {
        select: Target(subject),
        ..selection(reach, subject, outcome)
    })
}
impl PileAccess {
    pub(crate) const fn banish(self, count: PickCount, eligible: PickFilter) -> Program {
        Banish(BanishPlan { access: self, count, eligible })
    }
}

struct FindCards(Filter, &'static [SearchZone]);

const fn find(filter: Filter, zones: &'static [SearchZone]) -> FindCards {
    FindCards(filter, zones)
}

impl FindCards {
    const fn summon(self, summon: Placement) -> Search {
        Search { filter: self.0, zones: self.1, summon, bound_to_source: false }
    }
}

impl Search {
    const fn banish_when_source_leaves(mut self) -> Self {
        self.bound_to_source = true;
        self
    }
}

#[path = "dsl/families/resolutions.rs"]
mod resolutions_rules;
pub(crate) use resolutions_rules::DEFINITIONS;

/// Which part of one instruction belongs to a printed occurrence.
/// A repeated trigger executes the whole instruction at a different time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Fragment {
    Whole,
    Flight,
    Monument,
    Inspect,
    Deploy,
    Bottom,
    Return,
    RepeatDeath,
    SummonFromCollection,
    GrantDeathTrigger,
    FindAndSummon,
    SourceLeaves,
}

impl Program {
    pub(crate) fn fragments(self) -> &'static [(&'static str, Fragment)] {
        use Fragment::*;
        match self {
            OnTurn(_, ChooseFlightOrMonument) => &[
                ("Triggered/0", Flight), ("Triggered/1", Monument),
            ],
            DeployAdjacent { .. } => &[
                ("Genesis/0", Inspect), ("Genesis/1", Deploy), ("Genesis/2", Bottom),
            ],
            ReturnAtStart { banish_on_repeat: true, .. } => &[
                ("Deathrite/0", Return), ("Deathrite/1", RepeatDeath),
            ],
            FromCollectionOnDeath { .. } => &[
                ("Deathrite/0", SummonFromCollection), ("Deathrite/1", GrantDeathTrigger),
            ],
            Find(Search { bound_to_source: true, .. }) => &[
                ("Genesis/0", FindAndSummon), ("Static/1", SourceLeaves),
            ],
            _ => &[],
        }
    }

    /// Only Order is an indexed list of operations. Multiple fragments of
    /// another program identify parts of one runtime instruction at index 0.
    pub(crate) fn operations(self, key: &str) -> Vec<(usize, String)> {
        self.fragment(key).expect("unbound resolution occurrence");
        match self {
            Order(ops) => ops.iter().enumerate().map(|(i, op)| (i, format!("{op:?}"))).collect(),
            _ => vec![(0, format!("{self:?}"))],
        }
    }

    pub(crate) fn repeated_trigger(self) -> Option<(&'static str, &'static str)> {
        matches!(self, DeployAdjacent { also_on_death: true, .. })
            .then_some(("Genesis & Deathrite", "Deathrite/3"))
    }

    pub(crate) fn fragment(self, key: &str) -> Option<Fragment> {
        let parts = self.fragments();
        if parts.is_empty() || self.repeated_trigger().is_some_and(|(_, k)| key == k) {
            return Some(Fragment::Whole);
        }
        parts.iter().find_map(|&(k, part)| (k == key).then_some(part))
    }
}

/// Reject data that could open an empty decision or spend one choice twice.
pub fn validate(program: Program) {
    match program {
        Order(ops) => {
            assert!(!ops.is_empty(), "empty deck program");
            for op in ops {
                if let Draw(n) = op {
                    assert!(
                        *n > 0,
                        "empty draw"
                    );
                }
            }
        }
        DeployAdjacent { top, eligible, .. } => {
            assert!(top > 0, "empty search");
            let words = eligible.words;
            assert!(!words.is_empty(), "empty name filter");
            for (i, word) in words.iter().enumerate() {
                assert!(!word.is_empty() && !word.contains(char::is_whitespace), "expected a whole name word");
                assert!(!words[..i].contains(word), "duplicate name word");
            }
        }
        Find(search) | TapToFind(search) => {
            assert!(!search.zones.is_empty(), "missing search zones");
            let mut book = false;
            for (i, &zone) in search.zones.iter().enumerate() {
                assert!(!search.zones[..i].contains(&zone), "duplicate search zone");
                if matches!(zone, SpellbookOnRequest | TopThenShuffle(_)) {
                    assert!(!book, "incompatible spellbook searches");
                    assert!(zone != TopThenShuffle(0), "empty spellbook window");
                    book = true;
                }
            }
        }
        Banish(rule) => assert!(rule.count.limit() > 0, "empty banishment"),
        ForwardStrike { steps } => assert!(steps > 0, "empty movement"),
        Select(Choice {
            outcome: TransferWard,
            select,
            ..
        }) => {
            assert_eq!(select.subject(), Warded, "a transfer requires a donor")
        }
        _ => {}
    }
}

#[test]
fn operations_keep_repeated_indices_and_shared_fragment_identity() {
    let order = Order(&[MayBottom, MayBottom, Draw(1)]);
    assert_eq!(order.operations("Genesis/0"), [
        (0, "MayBottom".into()),
        (1, "MayBottom".into()),
        (2, "Draw(1)".into()),
    ]);
    let deploy = DeployAdjacent {
        top: 4,
        eligible: ordinary_named(&["Rat"]),
        also_on_death: true,
    };
    for key in ["Genesis/0", "Genesis/1", "Genesis/2", "Deathrite/3"] {
        assert_eq!(deploy.operations(key), [(0, format!("{deploy:?}"))]);
    }
}

#[test]
fn validate_repetitions_and_draw_continuations() {
    validate(Order(&[Draw(1), MayBottom]));
    for bad in [
        LookAtCollection.banish(Required(0), AnyCard),
        SearchSpellbook.banish(UpTo(0), Beasts),
        DeployAdjacent { top: 1, eligible: ordinary_named(&[]), also_on_death: true },
        DeployAdjacent { top: 0, eligible: ordinary_named(&["Bat"]), also_on_death: false },
        DeployAdjacent { top: 1, eligible: ordinary_named(&["Bat", "Bat"]), also_on_death: false },
        DeployAdjacent { top: 1, eligible: ordinary_named(&["Bat King"]), also_on_death: false },
        Find(find(Angel, &[]).summon(Here)),
        TapToFind(find(Angel, &[Cemetery, Cemetery]).summon(Here)),
        Find(find(Angel, &[TopThenShuffle(0)]).summon(Here)),
        Find(find(Angel, &[SpellbookOnRequest, TopThenShuffle(1)]).summon(Here)),
        Order(&[Draw(0)]),
        Order(&[]),
        choose(Nearby, AnyUnit, TransferWard),
    ] {
        assert!(std::panic::catch_unwind(|| validate(bad)).is_err());
    }
}

#[test]
fn adjacent_deployment_filter_follows_whole_name_words_and_printed_rarity() {
    let mut cards = crate::catalogue();
    let filter = ordinary_named(&["Rat", "Rats"]);
    let matches = |cards: &[crate::Card]| {
        let mut found: Vec<_> = cards.iter().filter(|c| filter.matches(c)).map(|c| c.name.clone()).collect();
        found.sort();
        found
    };
    assert_eq!(matches(&cards), ["Cemetery Rats", "Granary Rats", "Plague Rat", "Sewer Rats"]);
    cards.reverse();
    for card in &mut cards {
        match &*card.name {
            "Sewer Rats" => card.rarity = Some("Unique".to_owned()),
            "Plague Rat" => card.name = "Plague Rattle".to_owned(),
            "Rat King" => card.rarity = Some("Ordinary".to_owned()),
            "Cemetery Rats" => card.kind = "Site".to_owned(),
            _ => {}
        }
    }
    assert_eq!(matches(&cards), ["Granary Rats", "Rat King"]);
    assert!(cards.iter().any(|c| ordinary_named(&["Soldier"]).matches(c)));
}
