import Std

namespace Sorcery.Arrivals

/-- Project a batch onto one site. A true bit means that the unit entered
    this site in this batch and was an enemy of its controller. -/
def repeated (seen : Bool) : List Bool → Bool
  | [] => false
  | x :: xs => (seen && x) || repeated (seen || x) xs

theorem repeated_iff (xs : List Bool) (seen : Bool) :
    repeated seen xs = true ↔ 2 ≤ seen.toNat + xs.count true := by
  induction xs generalizing seen with
  | cons x xs ih => cases x <;> cases seen <;> simp [repeated, ih, List.count_cons] <;> omega
  | nil => cases seen <;> decide

def lone (xs : List Bool) : Bool :=
  xs.contains true && !repeated false xs

theorem count_invariant {xs ys : List Bool} (h : xs.Perm ys) :
    repeated false xs = repeated false ys := by
  rw [Bool.eq_iff_iff, repeated_iff, repeated_iff, h.count_eq true]

private theorem present (xs : List Bool) : true ∈ xs ↔ 0 < xs.count true := by simp

theorem lone_iff (xs : List Bool) : lone xs = true ↔ xs.count true = 1 := by
  simp [lone, Bool.eq_false_iff, repeated_iff]
  rw [present]
  omega

theorem lone_invariant {xs ys : List Bool} (h : xs.Perm ys) : lone xs = lone ys := by
  rw [Bool.eq_iff_iff, lone_iff, lone_iff, h.count_eq true]

end Sorcery.Arrivals
