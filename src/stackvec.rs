//! Zero-allocation inline fixed-capacity vector (`StackVec<T, N>`) for cache-local GameState cloning.

use std::mem::MaybeUninit;
use std::ops::{Deref, DerefMut};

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

    pub(crate) const fn remaining_capacity(&self) -> usize {
        N - self.len
    }

    pub fn is_full(&self) -> bool {
        self.len == N
    }

    #[inline(always)]
    pub fn push(&mut self, val: T) {
        if self.len < N {
            self.buf[self.len].write(val);
            self.len += 1;
        }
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

    #[inline]
    pub fn insert(&mut self, idx: usize, val: T) {
        if self.len >= N {
            return;
        }
        assert!(idx <= self.len);
        let count = self.len - idx;
        if count > 0 {
            unsafe {
                let p = self.buf.as_mut_ptr().add(idx);
                std::ptr::copy(p, p.add(1), count);
            }
        }
        self.buf[idx].write(val);
        self.len += 1;
    }

    #[inline]
    pub fn extend_from_slice(&mut self, slice: &[T]) {
        let take = slice.len().min(N - self.len);
        unsafe {
            std::ptr::copy_nonoverlapping(
                slice.as_ptr(),
                self.buf.as_mut_ptr().add(self.len) as *mut T,
                take,
            );
        }
        self.len += take;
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
