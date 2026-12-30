//! Physical token and frame corrections missing from the catalogue feed.
//! These follow printing identity even when an alternate catalogue changes the text.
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
    pub kind: &'static str,
    pub name: &'static str,
    pub token: bool,
    pub frog: bool,
    pub element: Option<Element>,
    pub no_printed_tribes: bool,
    pub tribe: Option<&'static str>,
}

const fn printing(kind: &'static str, name: &'static str) -> Printing {
    Printing {
        kind,
        name,
        token: false,
        frog: false,
        element: None,
        no_printed_tribes: false,
        tribe: None,
    }
}
impl Printing {
    const fn token(self) -> Self {
        assert!(!self.token, "duplicate token correction");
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
        assert!(self.element.is_none(), "duplicate frame correction");
        Self {
            element: Some(element),
            ..self
        }
    }
    const fn no_printed_tribes(self) -> Self {
        assert!(self.tribe.is_none() && !self.no_printed_tribes, "duplicate tribe correction");
        Self { no_printed_tribes: true, ..self }
    }
    const fn tribe(self, name: &'static str) -> Self {
        assert!(self.tribe.is_none() && !self.no_printed_tribes, "duplicate tribe correction");
        Self {
            tribe: Some(name),
            ..self
        }
    }
}

crate::dsl::cards::register! {
    pub(crate) PRINTINGS: Printing => printing;
}

#[test]
fn printing_corrections_are_unique_and_keep_their_scope() {
    let mut seen = std::collections::BTreeSet::new();
    for p in PRINTINGS {
        assert!(seen.insert(p.name), "duplicate correction for {}", p.name);
        assert_eq!(p.kind, if p.name == "Lance" { "Artifact" } else { "Minion" });
    }
    assert_eq!(PRINTINGS.len(), 19);
    assert_eq!(PRINTINGS.iter().filter(|p| p.no_printed_tribes).count(), 1);
    assert_eq!(PRINTINGS.iter().filter(|p| p.token).count(), 14);
    assert_eq!(PRINTINGS.iter().filter(|p| p.frog).count(), 4);
    assert_eq!(PRINTINGS.iter().filter(|p| p.element.is_some()).count(), 11);
    assert_eq!(PRINTINGS.iter().filter(|p| p.tribe.is_some()).count(), 3);
    assert!(PRINTINGS.iter().any(|p| p.name == "Lance" && p.tribe == Some("Weapon")));
}
