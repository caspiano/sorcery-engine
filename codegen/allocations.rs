use super::{Card, Slots};
use crate::declarations::Target;
use std::fmt::Write;
#[allow(dead_code)]
#[path = "allocation_ops.rs"]
pub(super) mod ops;
use ops::{Aim::*, Amount::*, Origin::*, Plan::*, Tribe::*, *};

const EXPLOSION: [(i8, i8, i16); 9] = [
    (-1, -1, 3),
    (0, -1, 5),
    (1, -1, 3),
    (-1, 0, 5),
    (0, 0, 7),
    (1, 0, 5),
    (-1, 1, 3),
    (0, 1, 5),
    (1, 1, 3),
];
const WREATHED: [(i8, i8, i16); 8] = [
    (-1, -1, 2),
    (0, -1, 2),
    (1, -1, 2),
    (-1, 0, 2),
    (1, 0, 2),
    (-1, 1, 2),
    (0, 1, 2),
    (1, 1, 2),
];
/// Day of Judgment's cross, with its short arm pointing in the chosen direction.
const CROSS: [(i8, i8, i16); 6] = [
    (0, 1, 3),
    (-1, 0, 3),
    (0, 0, 7),
    (1, 0, 3),
    (0, -1, 3),
    (0, -2, 3),
];

#[path = "dsl/families/allocations.rs"]
mod allocations_rules;
use allocations_rules::DIRECTIONS;
pub(super) use allocations_rules::PLANS;
const CONE_OF_FLAME: [(i8, i8, i16); 9] = [
    (0, 1, 5),
    (-1, 2, 3),
    (0, 2, 3),
    (1, 2, 3),
    (-2, 3, 1),
    (-1, 3, 1),
    (0, 3, 1),
    (1, 3, 1),
    (2, 3, 1),
];
const FLAME_STRIKE: [(i8, i8, i16); 4] = [(0, 1, 3), (-1, 2, 1), (0, 2, 1), (1, 2, 1)];
const FIREBREATHING: [(i8, i8, i16); 4] = [(0, 1, 4), (-1, 1, 1), (1, 1, 1), (0, 2, 1)];
const FROST_BREATH: [(i8, i8, i16); 4] = [(0, 1, 2), (-1, 1, 1), (1, 1, 1), (0, 2, 1)];
const BURNING_HANDS: [(i8, i8, i16); 2] = [(0, 1, 2), (0, 2, 1)];
const LAVA_FLOW: [(i8, i8, i16); 3] = [(0, 0, 5), (0, 1, 4), (0, 2, 2)];
const FLAME_WAVE: [i16; 4] = [7, 5, 3, 1];

#[derive(Clone, Copy, Debug)]
pub(super) enum Shape {
    Grid(&'static [(i8, i8, i16)]),
    Edge(&'static [i16]),
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Pattern {
    pub(super) shape: Shape,
    pub(super) twice: bool,
    pub(super) disable: bool,
    pub(super) other_at_sites: bool,
}
impl Pattern {
    const fn new(shape: Shape) -> Self {
        Self {
            shape,
            twice: false,
            disable: false,
            other_at_sites: false,
        }
    }
    const fn twice(self) -> Self {
        Self {
            twice: true,
            ..self
        }
    }
    const fn disable(self) -> Self {
        Self {
            disable: true,
            ..self
        }
    }
    const fn other_at_sites(self) -> Self {
        Self {
            other_at_sites: true,
            ..self
        }
    }

    fn lower(self, caster: &str) -> String {
        let mut code = match self.shape {
            Shape::Grid(cells) => format!("Area::grid(&{cells:?})"),
            Shape::Edge(columns) => format!("Area::edge(&{columns:?})"),
        };
        if self.twice {
            code.push_str(".twice()");
        }
        if self.disable {
            code.push_str(".disable()");
        }
        if self.other_at_sites {
            code.push_str(".other_at_sites()");
        }
        if !caster.is_empty() {
            write!(code, ".casters({caster})").unwrap();
        }
        code
    }
}
const AREA_CASTERS: &[(&str, &str)] = &[
    (
        "May be cast by an allied Beast or Dragon. ",
        "BEAST_MINION_TYPE | DRAGON_MINION_TYPE",
    ),
    ("May be cast by an allied Mortal. ", "MORTAL_MINION_TYPE"),
    (
        "May be cast by a Beast or Spirit. ",
        "BEAST_MINION_TYPE | SPIRIT_MINION_TYPE",
    ),
];

#[derive(Debug, Clone, Copy)]
pub(crate) struct Allocation {
    pub(super) plan: Plan,
    direction: Option<(usize, &'static str)>,
}

impl Allocation {
    pub(super) fn directional(self) -> Option<(Pattern, &'static str)> {
        self.direction
            .map(|(index, caster)| (DIRECTIONS[index].1, caster))
    }

    pub(crate) fn target(self) -> Target {
        match self.plan {
            Grid { aim: WithinTwo, .. } => Target::LocationWithinTwoSteps,
            Grid { aim: Location, .. } => Target::Square,
            BreakWards { .. } => Target::Site,
            SlideToLimit { .. } => Target::Slide,
            _ => Target::None,
        }
    }

    pub(super) fn description(self) -> String {
        let description = if let Some((area, casters)) = self.directional() {
            area.lower(casters)
        } else {
            format!("{:?}", self.plan)
        };
        format!("{:?} → {description}", self.target())
    }
}

pub(crate) fn bind(c: &Card) -> Option<Allocation> {
    if c.kind != "Magic" {
        return None;
    }
    let (body, caster) = AREA_CASTERS
        .iter()
        .find_map(|(prefix, types)| c.text.strip_prefix(prefix).map(|t| (t, *types)))
        .unwrap_or((&c.text, ""));
    let mut candidates = DIRECTIONS
        .iter()
        .enumerate()
        .filter(|(_, (text, _))| body == *text)
        .map(|(index, _)| Allocation {
            plan: Directional,
            direction: Some((index, caster)),
        })
        .chain(
            PLANS
                .iter()
                .filter(|(text, _)| c.text == *text)
                .map(|&(_, plan)| Allocation {
                    plan,
                    direction: None,
                }),
        );
    let plan = candidates.next()?;
    assert!(
        candidates.next().is_none(),
        "ambiguous allocation on {}",
        c.name
    );
    Some(plan)
}

pub(super) fn emit_areas(out: &mut String, cards: &[Card], slots: &[Slots]) {
    let mut used = [false; DIRECTIONS.len()];
    for (id, c) in cards.iter().enumerate() {
        if let Some((index, caster)) = slots[id].allocation.and_then(|a| a.direction) {
            used[index] = true;
            let area = DIRECTIONS[index].1.lower(caster);
            writeln!(
                out,
                "            {id} => Some(const {{ &{area} }}), // {}",
                c.name
            )
            .unwrap();
        }
    }
    assert!(used.into_iter().all(|v| v), "unbound directional template");
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str("\npub(crate) mod allocation {\n");
    out.push_str(include_str!("allocation_ops.rs"));
    out.push_str("use self::{Plan::*, Aim::*, Origin::*, Tribe::*, Amount::*};\nimpl crate::cards::CardId { pub(crate) fn allocation(self) -> Option<&'static Plan> { match self.0 {\n");
    for (id, card) in cards.iter().enumerate() {
        if let Some(Allocation { plan, .. }) = slots[id].allocation {
            let expression = match plan {
                Grid {
                    aim,
                    cells,
                    banish_evil,
                    ward_centre,
                    minions_only,
                } => format!(
                    "Grid {{ aim: {aim:?}, cells: &{cells:?}, banish_evil: {banish_evil}, ward_centre: {ward_centre}, minions_only: {minions_only} }}"
                ),
                _ => format!("{plan:?}"),
            };
            writeln!(out, "    {id} => Some(&{expression}), // {}", card.name).unwrap();
        }
    }
    out.push_str("    _ => None,\n} } }\n}\n");
}

#[test]
fn renamed_instructions_preserve_binding_and_require_the_right_kind() {
    for (kind, text) in PLANS
        .iter()
        .map(|&(text, _)| ("Magic", text))
        .chain(DIRECTIONS.iter().map(|&(text, _)| ("Magic", text)))
    {
        let mut card: Card = serde_json::from_value(serde_json::json!({
            "name": "Synthetic", "type": kind, "text": text, "keywords": {}, "script": {}
        }))
        .unwrap();
        let meaning = bind(&card).unwrap().description();
        card.name = "Another host".into();
        assert_eq!(bind(&card).unwrap().description(), meaning);
        card.kind = "Site".into();
        assert!(bind(&card).is_none());
    }
}
