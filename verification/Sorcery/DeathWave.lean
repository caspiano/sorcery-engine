import Sorcery.TriggerOrder

namespace Sorcery.DeathWave

abbrev Player := Fin 2

def other (player : Player) : Player := if player = 0 then 1 else 0

/-- One simultaneous wave, with independent declaration queues. -/
structure State where
  orders : Player → TriggerOrder.State

def completeForced (s : State) : State :=
  ⟨fun p => (TriggerOrder.completeIfForced (s.orders p)).2⟩

def chooser (s : State) (active : Player) : Option Player :=
  if 1 < (s.orders (other active)).remaining.length then some (other active)
  else if 1 < (s.orders active).remaining.length then some active
  else none

def offered (s : State) (active player : Player) : List Nat :=
  if chooser s active = some player then (s.orders player).remaining else []

def respond (s : State) (active player : Player) (id : Nat) : Option State :=
  if chooser s active = some player then
    (TriggerOrder.choose (s.orders player) id).map fun order =>
      ⟨fun p => if p = player then order else s.orders p⟩
  else none

/-- Resolution waits for declarations, then checks the nonactive queue first. -/
def nextTrigger (s : State) (active : Player) : Option (Player × Nat × State) :=
  if (chooser s active).isSome then none
  else
    let pop := fun p => (TriggerOrder.nextDeclared (s.orders p)).map fun (id, order) =>
      (p, id, ⟨fun q => if q = p then order else s.orders q⟩)
    (pop (other active)).orElse fun _ => pop active

theorem nonactive_priority (s : State) (active : Player)
    (h : 1 < (s.orders (other active)).remaining.length) :
    chooser s active = some (other active) := if_pos h

theorem no_resolution_during_prompt (s : State) (active player : Player)
    (h : chooser s active = some player) : nextTrigger s active = none := by
  simp [nextTrigger, h]

theorem offered_iff_accepted (s : State) (active player : Player) (id : Nat) :
    id ∈ offered s active player ↔ ∃ t, respond s active player id = some t := by
  by_cases h : chooser s active = some player <;> simp [offered, respond, h, TriggerOrder.choose]

theorem nonactive_resolves_first (s : State) (active : Player) (id : Nat)
    (order : TriggerOrder.State) (ready : chooser s active = none)
    (pop : TriggerOrder.nextDeclared (s.orders (other active)) = some (id, order)) :
    (nextTrigger s active).map (fun (p, trigger, _) => (p, trigger)) =
      some (other active, id) := by
  simp [nextTrigger, ready, pop, Option.orElse]

#print axioms nonactive_resolves_first
#print axioms nonactive_priority
#print axioms no_resolution_during_prompt
#print axioms offered_iff_accepted

end Sorcery.DeathWave
