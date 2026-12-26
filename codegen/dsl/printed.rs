//! Typed selectors for reviewed text. The final builder step produces the
//! compact columns consumed by existing policy emitters and static analysis.
use crate::declarations::Target;
use crate::dsl::selection::Selection;
type Text = &'static str;
type Occurrences = &'static [(Text, Text)];

#[derive(Clone, Copy)]
pub(crate) struct Printed(Text, Text);
pub(crate) const fn minion(text: Text) -> Printed {
    Printed("Minion", text)
}
pub(crate) const fn magic(text: Text) -> Printed {
    Printed("Magic", text)
}
pub(crate) const fn site(text: Text) -> Printed {
    Printed("Site", text)
}
pub(crate) const fn avatar(text: Text) -> Printed {
    Printed("Avatar", text)
}
pub(crate) const fn artifact(text: Text) -> Printed {
    Printed("Artifact", text)
}
pub(crate) const fn aura(text: Text) -> Printed {
    Printed("Aura", text)
}

pub(crate) struct Scoped(Printed, Occurrences);
impl Printed {
    /// Another policy already owns the printed occurrence and projects both effects.
    pub(crate) const fn companion(self) -> Scoped {
        Scoped(self, &[])
    }

    pub(crate) const fn apply<T>(self, op: T) -> (Text, Text, T) {
        assert!(!self.1.is_empty(), "empty printed rule");
        (self.0, self.1, op)
    }
    pub(crate) const fn clauses(self, keys: Occurrences) -> Scoped {
        assert!(!keys.is_empty(), "a scoped rule needs a printed occurrence");
        let mut i = 0;
        while i < keys.len() {
            let (key, text) = keys[i];
            assert!(!text.is_empty(), "empty instruction");
            let key = key.as_bytes();
            let mut pos = 0;
            while pos < key.len() && key[pos] != b'/' {
                pos += 1;
            }
            assert!(pos > 0 && pos + 1 < key.len(), "expected Hook/ordinal");
            pos += 1;
            while pos < key.len() {
                assert!(key[pos].is_ascii_digit(), "invalid occurrence ordinal");
                pos += 1;
            }
            i += 1;
        }
        Scoped(self, keys)
    }
}
impl Scoped {
    pub(crate) const fn apply<T>(self, op: T) -> (Text, Text, Occurrences, T) {
        let Scoped(Printed(kind, text), keys) = self;
        (kind, text, keys, op)
    }
}

pub(crate) struct PrintedInstruction(Text);
pub(crate) const fn instruction(text: Text) -> PrintedInstruction {
    assert!(!text.is_empty(), "empty instruction");
    PrintedInstruction(text)
}
impl PrintedInstruction {
    pub(crate) const fn apply<T>(self, op: T) -> (Text, T) {
        (self.0, op)
    }
    pub(crate) const fn target(self, target: Target) -> Targeted {
        Targeted(self.0, target)
    }
    pub(crate) const fn choose(self, subject: Target) -> Chosen {
        Chosen(self.0, subject)
    }
    pub(crate) const fn untargeted(self) -> Untargeted {
        Untargeted(self.0)
    }
}
pub(crate) struct Targeted(Text, Target);
pub(crate) struct Untargeted(Text);
pub(crate) struct Chosen(Text, Target);
impl Chosen {
    pub(crate) const fn apply<T>(self, op: T) -> (Text, Option<Selection<Target>>, T) {
        (self.0, Some(Selection::Choose(self.1)), op)
    }
}
pub(crate) struct CastBy<C>(Text, Target, C);
impl Targeted {
    pub(crate) const fn immediate(
        self,
        op: crate::declarations::ImmediateMagicRuleSpec,
    ) -> (Text, Target, crate::declarations::ImmediateMagicRuleSpec) {
        (self.0, self.1, op)
    }

    pub(crate) const fn apply<T>(self, op: T) -> (Text, Option<Selection<Target>>, T) {
        (self.0, Some(Selection::Target(self.1)), op)
    }
    pub(crate) const fn cast_by<C>(self, caster: C) -> CastBy<C> {
        CastBy(self.0, self.1, caster)
    }
}
impl Untargeted {
    pub(crate) const fn apply<T>(self, op: T) -> (Text, Option<Selection<Target>>, T) {
        (self.0, None, op)
    }
}
impl<C: Copy> CastBy<C> {
    pub(crate) const fn apply<T>(self, op: T) -> (Text, Target, C, T) {
        (self.0, self.1, self.2, op)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_preserve_repeated_occurrences() {
        let keys = &[("Genesis/0", "Draw."), ("Genesis/1", "Draw.")];
        let rule = minion("Draw. Draw.").clauses(keys).apply(2);
        assert_eq!(rule, ("Minion", "Draw. Draw.", keys.as_slice(), 2));
    }

    #[test]
    #[should_panic(expected = "invalid occurrence ordinal")]
    fn reject_malformed_clause() {
        site("Draw.").clauses(&[("Genesis/x", "Draw.")]);
    }

    #[test]
    #[should_panic(expected = "printed occurrence")]
    fn missing_evidence_requires_an_explicit_companion() {
        avatar("Draw.").clauses(&[]);
    }
}

/// Name-bound references are reserved for print corrections, named objects
/// and rules whose existing consumer requires a physical definition.
pub(crate) struct Named(Text);
pub(crate) const fn named(name: Text) -> Named {
    assert!(!name.is_empty(), "empty source name");
    Named(name)
}
impl Named {
    pub(crate) const fn apply<T>(self, effect: T) -> (Text, T) {
        (self.0, effect)
    }
    pub(crate) const fn when(self, printed: Text) -> Printed {
        Printed(self.0, printed)
    }
}

pub(crate) struct AtTime<S, T>(S, T);
impl Printed {
    pub(crate) const fn at<T>(self, timing: T) -> AtTime<Printed, T> {
        AtTime(self, timing)
    }
    pub(crate) const fn permission(self, property: Text) -> (Text, Text, Text) {
        (property, self.0, self.1)
    }
}
impl<T: Copy> AtTime<Printed, T> {
    pub(crate) const fn apply<A>(self, action: A) -> (Text, Text, T, A) {
        let AtTime(Printed(kind, text), timing) = self;
        (kind, text, timing, action)
    }
}
impl PrintedInstruction {
    pub(crate) const fn when<C>(self, condition: C) -> AtTime<Text, C> {
        AtTime(self.0, condition)
    }
}
impl<C: Copy> AtTime<Text, C> {
    pub(crate) const fn grant<A>(self, grant: A) -> (Text, C, A) {
        (self.0, self.1, grant)
    }
}

/// Match a whole printing. Each policy can apply to several different
/// definitions, but a definition cannot acquire conflicting policies.
pub(crate) fn exact<T: Copy>(card: &crate::Card, rules: &[(Text, Text, T)]) -> Option<T> {
    let mut hits = rules
        .iter()
        .filter(|(kind, text, _)| card.kind == *kind && card.text == *text);
    let op = hits.next()?.2;
    assert!(
        hits.next().is_none(),
        "ambiguous printed rule on {}",
        card.name
    );
    Some(op)
}
