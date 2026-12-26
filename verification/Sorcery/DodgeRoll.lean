import Std

namespace Sorcery.DodgeRoll

inductive Stage where
  | inHand
  | choosingMove
  | settlingMove
  | vaults
  | chains
  | readyToBury
  | buried
  | cancelled

inductive Input where
  | cast
  | move
  | settleOnVaults
  | settleWithoutVaults
  | openChains
  | returnChains
  | returnVaults
  | finish
  | endGame

inductive Custody where
  | hand
  | escrow
  | cemetery
  | cancelled

def custody : Stage → Custody
  | .inHand => .hand
  | .buried => .cemetery
  | .cancelled => .cancelled
  | _ => .escrow

/-- The count records cemetery transfers. Invalid inputs make no progress. -/
def step (stage : Stage) (input : Input) : Stage × Nat :=
  match stage, input with
  | .inHand, .cast => (.choosingMove, 0)
  | .choosingMove, .move => (.settlingMove, 0)
  | .settlingMove, .settleOnVaults => (.vaults, 0)
  | .settlingMove, .settleWithoutVaults => (.readyToBury, 0)
  | .vaults, .openChains => (.chains, 0)
  | .chains, .returnChains => (.vaults, 0)
  | .vaults, .returnVaults => (.readyToBury, 0)
  | .readyToBury, .finish => (.buried, 1)
  | .choosingMove, .endGame | .settlingMove, .endGame | .vaults, .endGame | .chains, .endGame
  | .readyToBury, .endGame => (.cancelled, 0)
  | _, _ => (stage, 0)

def remainingTransfer : Stage → Nat
  | .buried => 0
  | _ => 1

def run (stage : Stage) : List Input → Stage × Nat
  | [] => (stage, 0)
  | input :: rest =>
    let moved := step stage input
    let restResult := run moved.1 rest
    (restResult.1, moved.2 + restResult.2)

theorem step_preserves_transfer_budget (stage : Stage) (input : Input) :
    (step stage input).2 + remainingTransfer (step stage input).1 = remainingTransfer stage := by
  cases stage <;> cases input <;> rfl

theorem children_hold_escrow :
    custody .settlingMove = .escrow ∧ custody .vaults = .escrow ∧ custody .chains = .escrow :=
  ⟨rfl, rfl, rfl⟩

theorem pending_move_cannot_finish :
    step .settlingMove .finish = (.settlingMove, 0) := rfl

theorem vaults_cannot_return_while_chains_waits :
    step .chains .returnVaults = (.chains, 0) := rfl

theorem return_consumes_vaults_move :
    let ready := (step .vaults .returnVaults).1
    step ready .settleOnVaults = (ready, 0) ∧ step ready .returnVaults = (ready, 0) :=
  ⟨rfl, rfl⟩

theorem run_preserves_transfer_budget (stage : Stage) (inputs : List Input) :
    (run stage inputs).2 + remainingTransfer (run stage inputs).1 = remainingTransfer stage := by
  induction inputs generalizing stage with
  | nil => simp [run]
  | cons input rest ih => simp [run, Nat.add_assoc, ih, step_preserves_transfer_budget]

#print axioms step_preserves_transfer_budget
#print axioms children_hold_escrow
#print axioms pending_move_cannot_finish
#print axioms vaults_cannot_return_while_chains_waits
#print axioms return_consumes_vaults_move
#print axioms run_preserves_transfer_budget

end Sorcery.DodgeRoll
