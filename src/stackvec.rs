//! Zero-allocation inline fixed-capacity vector (`StackVec<T, N>`) for cache-local GameState cloning.

use std::mem::MaybeUninit;
use std::ops::{Deref, DerefMut};

/// A rejected write. The vector retains all of its previous contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackVecError {
    /// The complete write would exceed the fixed capacity.
    CapacityExceeded { remaining: usize, requested: usize },
    /// An insertion must be at or before the current end.
    IndexOutOfBounds { index: usize, len: usize },
}

impl std::fmt::Display for StackVecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CapacityExceeded {
                remaining,
                requested,
            } => {
                write!(
                    f,
                    "cannot write {requested} items into {remaining} remaining slots"
                )
            }
            Self::IndexOutOfBounds { index, len } => {
                write!(f, "insertion index {index} exceeds length {len}")
            }
        }
    }
}

impl std::error::Error for StackVecError {}

/// An inline vector that stores at most N elements.
pub struct StackVec<T: Copy, const N: usize> {
    len: usize,
    buf: [MaybeUninit<T>; N],
}

impl<T: Copy, const N: usize> Clone for StackVec<T, N> {
    #[inline]
    fn clone(&self) -> Self {
        let mut out = Self::new();
        out.clone_from(self);
        out
    }

    #[inline]
    fn clone_from(&mut self, source: &Self) {
        let n = source.len;
        unsafe {
            std::ptr::copy_nonoverlapping(source.buf.as_ptr(), self.buf.as_mut_ptr(), n);
        }
        self.len = n;
    }
}

impl<T: Copy + std::fmt::Debug, const N: usize> std::fmt::Debug for StackVec<T, N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl<T: Copy, const N: usize> Default for StackVec<T, N> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy, const N: usize> StackVec<T, N> {
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            len: 0,
            buf: [const { MaybeUninit::uninit() }; N],
        }
    }

    #[inline(always)]
    pub fn as_slice(&self) -> &[T] {
        unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const T, self.len) }
    }

    #[inline(always)]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { std::slice::from_raw_parts_mut(self.buf.as_mut_ptr() as *mut T, self.len) }
    }

    /// Number of additional elements that fit without exceeding capacity.
    pub const fn remaining_capacity(&self) -> usize {
        N - self.len
    }

    pub fn is_full(&self) -> bool {
        self.len == N
    }

    #[inline]
    fn check_capacity(&self, requested: usize) -> Result<(), StackVecError> {
        let remaining = self.remaining_capacity();
        if requested > remaining {
            return Err(StackVecError::CapacityExceeded {
                remaining,
                requested,
            });
        }
        Ok(())
    }

    /// Append one element, leaving the vector unchanged when full.
    #[inline]
    pub fn try_push(&mut self, val: T) -> Result<(), StackVecError> {
        self.check_capacity(1)?;
        self.buf[self.len].write(val);
        self.len += 1;
        Ok(())
    }

    /// Append one element.
    ///
    /// # Panics
    /// Panics when full. Use [Self::try_push] to handle capacity errors.
    #[track_caller]
    #[inline]
    pub fn push(&mut self, val: T) {
        self.try_push(val).expect("StackVec push failed");
    }

    #[inline(always)]
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            None
        } else {
            self.len -= 1;
            Some(unsafe { self.buf[self.len].assume_init() })
        }
    }

    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[inline]
    pub fn remove(&mut self, idx: usize) -> T {
        assert!(idx < self.len);
        let val = unsafe { self.buf[idx].assume_init() };
        let count = self.len - idx - 1;
        if count > 0 {
            unsafe {
                let p = self.buf.as_mut_ptr().add(idx);
                std::ptr::copy(p.add(1), p, count);
            }
        }
        self.len -= 1;
        val
    }

    #[inline]
    pub fn swap_remove(&mut self, idx: usize) -> T {
        assert!(idx < self.len);
        let val = unsafe { self.buf[idx].assume_init() };
        self.len -= 1;
        if idx < self.len {
            self.buf[idx] = self.buf[self.len];
        }
        val
    }

    /// Insert at any index up to and including the length. Rejected writes change nothing.
    #[inline]
    pub fn try_insert(&mut self, idx: usize, val: T) -> Result<(), StackVecError> {
        if idx > self.len {
            return Err(StackVecError::IndexOutOfBounds {
                index: idx,
                len: self.len,
            });
        }
        self.check_capacity(1)?;
        self.buf.copy_within(idx..self.len, idx + 1);
        self.buf[idx].write(val);
        self.len += 1;
        Ok(())
    }

    /// Insert one element, shifting later elements to the right.
    ///
    /// # Panics
    /// Panics when full or if the index exceeds the length. See [Self::try_insert].
    #[track_caller]
    #[inline]
    pub fn insert(&mut self, idx: usize, val: T) {
        self.try_insert(idx, val).expect("StackVec insert failed");
    }

    /// Append the entire slice or leave the vector unchanged.
    #[inline]
    pub fn try_extend_from_slice(&mut self, slice: &[T]) -> Result<(), StackVecError> {
        self.check_capacity(slice.len())?;
        for (slot, &value) in self.buf[self.len..].iter_mut().zip(slice) {
            slot.write(value);
        }
        self.len += slice.len();
        Ok(())
    }

    /// Append the entire slice.
    ///
    /// # Panics
    /// Panics before writing if the slice does not fit. See [Self::try_extend_from_slice].
    #[track_caller]
    #[inline]
    pub fn extend_from_slice(&mut self, slice: &[T]) {
        self.try_extend_from_slice(slice)
            .expect("StackVec extension failed");
    }
}

impl<T: Copy, const N: usize> Deref for StackVec<T, N> {
    type Target = [T];
    #[inline(always)]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: Copy, const N: usize> DerefMut for StackVec<T, N> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<'a, T: Copy, const N: usize> IntoIterator for &'a StackVec<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<'a, T: Copy, const N: usize> IntoIterator for &'a mut StackVec<T, N> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        self.as_mut_slice().iter_mut()
    }
}

#[cfg(feature = "ecs-replay")]
impl<T: Copy + serde::Serialize, const N: usize> serde::Serialize for StackVec<T, N> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_slice().serialize(serializer)
    }
}

#[cfg(test)]
mod tests {
    use super::{StackVec, StackVecError::*};

    #[test]
    fn rejected_writes_preserve_length_and_contents() {
        let mut items = StackVec::<u16, 3>::new();
        items.try_push(2).unwrap();
        assert_eq!(
            items.try_insert(2, 9),
            Err(IndexOutOfBounds { index: 2, len: 1 })
        );
        assert_eq!(
            items.try_extend_from_slice(&[3, 4, 5]),
            Err(CapacityExceeded {
                remaining: 2,
                requested: 3
            })
        );
        assert_eq!(items.as_slice(), &[2]);

        items.try_insert(0, 1).unwrap();
        items.try_insert(2, 3).unwrap();
        let full = Err(CapacityExceeded {
            remaining: 0,
            requested: 1,
        });
        assert_eq!(items.try_insert(0, 4), full);
        assert_eq!(items.try_push(4), full);
        items.try_extend_from_slice(&[]).unwrap();
        assert_eq!(items.as_slice(), &[1, 2, 3]);
        items.clear();
        items.try_extend_from_slice(&[4, 5, 6]).unwrap();
        assert_eq!(items.as_slice(), &[4, 5, 6]);
    }

    #[test]
    fn zero_capacity_accepts_only_empty_writes() {
        let mut items = StackVec::<u16, 0>::new();
        items.try_extend_from_slice(&[]).unwrap();
        assert!(items.try_insert(0, 1).is_err());
        assert!(items.try_push(1).is_err());
        assert!(items.is_empty());
    }

    #[test]
    fn infallible_writes_fail_loudly_before_mutating() {
        use std::panic::{AssertUnwindSafe, catch_unwind};

        let mut items = StackVec::<u16, 2>::new();
        items.push(1);
        assert!(catch_unwind(AssertUnwindSafe(|| items.extend_from_slice(&[2, 3]))).is_err());
        assert_eq!(items.as_slice(), &[1]);
        items.push(2);
        assert!(catch_unwind(AssertUnwindSafe(|| items.push(3))).is_err());
        assert!(catch_unwind(AssertUnwindSafe(|| items.insert(0, 3))).is_err());
        assert_eq!(items.as_slice(), &[1, 2]);
    }
}
