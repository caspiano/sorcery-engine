import Std

namespace Sorcery.TriggerOrder

/-- One player's ordering window. IDs stand for trigger occurrences. -/
structure State where
  remaining : List Nat
  declared : List Nat := []
  deriving Repr, DecidableEq

def choose (s : State) (id : Nat) : Option State :=
  if id ∈ s.remaining then
    some ⟨@List.erase Nat instBEqOfDecidableEq s.remaining id, s.declared ++ [id]⟩
  else none

def completeIfForced (s : State) : Bool × State :=
  match s.remaining with
  | [] => (true, s)
  | [id] => (true, ⟨[], s.declared ++ [id]⟩)
  | _ => (false, s)

def nextDeclared (s : State) : Option (Nat × State) :=
  match s.declared with
  | [] => none
  | id :: rest => some (id, { s with declared := rest })

/-- Local membership only. The caller decides when a choice is offered. -/
theorem choose_success_iff (s : State) (id : Nat) :
    (∃ t, choose s id = some t) ↔ id ∈ s.remaining := by
  by_cases h : id ∈ s.remaining <;> simp [choose, h]

theorem choose_progress {s t : State} {id : Nat} (h : choose s id = some t) :
    t.remaining.length + 1 = s.remaining.length := by
  unfold choose at h
  split at h
  · rename_i mem
    cases h
    simpa [Nat.succ_eq_add_one] using (List.perm_cons_erase mem).length_eq.symm
  · contradiction

def inventory (s : State) : List Nat := s.declared ++ s.remaining

theorem complete_idempotent (s : State) :
    completeIfForced (completeIfForced s).2 = completeIfForced s :=
  match s with
  | ⟨[], _⟩ => rfl
  | ⟨[_], _⟩ => rfl
  | ⟨_ :: _ :: _, _⟩ => rfl

theorem complete_preserves_inventory (s : State) :
    inventory (completeIfForced s).2 = inventory s :=
  match s with
  | ⟨[], _⟩ => rfl
  | ⟨[_], _⟩ => List.append_nil _
  | ⟨_ :: _ :: _, _⟩ => rfl

theorem choose_preserves_inventory {s t : State} {id : Nat}
    (h : choose s id = some t) : List.Perm (inventory s) (inventory t) := by
  unfold choose at h
  split at h
  · rename_i mem
    cases h
    simpa [inventory, List.append_assoc] using
      (List.perm_cons_erase mem).append_left s.declared
  · contradiction

theorem pop_preserves_inventory {s t : State} {id : Nat}
    (h : nextDeclared s = some (id, t)) : inventory s = id :: inventory t := by
  cases s with
  | mk remaining declared =>
    cases declared with
    | nil => simp [nextDeclared] at h
    | cons head tail =>
      cases h
      rfl

theorem complete_iff (s : State) :
    (completeIfForced s).1 = true ↔ s.remaining.length ≤ 1 :=
  match s with
  | ⟨[], _⟩ => by simp [completeIfForced]
  | ⟨[_], _⟩ => by simp [completeIfForced]
  | ⟨_ :: _ :: _, _⟩ => by simp [completeIfForced]

/-- Repeatedly pop up to the given number of declared occurrences. -/
def drain : Nat → State → List Nat × State
  | 0, s => ([], s)
  | fuel + 1, s =>
    match nextDeclared s with
    | none => ([], s)
    | some (id, t) =>
      let (ids, final) := drain fuel t
      (id :: ids, final)

theorem drain_declared (remaining declared : List Nat) :
    drain declared.length ⟨remaining, declared⟩ = (declared, ⟨remaining, []⟩) := by
  induction declared with
  | nil => rfl
  | cons id rest ih => simp [drain, nextDeclared, ih]

theorem drain_unique (s : State) (h : s.declared.Nodup) :
    (drain s.declared.length s).1.Nodup := by
  cases s
  simpa [drain_declared] using h

#print axioms drain_declared
#print axioms drain_unique
#print axioms choose_preserves_inventory
#print axioms pop_preserves_inventory
#print axioms complete_iff
#print axioms complete_idempotent
#print axioms complete_preserves_inventory
end Sorcery.TriggerOrder
