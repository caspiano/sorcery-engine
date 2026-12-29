import Sorcery.PowerControl

open Sorcery.PowerControl

-- Counts are already filtered by source activity, allegiance, area and type.
-- The trace can only expose a view that agrees with the ordered model.
private def evaluate (prior : Bool) (base : Nat) (counts : Bool → Nat)
    (piper : Option Bool) (bonus threshold : Nat) (h : threshold = 1) :
    { v : View // consistent ⟨prior, base, fun seat => bonus * counts seat, piper⟩ v } :=
  let power := base + bonus * counts prior
  ⟨⟨if power ≤ threshold then piper.getD prior else prior, power⟩, by
    rw [unique_solution, h]
    rfl⟩

private def emitRows (bonus threshold : Nat) (h : threshold = 1) : IO Unit := do
  for prior in [false, true] do
    for piper in [none, some false, some true] do
      for left in [:3] do
        for right in [:3] do
          let counts := fun (seat : Bool) => if seat then right else left
          let v := (evaluate prior 1 counts piper bonus threshold h).val
          let source := (piper.map Bool.toNat).getD 2
          IO.println s!"{prior.toNat} {source} {left} {right} {v.controller.toNat} {v.power}"

def main (args : List String) : IO UInt32 := do
  let reject := fun (message : String) => do
    IO.eprintln message
    return (1 : UInt32)
  match args with
  | [] => emitRows 1 1 rfl
  | [bonus, threshold] =>
    let some n := bonus.toNat? | return ← reject "expected a nonnegative power bonus"
    let some limit := threshold.toNat? | return ← reject "expected a natural power threshold"
    if h : limit = 1 then emitRows n limit h
    else return ← reject "PowerControl requires a threshold of 1"
  | _ => return ← reject "usage: PowerControlTrace.lean [BONUS THRESHOLD]"
  return 0
