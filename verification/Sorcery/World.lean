import Std

namespace Sorcery.World

/-- Ordered live rows and the next never-issued ID. Zero represents exhaustion. -/
structure World (Row : Type) where
  rows : List (Nat × Row)
  next : Nat

def lookup (w : World Row) (id : Nat) : Option Row :=
  (w.rows.find? (fun row => row.1 == id)).map Prod.snd

def valid (w : World Row) : Prop :=
  (w.rows.map Prod.fst).Nodup ∧ w.next ≤ 65535 ∧
    ∀ pair ∈ w.rows, 0 < pair.1 ∧ pair.1 ≤ 65535 ∧ (w.next ≠ 0 → pair.1 < w.next)

def spawn (w : World Row) (row : Row) : Option (World Row × Nat) :=
  if w.next = 0 ∨ 65535 < w.next then none
  else some (⟨w.rows ++ [(w.next, row)], if w.next = 65535 then 0 else w.next + 1⟩, w.next)

theorem lookup_append_other (rows : List (Nat × Row)) (next id : Nat) (row : Row)
    (different : next ≠ id) :
    lookup ⟨rows ++ [(next, row)], 0⟩ id = lookup ⟨rows, 0⟩ id := by
  simp [lookup, List.find?_append, different, Option.orElse]

theorem spawn_preserves_other_lookup (w t : World Row) (row : Row) (i j : Nat)
    (created : spawn w row = some (t, i)) (different : j ≠ i) :
    lookup t j = lookup w j := by
  unfold spawn at created
  split at created
  · contradiction
  · cases created
    exact lookup_append_other w.rows w.next j row (Ne.symm different)

theorem exhausted_spawn (w : World Row) (row : Row) (h : w.next = 0) : spawn w row = none := by
  simp [spawn, h]

theorem spawn_lookup (w t : World Row) (row : Row) (id : Nat)
    (invariant : valid w) (created : spawn w row = some (t, id)) :
    lookup t id = some row := by
  unfold spawn at created
  split at created
  · contradiction
  · rename_i available
    cases created
    have fresh : w.rows.find? (fun pair => pair.1 == w.next) = none :=
      List.find?_eq_none.mpr fun pair member equal =>
        (Nat.ne_of_lt ((invariant.2.2 pair member).2.2 fun zero => available (Or.inl zero)))
          ((beq_iff_eq pair.1 w.next).mp equal)
    simp [lookup, fresh]

theorem spawn_valid (w t : World Row) (row : Row) (id : Nat)
    (invariant : valid w) (created : spawn w row = some (t, id)) :
    valid t := by
  unfold spawn at created
  split at created
  · contradiction
  · rename_i available
    cases created
    have notZero : w.next ≠ 0 := fun zero => available (Or.inl zero)
    have bounded : w.next ≤ 65535 := invariant.2.1
    have ordered : ∀ pair ∈ w.rows, pair.1 < w.next :=
      fun pair member => (invariant.2.2 pair member).2.2 notZero
    refine ⟨?_, ?_, ?_⟩
    · simp only [List.map_append, List.map_cons, List.map_nil, List.Nodup, List.pairwise_append]
      refine ⟨invariant.1, by simp, ?_⟩
      intro earlier member later laterMember
      obtain ⟨pair, pairMember, rfl⟩ := List.mem_map.mp member
      simp at laterMember
      subst later
      exact Nat.ne_of_lt (ordered pair pairMember)
    · split <;> dsimp <;> omega
    · intro pair member
      simp only [List.mem_append, List.mem_singleton] at member
      rcases member with earlier | rfl
      · have bounds := invariant.2.2 pair earlier
        have lt := ordered pair earlier
        refine ⟨bounds.1, bounds.2.1, ?_⟩
        split <;> dsimp <;> omega
      · refine ⟨by omega, bounded, ?_⟩
        split <;> dsimp <;> omega

/-- For an original order of `before ++ removed :: middle ++ [last]`,
the last live row fills the vacated slot. The allocation cursor is unchanged. -/
def swapRemoveBeforeLast (before middle : List (Nat × Row)) (last : Nat × Row)
    (next : Nat) : World Row :=
  ⟨before ++ last :: middle, next⟩

theorem swap_remove_preserves_other_membership
    (before middle : List (Nat × Row)) (removed last kept : Nat × Row) (next : Nat)
    (unrelated : kept.1 ≠ removed.1) :
    kept ∈ (swapRemoveBeforeLast before middle last next).rows ↔
      kept ∈ before ++ removed :: (middle ++ [last]) := by
  have different : kept ≠ removed := fun same => unrelated (congrArg Prod.fst same)
  simp [swapRemoveBeforeLast, different, or_comm]

theorem swap_remove_preserves_cursor
    (before middle : List (Nat × Row)) (last : Nat × Row) (next : Nat) :
    (swapRemoveBeforeLast before middle last next).next = next := rfl

theorem swap_remove_clears_identity
    (before middle : List (Nat × Row)) (removed last : Nat × Row) (next : Nat)
    (unique : ((before ++ removed :: (middle ++ [last])).map Prod.fst).Nodup) :
    lookup (swapRemoveBeforeLast before middle last next) removed.1 = none := by
  have reordered := (List.perm_middle (a := removed) (l₁ := before)
    (l₂ := middle ++ [last])).map Prod.fst
  have fresh : removed.1 ∉ (before ++ (middle ++ [last])).map Prod.fst :=
    (List.nodup_cons.mp (reordered.nodup_iff.mp unique)).1
  have noKey : removed.1 ∉ (before ++ last :: middle).map Prod.fst := by
    simpa [List.map_append, List.mem_append, or_assoc, or_left_comm, or_comm] using fresh
  have notFound : (before ++ last :: middle).find? (fun row => row.1 == removed.1) = none :=
    List.find?_eq_none.mpr fun row member same =>
      noKey (List.mem_map.mpr ⟨row, member, (beq_iff_eq row.1 removed.1).mp same⟩)
  simp [lookup, swapRemoveBeforeLast, notFound]

#print axioms spawn_valid
#print axioms spawn_lookup
#print axioms spawn_preserves_other_lookup
#print axioms exhausted_spawn
#print axioms swap_remove_preserves_other_membership
#print axioms swap_remove_preserves_cursor
#print axioms swap_remove_clears_identity

end Sorcery.World
