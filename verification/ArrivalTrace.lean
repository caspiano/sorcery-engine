import Sorcery.Arrivals

open Sorcery.Arrivals

-- Six codes per unit. Even and odd identify the controller.
-- The three pairs represent stationary, entering site 2 and entering site 3.
def expected (units : List Nat) (site owner : Nat) : String :=
  let enemy := fun (u : Nat) => u / 2 == site && u % 2 != owner
  let flags := units.map enemy
  let victim := if lone flags then units.findIdx enemy else 3
  s!"{(repeated false flags).toNat}{victim}"

def main : IO Unit := do
  for a in [:2] do
    for b in [:2] do
      for x in [:6] do
        for y in [:6] do
          for z in [:6] do
            let units := [x, y, z]
            IO.println s!"{a}{b}{x}{y}{z} {expected units 1 a}{expected units 2 b}"
