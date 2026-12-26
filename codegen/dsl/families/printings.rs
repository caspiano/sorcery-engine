//! Physical token and frame corrections missing from the catalogue feed.
//! Named printings belong here even when several cards share identical text.
use Element::*;

#[derive(Clone, Copy)]
pub(crate) enum Element {
    Air,
    Earth,
    Fire,
    Water,
}

#[derive(Clone, Copy)]
pub(crate) struct Printing {
    pub name: &'static str,
    pub token: bool,
    pub frog: bool,
    pub element: Option<Element>,
    pub tribe: Option<&'static str>,
}

const fn printing(name: &'static str) -> Printing {
    Printing {
        name,
        token: false,
        frog: false,
        element: None,
        tribe: None,
    }
}
impl Printing {
    const fn token(self) -> Self {
        Self {
            token: true,
            ..self
        }
    }
    const fn frog(self) -> Self {
        Self {
            frog: true,
            ..self.token()
        }
    }
    const fn frame(self, element: Element) -> Self {
        Self {
            element: Some(element),
            ..self
        }
    }
    const fn tribe(self, name: &'static str) -> Self {
        Self {
            tribe: Some(name),
            ..self
        }
    }
}

pub(crate) const PRINTINGS: &[Printing] = &[
    printing("Tawny").token().frame(Air),
    printing("Castle Servants").frame(Air),
    printing("Skeleton").token().frame(Air).tribe("Undead"),
    printing("Bruin").token().frame(Earth),
    printing("Common Cottagers").frame(Earth),
    printing("Blacksmith Family").frame(Fire),
    printing("Fisherman's Family").frame(Water),
    printing("Frog").frog().frame(Water).tribe("Beast"),
    printing("Frog (Blue)").frog().frame(Water),
    printing("Frog (Green)").frog().frame(Water),
    printing("Frog (Red)").frog().frame(Water),
    printing("Lance").token(),
    printing("Foot Soldier (English)").token(),
    printing("Foot Soldier (Saracen)").token(),
    printing("Foot Soldier 1").token(),
    printing("Foot Soldier 2").token(),
    printing("Foot Soldier 3").token(),
    printing("Foot Soldiers").token(),
];

#[test]
fn printing_corrections_are_unique() {
    let mut seen = std::collections::BTreeSet::new();
    for p in PRINTINGS {
        assert!(seen.insert(p.name), "duplicate correction for {}", p.name);
    }
}
