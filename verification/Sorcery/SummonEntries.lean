import Std

namespace Sorcery.SummonEntries

abbrev Entrant := Nat
abbrev Child := Nat

inductive State where
  | ready (pending : List Entrant)
  | genesis (entrant : Entrant) (pending : List Entrant)
  | waitingGenesis (entrant : Entrant) (pending : List Entrant) (child : Child)
  | arrival (entrant : Entrant) (pending : List Entrant)
  | waitingArrival (pending : List Entrant) (child : Child)
  | cancelled

inductive Input where
  | next
  | finishGenesis (child : Option Child)
  | returned (child : Child)
  | arrive (presentAtDestination : Bool) (child : Option Child)
  | endGame

/-- A child abstracts an entire suspended subresolution. The event list records
only site-entry callbacks, and an illegal input makes no progress. -/
def step (state : State) (input : Input) : State × List Entrant :=
  match state, input with
  | _, .endGame => (.cancelled, [])
  | .ready (entrant :: pending), .next => (.genesis entrant pending, [])
  | .genesis entrant pending, .finishGenesis none => (.arrival entrant pending, [])
  | .genesis entrant pending, .finishGenesis (some child) =>
      (.waitingGenesis entrant pending child, [])
  | .waitingGenesis entrant pending child, .returned actual =>
      if actual = child then (.arrival entrant pending, []) else (state, [])
  | .arrival _ pending, .arrive false _ => (.ready pending, [])
  | .arrival entrant pending, .arrive true none => (.ready pending, [entrant])
  | .arrival entrant pending, .arrive true (some child) =>
      (.waitingArrival pending child, [entrant])
  | .waitingArrival pending child, .returned actual =>
      if actual = child then (.ready pending, []) else (state, [])
  | _, _ => (state, [])

/-- The active entrant retains its callback slot until its arrival is consumed. -/
def slots : State → List Entrant
  | .ready pending | .waitingArrival pending _ => pending
  | .genesis entrant pending | .waitingGenesis entrant pending _ | .arrival entrant pending =>
      entrant :: pending
  | .cancelled => []

def run (state : State) : List Input → State × List Entrant
  | [] => (state, [])
  | input :: rest =>
      let (next, arrived) := step state input
      let (last, later) := run next rest
      (last, arrived ++ later)

theorem step_preserves_callback_order (state : State) (input : Input) :
    ((step state input).2 ++ slots (step state input).1).Sublist (slots state) := by
  cases state <;> cases input <;> simp [step, slots]
  case ready.next =>
    rename_i pending
    cases pending <;> simp [slots]
  case genesis.finishGenesis =>
    rename_i child
    cases child <;> simp [slots]
  case waitingGenesis.returned => split <;> simp [slots]
  case arrival.arrive =>
    rename_i present child
    cases present <;> cases child <;> simp [slots]
  case waitingArrival.returned => split <;> simp [slots]

theorem run_preserves_callback_order (state : State) (inputs : List Input) :
    ((run state inputs).2 ++ slots (run state inputs).1).Sublist (slots state) := by
  induction inputs generalizing state with
  | nil => simp [run]
  | cons input rest ih =>
    simpa only [run, List.append_assoc] using
      ((ih (step state input).1).append_left (step state input).2).trans
        (step_preserves_callback_order state input)

/-- Distinct entrant IDs give at most one callback per entrant in every prefix. -/
theorem callbacks_at_most_once (pending : List Entrant) (inputs : List Input) (h : pending.Nodup) :
    (run (.ready pending) inputs).2.Nodup :=
  ((List.sublist_append_left _ _).trans (run_preserves_callback_order (.ready pending) inputs)).nodup h

def Input.unblocks (child : Child) : Input → Prop
  | .returned actual => actual = child
  | .endGame => True
  | _ => False

theorem pending_child_blocks (entrant : Entrant) (pending : List Entrant) (child : Child)
    (input : Input) (blocked : ¬ input.unblocks child) :
    step (.waitingGenesis entrant pending child) input = (.waitingGenesis entrant pending child, []) ∧
    step (.waitingArrival pending child) input = (.waitingArrival pending child, []) := by
  cases input <;> simp_all [Input.unblocks, step]

theorem wrong_child_cannot_resume (entrant : Entrant) (pending : List Entrant)
    (child actual : Child) (wrong : actual ≠ child) :
    step (.waitingGenesis entrant pending child) (.returned actual) =
      (.waitingGenesis entrant pending child, []) ∧
    step (.waitingArrival pending child) (.returned actual) = (.waitingArrival pending child, []) :=
  pending_child_blocks entrant pending child (.returned actual) wrong

private theorem blocked_prefix (state : State) (inputs : List Input)
    (blocked : ∀ input ∈ inputs, step state input = (state, [])) :
    run state inputs = (state, []) := by
  induction inputs with
  | nil => rfl
  | cons input rest ih =>
    simp [run, blocked input (by simp), ih (fun other h => blocked other (by simp [h]))]

theorem pending_child_blocks_prefix (entrant : Entrant) (pending : List Entrant) (child : Child)
    (inputs : List Input) (blocked : ∀ input ∈ inputs, ¬ input.unblocks child) :
    run (.waitingGenesis entrant pending child) inputs = (.waitingGenesis entrant pending child, []) ∧
    run (.waitingArrival pending child) inputs = (.waitingArrival pending child, []) :=
  ⟨blocked_prefix _ _ fun input h => (pending_child_blocks entrant pending child input (blocked input h)).1,
   blocked_prefix _ _ fun input h => (pending_child_blocks entrant pending child input (blocked input h)).2⟩

theorem matching_child_resumes_current_phase (entrant next : Entrant) (pending : List Entrant)
    (child : Child) :
    run (.waitingGenesis entrant pending child) [.returned child, .next] = (.arrival entrant pending, []) ∧
    run (.waitingArrival (next :: pending) child) [.returned child, .next] = (.genesis next pending, []) := by
  simp [run, step]

theorem absent_entrant_skips_callback (entrant : Entrant) (pending : List Entrant)
    (child : Option Child) :
    step (.arrival entrant pending) (.arrive false child) = (.ready pending, []) := rfl

theorem cancelled_is_absorbing (inputs : List Input) : run .cancelled inputs = (.cancelled, []) := by
  apply blocked_prefix
  intro input _
  cases input <;> rfl

theorem end_game_cancels_remaining_entries (state : State) (inputs : List Input) :
    run state (.endGame :: inputs) = (.cancelled, []) := by
  simp [run, step, cancelled_is_absorbing]

#print axioms run_preserves_callback_order
#print axioms callbacks_at_most_once
#print axioms pending_child_blocks_prefix
#print axioms wrong_child_cannot_resume
#print axioms matching_child_resumes_current_phase
#print axioms absent_entrant_skips_callback
#print axioms end_game_cancels_remaining_entries

end Sorcery.SummonEntries
