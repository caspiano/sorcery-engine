import Sorcery.Mulligan
open Sorcery.Mulligan

def main : IO Unit := do
  let stdin ← IO.getStdin
  repeat
    let line ← stdin.getLine
    if line.isEmpty then break
    let n :: a :: b :: picks := (line.trim.splitOn " ").map String.toNat!
      | throw (IO.userError "invalid opening")
    let (hand, atlas, book) := replaceCards (fun c => n == 6 && c < 3)
      (List.range n) ([7,8,9].take a) ([10,11,12].take b) picks
    IO.println s!"{hand} {atlas} {book}"
