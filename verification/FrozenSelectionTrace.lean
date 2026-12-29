import Sorcery.FrozenSelection

open Sorcery.FrozenSelection

-- At square 7: Army (0), soldier (1), east wall (2). The Army leaves a
-- Skeleton (3). The wall blocks the step to 8 until pushed to 12.
-- For consumed IDs a return step suffices to challenge exclusion.
private def window (used : List Nat) : String :=
  let live := (if used.contains 0 then [0, 1, 2, 3] else [0, 1, 2]).bind fun id =>
    let steps := if used.contains id then [7]
                 else if id == 2 || used.contains 2 then [2, 6, 8, 12]
                 else [2, 6, 12]
    steps.map fun sq => (id, sq)
  let pairs := offers (used.foldl consume [0, 1, 2]) live
  String.intercalate "," (pairs.map fun (id, sq) => s!"{id}:{sq}")

def main : IO Unit := do
  for first in [:3] do
    for second in [:3] do
      if first != second then
        let last := 3 - first - second
        IO.println s!"{first}{second}{last} {window []} {window [first]} {window [first, second]}"
