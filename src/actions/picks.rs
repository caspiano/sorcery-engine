use std::ops::Deref;

/// Up to [Self::CAPACITY] cards in the realm, chosen together by live ID. Equal selections compare
/// equal, whatever the order they were named in.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(type = "number[]"))]
pub struct Picks([u16; Picks::CAPACITY]);

impl Picks {
    /// The most cards that one action can name.
    pub const CAPACITY: usize = 16;

    /// No card at all.
    pub const NONE: Self = Self([0; Self::CAPACITY]);

    /// Refuses a repeated ID, ID 0, which no card has, and more than [Self::CAPACITY] IDs.
    pub fn new(ids: &[u16]) -> Option<Self> {
        let mut picks = [0; Self::CAPACITY];
        let chosen = picks.get_mut(..ids.len())?;
        chosen.copy_from_slice(ids);
        chosen.sort_unstable();
        let distinct = chosen.first() != Some(&0) && chosen.windows(2).all(|pair| pair[0] != pair[1]);
        distinct.then_some(Self(picks))
    }

    /// Whether the action has no room for another card.
    pub fn is_full(&self) -> bool {
        self.len() == Self::CAPACITY
    }
}

/// The IDs in ascending order.
impl Deref for Picks {
    type Target = [u16];

    fn deref(&self) -> &[u16] {
        let len = self.0.iter().position(|&id| id == 0).unwrap_or(Self::CAPACITY);
        &self.0[..len]
    }
}

impl std::fmt::Debug for Picks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}

/// # Panics
/// Panics where [Picks::new] refuses the IDs.
impl<const N: usize> From<[u16; N]> for Picks {
    fn from(ids: [u16; N]) -> Self {
        Self::new(&ids).expect("distinct live IDs that fit in one action")
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Picks {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (**self).serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Picks {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(&Vec::deserialize(deserializer)?)
            .ok_or_else(|| serde::de::Error::custom("expected distinct live IDs that fit in one action"))
    }
}

#[cfg(test)]
mod tests {
    use super::Picks;

    #[test]
    fn a_selection_is_a_set_that_fits_in_one_action() {
        let most: Vec<u16> = (1..=16).collect();
        assert_eq!(Picks::new(&[7, 3]), Picks::new(&[3, 7]));
        assert_eq!(Picks::new(&[7, 3]).as_deref(), Some(&[3, 7][..]));
        assert!(Picks::new(&most).is_some_and(|picks| picks.is_full() && *picks == most[..]));
        assert!(Picks::new(&[]).is_some_and(|picks| picks.is_empty() && !picks.is_full()));
        for refused in [&[0][..], &[3, 3], &[0, 3], &(1..=17).collect::<Vec<_>>()] {
            assert_eq!(Picks::new(refused), None);
        }
    }
}
