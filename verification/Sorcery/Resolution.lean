import Std

namespace Sorcery.Resolution

inductive ReturnSlot (Result : Type) where
  | empty
  | waiting (child : Nat)
  | ready (value : Result)

def publish (slot : ReturnSlot Result) (child : Nat) (value : Result) :
    Option (ReturnSlot Result) :=
  match slot with
  | .waiting expected => if expected = child then some (.ready value) else none
  | _ => none

def takeReturn (slot : ReturnSlot Result) : Option (Result × ReturnSlot Result) :=
  match slot with
  | .ready result => some (result, .empty)
  | _ => none

theorem wrong_child_refused (expected child : Nat) (value : Result) (h : expected ≠ child) :
    publish (.waiting expected) child value = none := by
  simp [publish, h]

theorem waiting_slot_cannot_resume (child : Nat) :
    takeReturn (.waiting child : ReturnSlot Result) = none := rfl

theorem return_consumed {slot next : ReturnSlot Result} {result : Result}
    (h : takeReturn slot = some (result, next)) : takeReturn next = none := by
  cases slot <;> simp [takeReturn] at h
  exact h.2.symm ▸ rfl

structure Decision (Action : Type) where
  id : Nat
  player : Fin 2
  domain : List Action

structure Input (Action : Type) where
  decision : Nat
  player : Fin 2
  action : Action

inductive Response (Action : Type) where
  | refused (unchanged : Decision Action)
  | accepted (choice : Action)

def respond [DecidableEq Action] (decision : Decision Action) (input : Input Action) :
    Response Action :=
  if input.decision = decision.id ∧ input.player = decision.player ∧ input.action ∈ decision.domain then
    .accepted input.action
  else .refused decision

theorem stale_decision_refused [DecidableEq Action] (decision : Decision Action)
    (input : Input Action) (stale : input.decision ≠ decision.id) :
    respond decision input = .refused decision := by
  simp [respond, stale]

theorem correct_domain_accepted [DecidableEq Action] (decision : Decision Action)
    (input : Input Action) :
    respond decision input = .accepted input.action ↔
      input.decision = decision.id ∧ input.player = decision.player ∧ input.action ∈ decision.domain := by
  unfold respond
  split <;> simp_all

#print axioms correct_domain_accepted
#print axioms wrong_child_refused
#print axioms waiting_slot_cannot_resume
#print axioms return_consumed
#print axioms stale_decision_refused

-- Active decisions only, in engine priority order. The dispatcher supplies
-- the head's id. A wire action can be shared by several suspended decisions.
def advance [DecidableEq Action] (pending : List (Decision Action))
    (player : Fin 2) (action : Action) : Option (List (Decision Action)) :=
  match pending with
  | [] => none
  | d :: rest =>
    match respond d ⟨d.id, player, action⟩ with
    | .accepted _ => some rest
    | .refused _ => none

theorem advance_iff [DecidableEq Action] (d : Decision Action) (rest next : List (Decision Action))
    (player : Fin 2) (action : Action) :
    advance (d :: rest) player action = some next ↔
      player = d.player ∧ action ∈ d.domain ∧ rest = next := by
  by_cases hp : player = d.player <;> by_cases ha : action ∈ d.domain <;>
    simp [advance, respond, hp, ha]

theorem suspended_owner_cannot_answer [DecidableEq Action] (d other : Decision Action)
    (rest : List (Decision Action)) (action : Action) (h : other.player ≠ d.player) :
    advance (d :: other :: rest) other.player action = none := by
  simp [advance, respond, h]

#print axioms advance_iff
#print axioms suspended_owner_cannot_answer

end Sorcery.Resolution
