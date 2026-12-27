use super::{Bound, Slots};
use crate::dsl::movement::{Adjacent, Destination, Pull, Subject};
use crate::{Card, declarations::Target};

mod native {
    include!("zone_action_ops.rs");
}

pub(super) mod ops {
    use super::Pull;
    use crate::catalog::OutputCard;
    include!("zone_plan_ops.rs");

    #[derive(Clone, Copy, Eq, PartialEq)]
    pub(crate) enum ZoneAction {
        Pull(Pull),
        RecycleUniques,
    }
}
use ops::{ZoneAction, ZoneAction::RecycleUniques, ZonePlan, ZonePlan::*};

// The generated table and binding audit use the existing native operation
// names. The compiler retains the actual selector until that boundary.
impl std::fmt::Debug for ZoneAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.encode().fmt(f)
    }
}

impl Pull {
    const fn then_draw(self) -> ZonePlan {
        ZoneAction::Pull(self).then_draw()
    }
}

impl ZoneAction {
    const fn encode(self) -> native::ZoneAction {
        match self {
            Self::Pull(Pull(Adjacent {
                destination: Destination::Target(Target::WaterSite),
                subject: Subject::AbovegroundUnit,
            })) => native::ZoneAction::PullIntoWater,
            Self::Pull(_) => {
                panic!("unsupported destination or unit for a pull followed by a draw")
            }
            Self::RecycleUniques => native::ZoneAction::RecycleUniques,
        }
    }

    const fn then_draw(self) -> ZonePlan {
        self.encode();
        ZonePlan::ThenDraw(self)
    }
}

#[path = "dsl/families/zone_plan.rs"]
mod zone_plan_rules;
use zone_plan_rules::RULES;

pub(super) fn bind(c: &Card) -> Option<(&'static str, ZonePlan)> {
    super::bind_policy!(c, RULES, ZonePlan)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str(include_str!("zone_plan_ops.rs"));
    out.push('\n');
    out.push_str(include_str!("zone_action_ops.rs"));
    out.push_str("use self::ZoneAction::{PullIntoWater, RecycleUniques};\n");
    super::emit_bound_policy(
        out,
        cards,
        "zone_plan",
        "ZonePlan",
        slots.iter().map(Slots::zone_plan),
    );
    out.push('\n');
}

#[test]
fn printed_rules_survive_a_rename_and_reject_the_wrong_kind() {
    for &(kind, text, op) in RULES {
        let mut c: Card = serde_json::from_value(
            serde_json::json!({"name":"Renamed","type":kind,"text":text,"keywords":{},"script":{}}),
        )
        .unwrap();
        assert_eq!(bind(&c), Some((text, op)));
        c.kind.clear();
        assert!(bind(&c).is_none());
    }
}

impl Slots {
    pub(crate) fn zone_plan(&self) -> Option<ZonePlan> {
        self.sources.iter().find_map(|(_, rule)| match rule {
            Bound::ZonePlan(plan) => Some(*plan),
            _ => None,
        })
    }
}

impl ZonePlan {
    /// One executable plan can own multiple occurrences in printed order.
    pub(super) fn keys(self) -> &'static [&'static str] {
        match self {
            CollectionForm { .. } | MortalToEvilFromHand => &["Activated/0"],
            BindUntilSpellcaster { on_entry: true } => &["Static/0"],
            BindUntilSpellcaster { on_entry: false }
            | LinkContiguousSites { .. }
            | RevealAndBanish {
                caster_chooses_if_evil: false,
            } => &["Cast/0"],
            DisableThenMayTransformAtStart { .. } => &["Cast/0", "StartOfTurn/1"],
            ThenDraw(_)
            | LinkTwoSites
            | DestroyChosenAlliedSitesAndContents
            | MatchSacrificesByType
            | RevealAndBanish {
                caster_chooses_if_evil: true,
            } => &["Cast/0", "Cast/1"],
            DrawDistinctEvilMinions { .. }
            | BanishNamedSpellFromOpponentZones
            | MayTransformFromTop { .. } => &["Cast/0", "Cast/1", "Cast/2"],
        }
    }

    pub(crate) fn target(self) -> Option<Target> {
        Some(match self {
            CollectionForm { .. }
            | MortalToEvilFromHand
            | BindUntilSpellcaster { on_entry: true } => return None,
            BindUntilSpellcaster { on_entry: false } => Target::NearbyEvilMinion,
            DisableThenMayTransformAtStart { .. } => Target::NearbyMinion,
            ThenDraw(action) => action.target(),
            _ => Target::None,
        })
    }
}

#[test]
fn both_draw_occurrences_and_the_runtime_use_the_same_bound_action() {
    use crate::domain::{Event, Op};

    let mut card = crate::catalogue()
        .into_iter()
        .find(|c| c.name == "Riptide")
        .unwrap();
    card.name = "Renamed printing".into();
    let cards = std::slice::from_ref(&card);
    let mut bindings = super::bind_cards(cards);
    let (first, draw) = card.text.split_once(". ").unwrap();
    let rows = || {
        [("0", &card.text[..first.len() + 1]), ("1", draw)].map(|(ordinal, clause)| super::Clause {
            card: &card.name,
            hook: "Cast",
            ordinal,
            clause,
            route: "Native",
            ..Default::default()
        })
    };
    let pull = ZoneAction::Pull(
        Destination::Target(Target::WaterSite).pull_adjacent(Subject::AbovegroundUnit),
    );
    assert_eq!(bindings[0].zone_plan(), Some(ThenDraw(pull)));
    // Change only the operand. Looking up the original text again would undo this change.
    let mut draw_terms = None;
    for (action, target) in [(pull, Target::WaterSite), (RecycleUniques, Target::None)] {
        let [(_, Bound::ZonePlan(plan))] = bindings[0].sources.as_mut_slice() else {
            panic!("expected one plan")
        };
        *plan = action.then_draw();
        assert_eq!(bindings[0].zone_plan().unwrap().target(), Some(target));
        let mut table = String::new();
        emit(&mut table, cards, &bindings);
        assert!(table.contains(&format!("0 => Some(ZonePlan::ThenDraw({action:?}))")));
        let crate::catalog::Projection { rows: effects, .. } =
            super::project(cards, &bindings, rows(), &[], &[Default::default()]);
        let [initial, continuation] = &effects[..] else {
            panic!("expected two occurrences")
        };
        assert_eq!(
            (initial.key.as_str(), continuation.key.as_str()),
            ("Cast/0", "Cast/1")
        );
        assert_eq!(
            initial.terms.iter().any(|x| x.op == Op::ForceStep),
            action == pull
        );
        assert_eq!(
            initial.terms.iter().any(|x| x.op == Op::Rng),
            action == RecycleUniques
        );
        assert!(
            continuation
                .terms
                .iter()
                .any(|x| x.op == Op::Emit(Event::Draw))
        );
        assert_eq!(
            draw_terms.get_or_insert_with(|| continuation.terms.clone()),
            &continuation.terms
        );
    }
}

#[test]
#[should_panic(expected = "duplicate rule")]
fn a_repeated_paragraph_cannot_silently_drop_a_draw() {
    let mut card = crate::catalogue()
        .into_iter()
        .find(|c| c.name == "Riptide")
        .unwrap();
    card.text = format!("{0}\n\n{0}", card.text);
    super::bind_cards(&[card]);
}
