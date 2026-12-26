import Sorcery.PowerControl

open Sorcery.PowerControl

-- Slots 0..2 are Pipers in entry order, then one Bannerman per seat.
def main : IO Unit := do
  for owner in [false, true] do
    for seats in [:8] do
      let mut row := s!"{owner.toNat} {seats}"
      for live in [:32] do
        let sources := ([2, 1, 0].filter (live.testBit ·)).map (seats.testBit ·)
        let bonus := fun (seat : Bool) => (live.testBit (3 + seat.toNat)).toNat
        let v := withSources ⟨owner, 1, bonus, none⟩ sources
        row := row ++ s!" {v.controller.toNat} {v.power}"
      IO.println row
