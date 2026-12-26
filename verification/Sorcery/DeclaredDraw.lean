import Std

namespace Sorcery.DeclaredDraw

inductive Deck where
  | atlas
  | spellbook

structure Draw where
  sites : Nat
  spells : Nat
  blocked : Bool := false

def remaining (draw : Draw) : Nat := draw.sites + draw.spells

/-- One card is reserved before any nested draw trigger can open a child. -/
def takeCard (draw : Draw) (deck : Deck) (needsChild : Bool) : Option Draw :=
  if draw.blocked then none else
    match deck, draw.sites, draw.spells with
    | .atlas, sites + 1, spells => some ⟨sites, spells, needsChild⟩
    | .spellbook, sites, spells + 1 => some ⟨sites, spells, needsChild⟩
    | _, _, _ => none

def childReturned (draw : Draw) : Option Draw :=
  if draw.blocked then some { draw with blocked := false } else none

theorem blocked_refuses_card (draw : Draw) (deck : Deck) (child : Bool)
    (h : draw.blocked = true) : takeCard draw deck child = none := by
  simp [takeCard, h]

theorem take_spends_one (draw next : Draw) (deck : Deck) (child : Bool)
    (h : takeCard draw deck child = some next) :
    remaining next + 1 = remaining draw := by
  cases draw with
  | mk sites spells blocked =>
    cases blocked
    · cases deck
      · cases sites <;> simp [takeCard] at h
        subst next
        simp [remaining]
        omega
      · cases spells <;> simp [takeCard] at h
        subst next
        simp [remaining]
        omega
    · simp [takeCard] at h

theorem child_return_preserves_budget (draw next : Draw)
    (h : childReturned draw = some next) : remaining next = remaining draw := by
  unfold childReturned at h
  split at h
  · cases h
    rfl
  · contradiction

theorem child_return_is_consumed (draw next : Draw)
    (h : childReturned draw = some next) : childReturned next = none := by
  unfold childReturned at h
  split at h
  · cases h
    rfl
  · contradiction

#print axioms blocked_refuses_card
#print axioms take_spends_one
#print axioms child_return_preserves_budget
#print axioms child_return_is_consumed

/-- A continuation follows the whole ordered batch. Only the active draw
    may spend cards or wait on a child. A finished batch has no caller. -/
inductive Batch (α : Type) where
  | active (draw : Draw) (queued : List Draw) (caller : α)
  | closed

def complete {α : Type} (over : Bool) (batch : Batch α) : Batch α × Option α :=
  match batch with
  | .closed => (.closed, none)
  | .active draw queued caller =>
    if over then (.closed, none)
    else if draw.blocked || remaining draw != 0 then (batch, none)
    else match queued with
      | [] => (.closed, some caller)
      | next :: rest => (.active next rest caller, none)

theorem resume_iff {α : Type} (over : Bool) (draw : Draw) (queued : List Draw)
    (caller : α) :
    (complete over (.active draw queued caller)).2 = some caller ↔
      over = false ∧ draw.blocked = false ∧ remaining draw = 0 ∧ queued = [] := by
  cases hb : draw.blocked <;> cases over <;> cases queued <;> simp [complete, hb] <;> split <;> simp_all

theorem transfer {α : Type} (draw next : Draw) (rest : List Draw) (caller : α)
    (ready : draw.blocked = false) (empty : remaining draw = 0) :
    complete false (.active draw (next :: rest) caller) = (.active next rest caller, none) := by
  simp [complete, ready, empty]

theorem game_over_cancels {α : Type} (batch : Batch α) :
    complete true batch = (.closed, none) := by
  cases batch <;> simp [complete]

theorem resume_once {α : Type} (batch : Batch α) (caller : α) (over later : Bool)
    (h : (complete over batch).2 = some caller) :
    complete later (complete over batch).1 = (.closed, none) := by
  cases batch with
  | closed => rfl
  | active draw queued owner =>
    cases over <;> cases queued <;> simp [complete] at h ⊢ <;> split at h <;> simp_all [complete]

theorem blocked_holds_batch {α : Type} (draw : Draw) (queued : List Draw) (caller : α)
    (h : draw.blocked = true) :
    complete false (.active draw queued caller) = (.active draw queued caller, none) := by
  simp [complete, h]

theorem child_round_trip (draw : Draw) (deck : Deck) :
    (takeCard draw deck true).bind childReturned = takeCard draw deck false := by
  obtain ⟨sites, spells, blocked⟩ := draw
  cases blocked <;> cases deck <;> cases sites <;> cases spells <;> rfl

#print axioms blocked_holds_batch
#print axioms child_round_trip
#print axioms resume_iff
#print axioms transfer
#print axioms game_over_cancels
#print axioms resume_once
end Sorcery.DeclaredDraw
