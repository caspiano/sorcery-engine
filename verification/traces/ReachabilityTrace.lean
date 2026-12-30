import Sorcery.Reachability
open Sorcery.Reachability

def mask (p : Nat → Bool) : Nat :=
  (squares.filter p).foldl (fun bits sq => bits + 2 ^ sq) 0

def main : IO Unit := do
  for w in [false, true] do
    for a in squares do
      -- Reserve distant squares for mana sites even on an otherwise empty board.
      let localArea := reaches w (fun _ => true) a
      let neighbors := squares.filter (adjacent w a)
      for bits in List.range (2 ^ neighbors.length) do
        let blocked := neighbors.enum.filter fun (i, _) => bits.testBit i
        for pattern in [0, 1, 2] do
          let inside := fun b => a == b || (!(blocked.any fun x => x.2 == b) &&
            (adjacent w a b || pattern == 0 || b % 2 == pattern - 1))
          let region := fun b => localArea b && inside b
          let expected := mask (reaches w region a)
          if expected != mask (reaches w inside a) then
            throw (IO.userError "distant terrain changed two-step reachability")
          IO.println s!"{w} {a} {mask inside} {mask region} {expected}"
