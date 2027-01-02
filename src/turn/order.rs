use smallvec::SmallVec;

/// RB26.10 p. 31, Triggered Abilities. Each controller orders their own
/// events at a shared Storyline point before either queue starts resolving.
pub(crate) fn storyline_order(active: u8) -> [u8; 2] {
    [1 - active, active]
}

/// Both players' declared triggers, in the order they resolve.
pub(crate) fn declared_queues<T: Copy, const INLINE: usize>(
    active: u8, [first, second]: &mut [TriggerOrder<T, INLINE>; 2],
) -> [(u8, &mut [T]); 2] {
    let mut queues = [(0, first.declared_mut()), (1, second.declared_mut())];
    if active == 0 {
        queues.reverse();
    }
    queues
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct TriggerOrder<T: Copy, const INLINE: usize> {
    remaining: SmallVec<[T; INLINE]>,
    declared: SmallVec<[T; INLINE]>,
}

impl<T: Copy, const INLINE: usize> Default for TriggerOrder<T, INLINE> {
    fn default() -> Self {
        Self {
            remaining: SmallVec::new(),
            declared: SmallVec::new(),
        }
    }
}

impl<T: Copy, const INLINE: usize> TriggerOrder<T, INLINE> {
    pub(crate) fn push(&mut self, trigger: T) {
        self.remaining.push(trigger);
    }

    /// Snapshot qualifying occurrences once, before the first ordering choice.
    /// INLINE controls storage only. Equal occurrences must survive suspension.
    pub(crate) fn capture<I>(&mut self, sources: impl IntoIterator<Item = I>, bind: impl FnMut(I) -> Option<T>) {
        self.remaining.extend(sources.into_iter().filter_map(bind));
    }

    pub(crate) fn remaining(&self) -> &[T] {
        self.remaining.as_slice()
    }

    /// Filter only choices not yet declared. Never reorder or retract a
    /// declaration the player has already made.
    pub(crate) fn retain_pending(&mut self, mut keep: impl FnMut(&T) -> bool) {
        self.remaining.retain(|event| keep(event));
    }

    pub(crate) fn complete_if_forced(&mut self) -> bool {
        if self.remaining.len() > 1 {
            return false;
        }
        if let Some(last) = self.remaining.pop() {
            self.declare(last);
        }
        true
    }

    /// Preserve the captured order when the remaining triggers are indistinguishable.
    pub(crate) fn declare_remaining(&mut self) {
        self.declared.extend(self.remaining.drain(..));
    }

    /// Declare these first, without a choice.
    pub(crate) fn declare_matching(&mut self, mut matches: impl FnMut(&T) -> bool) {
        self.declared.extend(self.remaining.iter().copied().filter(|trigger| matches(trigger)));
        self.remaining.retain(|trigger| !matches(trigger));
    }

    pub(crate) fn choose(&mut self, mut matches: impl FnMut(&T) -> bool) -> Result<(), &'static str> {
        self.choose_bound(|trigger| matches(trigger).then_some(*trigger))
    }

    pub(crate) fn choose_bound(
        &mut self,
        mut bind: impl FnMut(&T) -> Option<T>,
    ) -> Result<(), &'static str> {
        let (slot, declared) = self
            .remaining
            .iter()
            .enumerate()
            .find_map(|(slot, trigger)| bind(trigger).map(|declared| (slot, declared)))
            .ok_or("invalid turn trigger")?;
        self.remaining.remove(slot);
        self.declare(declared);
        Ok(())
    }

    fn declare(&mut self, trigger: T) {
        self.declared.push(trigger);
    }

    pub(crate) fn declared_empty(&self) -> bool {
        self.declared.is_empty()
    }

    pub(crate) fn first_declared_mut(&mut self) -> Option<&mut T> {
        self.declared.first_mut()
    }

    pub(crate) fn declared(&self) -> &[T] {
        &self.declared
    }

    /// Bind simultaneous targets without consuming the ordered events.
    pub(crate) fn declared_mut(&mut self) -> &mut [T] {
        &mut self.declared
    }

    pub(crate) fn next_declared(&mut self) -> Option<T> {
        (!self.declared.is_empty()).then(|| self.declared.remove(0))
    }
}

#[cfg(test)]
mod properties {
    use super::TriggerOrder;
    use proptest::prelude::*;

    #[derive(Clone, Debug)]
    enum Operation {
        Choose(u8),
        Complete,
        Pop,
    }

    #[test]
    fn conditional_capture_survives_spill_and_invalid_reply() {
        let mut order = TriggerOrder::<u8, 1>::default();
        order.capture([2, 1, 2, 4], |n| (n % 2 == 0).then_some(n));
        order.choose(|&n| n == 2).unwrap();
        let mut resumed = order.clone();
        assert!(resumed.choose(|&n| n == 1).is_err());
        resumed.choose(|&n| n == 4).unwrap();
        assert!(resumed.complete_if_forced());
        assert_eq!(std::iter::from_fn(|| resumed.next_declared()).collect::<Vec<_>>(), [2,4,2]);
    }

    proptest! {
        #[test]
        fn trigger_order_preserves_occurrences_and_declaration_order(
            kinds in prop::collection::vec(0u8..4, 0..=16),
            operations in prop::collection::vec(
                prop_oneof![
                    (0u8..5).prop_map(Operation::Choose),
                    Just(Operation::Complete),
                    Just(Operation::Pop),
                ],
                0..64,
            ),
        ) {
            // The kind can repeat. The original position identifies an occurrence.
            let mut remaining: Vec<_> = kinds.into_iter().enumerate().collect();
            let inventory = remaining.clone();
            let mut declared = std::collections::VecDeque::new();
            let mut emitted = Vec::new();
            let mut order = TriggerOrder::<_, 4>::default();
            for &trigger in &remaining {
                order.push(trigger);
            }

            for operation in operations {
                match operation {
                    Operation::Choose(kind) => {
                        let matching = remaining.iter().position(|&(_, k)| k == kind);
                        prop_assert_eq!(order.choose(|&(_, k)| k == kind).is_ok(), matching.is_some());
                        if let Some(index) = matching {
                            declared.push_back(remaining.remove(index));
                        }
                    }
                    Operation::Complete => {
                        let forced = remaining.len() <= 1;
                        prop_assert_eq!(order.complete_if_forced(), forced);
                        if forced {
                            declared.extend(remaining.drain(..));
                        }
                        prop_assert_eq!(order.complete_if_forced(), forced);
                    }
                    Operation::Pop => {
                        let next = order.next_declared();
                        prop_assert_eq!(next, declared.pop_front());
                        emitted.extend(next);
                    }
                }

                prop_assert_eq!(order.remaining(), remaining.as_slice());
                let mut snapshot = order.clone();
                let actual_declared: Vec<_> =
                    std::iter::from_fn(|| snapshot.next_declared()).collect();
                prop_assert!(actual_declared.iter().eq(declared.iter()));
                let mut accounted_for: Vec<_> = emitted.iter()
                    .chain(&actual_declared)
                    .chain(order.remaining())
                    .copied()
                    .collect();
                accounted_for.sort_unstable();
                prop_assert_eq!(&accounted_for, &inventory);
            }
        }
    }
}
