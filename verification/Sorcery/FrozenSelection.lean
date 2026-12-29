import Std

namespace Sorcery.FrozenSelection

/-- PushOne consumes the ID, even if the selected step then fails revalidation. -/
def consume (remaining : List Nat) (id : Nat) : List Nat :=
  remaining.filter (· != id)

/-- At a selection window, the live input gives the possible (ID, destination)
    pairs before restricting to the remaining participants. -/
def offers (remaining : List Nat) (live : List (Nat × Nat)) : List (Nat × Nat) :=
  live.filter (fun p => remaining.contains p.1)

theorem remaining_iff (frozen consumed : List Nat) (id : Nat) :
    id ∈ consumed.foldl consume frozen ↔ id ∈ frozen ∧ id ∉ consumed := by
  induction consumed generalizing frozen with
  | cons head tail ih => simp [ih, consume, and_assoc]
  | nil => simp

/-- A later window can change destinations arbitrarily. It cannot offer a
    newcomer or a consumed ID, and it retains every live step of any other ID. -/
theorem offered_iff (frozen consumed : List Nat) (live : List (Nat × Nat)) (id dest : Nat) :
    (id, dest) ∈ offers (consumed.foldl consume frozen) live ↔
      (id, dest) ∈ live ∧ id ∈ frozen ∧ id ∉ consumed := by
  simp [offers, remaining_iff]

end Sorcery.FrozenSelection
