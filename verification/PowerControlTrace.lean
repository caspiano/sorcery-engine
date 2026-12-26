import Sorcery.PowerControl

open Sorcery.PowerControl

-- Skeleton, one optional Piper, zero to two nearby Bannermen per seat.
def main : IO Unit := do
  for prior in [false, true] do
    for piper in [none, some false, some true] do
      for left in [:3] do
        for right in [:3] do
          let v := resolve ⟨prior, 1, fun seat => if seat then right else left, piper⟩
          let source := (piper.map Bool.toNat).getD 2
          IO.println s!"{prior.toNat} {source} {left} {right} {v.controller.toNat} {v.power}"
