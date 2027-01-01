//! Sets of rows in the realm. The realm holds any number of cards, so a set has no greatest slot.

/// The slots of some rows of one table. Valid only until a row enters, leaves or changes place.
#[derive(Clone, Debug, Default)]
pub(crate) struct Slots {
    /// The first 64 slots, which is every slot in an ordinary game.
    low: u64,
    high: Vec<u64>,
}

const BITS: usize = u64::BITS as usize;

impl Slots {
    /// The rows that `member` accepts.
    pub(crate) fn of<T>(rows: &[T], mut member: impl FnMut(&T) -> bool) -> Self {
        rows.iter().enumerate().filter(|(_, row)| member(row)).map(|(slot, _)| slot).collect()
    }

    pub(crate) fn contains(&self, slot: usize) -> bool {
        let word = if slot < BITS { Some(&self.low) } else { self.high.get(slot / BITS - 1) };
        word.is_some_and(|word| word >> (slot % BITS) & 1 != 0)
    }

    pub(crate) fn insert(&mut self, slot: usize) {
        let word = if slot < BITS {
            &mut self.low
        } else {
            let index = slot / BITS - 1;
            if index >= self.high.len() {
                self.high.resize(index + 1, 0);
            }
            &mut self.high[index]
        };
        *word |= 1 << (slot % BITS);
    }

    pub(crate) fn remove(&mut self, slot: usize) {
        let word = if slot < BITS { Some(&mut self.low) } else { self.high.get_mut(slot / BITS - 1) };
        if let Some(word) = word {
            *word &= !(1 << (slot % BITS));
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.low == 0 && self.high.iter().all(|&word| word == 0)
    }

    pub(crate) fn len(&self) -> usize {
        self.words().map(|word| word.count_ones() as usize).sum()
    }

    fn words(&self) -> impl Iterator<Item = u64> + '_ {
        std::iter::once(self.low).chain(self.high.iter().copied())
    }

    /// In ascending order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.words().enumerate().flat_map(|(index, mut word)| std::iter::from_fn(move || {
            (word != 0).then(|| {
                let bit = word.trailing_zeros() as usize;
                word &= word - 1;
                index * BITS + bit
            })
        }))
    }
}

/// Equal sets can hold a different number of empty words.
impl PartialEq for Slots {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl Eq for Slots {}

impl Extend<usize> for Slots {
    fn extend<I: IntoIterator<Item = usize>>(&mut self, slots: I) {
        slots.into_iter().for_each(|slot| self.insert(slot));
    }
}

impl FromIterator<usize> for Slots {
    fn from_iter<I: IntoIterator<Item = usize>>(slots: I) -> Self {
        let mut set = Self::default();
        set.extend(slots);
        set
    }
}

#[cfg(test)]
mod tests {
    use super::Slots;
    use std::collections::BTreeSet;

    #[test]
    fn a_set_holds_the_same_slots_on_both_sides_of_each_word() {
        let slots = [0, 1, 63, 64, 65, 127, 128, 500];
        let (mut set, mut model) = (Slots::default(), BTreeSet::new());
        for slot in slots.into_iter().rev() {
            set.insert(slot);
            set.insert(slot);
            model.insert(slot);
            assert!(set.iter().eq(model.iter().copied()));
            assert_eq!(set.len(), model.len());
        }
        assert!((0..1000).all(|slot| set.contains(slot) == model.contains(&slot)));
        for slot in slots {
            set.remove(slot);
            set.remove(slot + 1000);
            model.remove(&slot);
            assert_eq!(set, model.iter().copied().collect());
            assert_eq!(set.is_empty(), model.is_empty());
        }
    }
}
