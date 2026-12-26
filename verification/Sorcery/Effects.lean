import Sorcery.Resolution

namespace Sorcery.Effects

inductive Instruction (Operation : Type) where
  | apply (operation : Operation)
  | ret

structure Frame (Operation : Type) where
  code : List (Instruction Operation)
  pc : Nat
  waiting : Bool

/-- Reserve the instruction and its next cursor before entering settlement.
The returned operation is the single effect to commit at this step. -/
def takeInstruction (frame : Frame Operation) (opensChild : Bool) :
    Option (Operation × Frame Operation) :=
  if frame.waiting then none else
    match frame.code[frame.pc]? with
    | some (.apply operation) =>
        some (operation, { frame with pc := frame.pc + 1, waiting := opensChild })
    | _ => none

/-- The settlement owner invokes this once when it has completed. A terminal
child discards the caller without returning a ready frame. -/
def childReturned (frame : Frame Operation) (terminal : Bool) : Option (Frame Operation) :=
  if frame.waiting && !terminal then some { frame with waiting := false } else none

theorem next_instruction_after_child {frame waiting ready : Frame Operation}
    {previous next : Operation}
    (took : takeInstruction frame true = some (previous, waiting))
    (returned : childReturned waiting false = some ready)
    (nextAt : frame.code[frame.pc + 1]? = some (.apply next)) :
    takeInstruction ready false =
      some (next, { frame with pc := frame.pc + 2, waiting := false }) := by
  simp only [takeInstruction, childReturned] at *
  split at took <;> simp_all
  split at took <;> simp_all
  rw [← returned.2, ← took.2]
  simp [nextAt]

theorem waiting_frame_cannot_apply (frame : Frame Operation) (opensChild : Bool)
    (blocked : frame.waiting = true) :
    takeInstruction frame opensChild = none := by
  simp [takeInstruction, blocked]

theorem child_returns_once {frame ready : Frame Operation}
    (returned : childReturned frame false = some ready) :
    childReturned ready false = none := by
  simp [childReturned] at returned
  simp [← returned.2, childReturned]

theorem terminal_child_discards_caller (frame : Frame Operation) :
    childReturned frame true = none := by
  simp [childReturned]

structure WaitingChoice (Action : Type) where
  nextPc : Nat
  decision : Resolution.Decision Action

inductive ChoiceState (Action : Type) where
  | waiting (prompt : WaitingChoice Action)
  | bound (nextPc : Nat) (choice : Action)

/-- Accepting a choice consumes the prompt and binds the value at the
continuation's saved cursor. A refusal returns no replacement state. -/
def answerChoice [DecidableEq Action] (state : ChoiceState Action)
    (input : Resolution.Input Action) : Option (ChoiceState Action) :=
  match state with
  | .bound .. => none
  | .waiting prompt =>
    match Resolution.respond prompt.decision input with
    | .refused _ => none
    | .accepted choice => some (.bound prompt.nextPc choice)

theorem accepted_choice_preserves_saved_cursor [DecidableEq Action]
    (prompt : WaitingChoice Action) (input : Resolution.Input Action)
    (accepted : Resolution.respond prompt.decision input = .accepted input.action) :
    answerChoice (.waiting prompt) input = some (.bound prompt.nextPc input.action) := by
  simp [answerChoice, accepted]

theorem bound_choice_cannot_be_answered [DecidableEq Action] (pc : Nat)
    (selected : Action) (input : Resolution.Input Action) :
    answerChoice (.bound pc selected) input = none := rfl

theorem wrong_player_cannot_bind_choice [DecidableEq Action] (prompt : WaitingChoice Action)
    (input : Resolution.Input Action) (wrong : input.player ≠ prompt.decision.player) :
    answerChoice (.waiting prompt) input = none := by
  simp [answerChoice, Resolution.respond, wrong]

#print axioms next_instruction_after_child
#print axioms waiting_frame_cannot_apply
#print axioms child_returns_once
#print axioms terminal_child_discards_caller
#print axioms accepted_choice_preserves_saved_cursor
#print axioms bound_choice_cannot_be_answered
#print axioms wrong_player_cannot_bind_choice

end Sorcery.Effects
