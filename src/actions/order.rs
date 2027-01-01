//! Checked, compact orderings shared by private deck looks and public board moves.

/// Zero-based permutation of two to four slots. Each reply must also match
/// the length of the active offer. The wire representation is the exact list.
#[derive(Clone, Copy, Eq, PartialEq)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(type = "number[]"))]
pub struct SlotOrder {
    slots: [u8; 4],
    len: u8,
}

impl std::fmt::Debug for SlotOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl SlotOrder {
    /// Reject incomplete, duplicate or out-of-range indices.
    pub fn new(slots: &[u8]) -> Option<Self> {
        Self::all(slots.len())
            .iter()
            .copied()
            .find(|order| order.as_slice() == slots)
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.slots[..usize::from(self.len)]
    }

    pub(crate) fn all(len: usize) -> &'static [Self] {
        const TWO: [SlotOrder; 2] = permutations(2);
        const THREE: [SlotOrder; 6] = permutations(3);
        const FOUR: [SlotOrder; 24] = permutations(4);
        match len {
            2 => &TWO,
            3 => &THREE,
            4 => &FOUR,
            _ => &[],
        }
    }
}

// Enumerate once at compile time. Lexicographic order keeps offer indices
// stable when identical cards or immovable squares constrain the domain.
const fn permutations<const N: usize>(len: u8) -> [SlotOrder; N] {
    let mut order = SlotOrder {
        slots: [0, 1, 2, 3],
        len,
    };
    let mut table = [order; N];
    let mut index = 0;
    loop {
        table[index] = order;
        index += 1;
        let mut suffix = len as usize - 1;
        while suffix > 0 && order.slots[suffix - 1] > order.slots[suffix] {
            suffix -= 1;
        }
        if suffix == 0 {
            assert!(index == N);
            return table;
        }
        let pivot = suffix - 1;
        let mut last = len as usize - 1;
        while order.slots[last] < order.slots[pivot] {
            last -= 1;
        }
        order.slots.swap(pivot, last);
        last = len as usize - 1;
        while suffix < last {
            order.slots.swap(suffix, last);
            suffix += 1;
            last -= 1;
        }
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for SlotOrder {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(self.as_slice(), serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for SlotOrder {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let slots: smallvec::SmallVec<[u8; 4]> = serde::Deserialize::deserialize(deserializer)?;
        Self::new(&slots).ok_or_else(|| serde::de::Error::custom("invalid slot permutation"))
    }
}

#[cfg(test)]
mod tests {
    use super::SlotOrder;

    #[test]
    fn every_length_enumerates_each_permutation_once_in_offer_order() {
        for len in 2..=4 {
            let orders = SlotOrder::all(len);
            assert_eq!(orders.len(), (1..=len).product::<usize>());
            assert!(
                orders
                    .windows(2)
                    .all(|pair| pair[0].as_slice() < pair[1].as_slice())
            );
            for &order in orders {
                assert_eq!(order.as_slice().len(), len);
                assert!((0..len as u8).all(|i| order.as_slice().contains(&i)));
                assert_eq!(SlotOrder::new(order.as_slice()), Some(order));
            }
        }
        for invalid in [&[][..], &[0], &[1, 2], &[0, 0, 2], &[0, 1, 2, 3, 4]] {
            assert!(SlotOrder::new(invalid).is_none());
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn wire_rejects_padding_and_repeated_slots() {
        let order = SlotOrder::new(&[1, 0]).unwrap();
        assert_eq!(serde_json::to_string(&order).unwrap(), "[1,0]");
        assert_eq!(serde_json::from_str::<SlotOrder>("[1,0]").unwrap(), order);
        for invalid in ["[0,1,255]", "[1,1,2,3]"] {
            assert!(serde_json::from_str::<SlotOrder>(invalid).is_err());
        }
    }
}
