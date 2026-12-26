import Std

namespace Sorcery.Projectile

structure Volley where
  remaining : Nat
  spent : Nat := 0
  blocked : Bool := false

def start (shots : Nat) : Volley :=
  { remaining := shots }

def spend (volley : Volley) (opensChild : Bool) : Option Volley :=
  if volley.blocked then none else
    match volley.remaining with
    | 0 => none
    | n + 1 => some ⟨n, volley.spent + 1, opensChild⟩

def childReturned (volley : Volley) : Option Volley :=
  if volley.blocked then some { volley with blocked := false } else none

def finish (volley : Volley) : Option Nat :=
  if volley.blocked || volley.remaining != 0 then none else some volley.spent

def budget (volley : Volley) : Nat :=
  volley.spent + volley.remaining

theorem initial_budget (shots : Nat) : budget (start shots) = shots := by
  simp [budget, start]

theorem spend_preserves_budget {volley next : Volley} {opensChild : Bool}
    (spent : spend volley opensChild = some next) : budget next = budget volley := by
  cases volley with
  | mk remaining consumed blocked =>
    cases blocked <;> cases remaining <;> simp [spend] at spent
    simp [budget, ← spent, Nat.add_assoc, Nat.add_comm, Nat.add_left_comm]

theorem waiting_cannot_spend (volley : Volley) (child : Bool)
    (waiting : volley.blocked = true) : spend volley child = none := by
  simp [spend, waiting]

theorem child_return_does_not_spend {volley next : Volley}
    (returned : childReturned volley = some next) :
    next.remaining = volley.remaining ∧ next.spent = volley.spent := by
  simp [childReturned] at returned
  simp [← returned.2]

theorem finish_requires_zero {volley : Volley} {count : Nat}
    (completed : finish volley = some count) : volley.remaining = 0 := by
  by_cases zero : volley.remaining = 0
  · exact zero
  · simp [finish, zero] at completed

theorem waiting_cannot_finish (volley : Volley)
    (waiting : volley.blocked = true) : finish volley = none := by
  simp [finish, waiting]

inductive Prefix (shots : Nat) : Volley → Prop where
  | initial : Prefix shots (start shots)
  | shot {before after : Volley} (prefixValid : Prefix shots before)
      (opensChild : Bool) (fired : spend before opensChild = some after) :
      Prefix shots after
  | child {before after : Volley} (prefixValid : Prefix shots before)
      (returned : childReturned before = some after) : Prefix shots after

theorem prefix_preserves_budget {shots : Nat} {volley : Volley}
    (valid : Prefix shots volley) : budget volley = shots := by
  induction valid with
  | initial => exact initial_budget shots
  | shot _ _ fired ih => exact (spend_preserves_budget fired).trans ih
  | child _ returned ih =>
    have equal := child_return_does_not_spend returned
    simpa [budget, equal.1, equal.2] using ih

#print axioms spend_preserves_budget
#print axioms waiting_cannot_spend
#print axioms child_return_does_not_spend
#print axioms finish_requires_zero
#print axioms waiting_cannot_finish
#print axioms prefix_preserves_budget

end Sorcery.Projectile
