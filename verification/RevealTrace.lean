import Sorcery.Reveal

open Sorcery.Reveal

def books : Nat → List (List Card)
  | 0 => [[]]
  | n + 1 => [Card.minion, .magic, .artifact].bind fun c =>
      (books n).map (c :: ·)

def tag : Card → String
  | .minion => "m"
  | .magic => "z"
  | .artifact => "a"

def encode : List Card → String
  | [] => "-"
  | cs => String.join (cs.map tag)

def main : IO Unit := do
  for n in [:4] do
    for book in books n do
      for controller in [false, true] do
        for ability in [Ability.motherNature, .lilith] do
          let optional := ability == .motherNature && book.head? == some .minion
          for accept in (if optional then [false, true] else [false]) do
            let i : Input := ⟨ability, controller, accept⟩
            let r := resolve i book
            let source := if ability == .motherNature then "mother" else "lilith"
            let reply := if optional then (if accept then "yes" else "no") else "-"
            let placement := match r.placed with
              | none => "-"
              | some p => s!"{tag p.card}{p.owner.toNat}{p.controller.toNat}"
            IO.println s!"{source} {controller.toNat} {encode book} {reply} {encode (book.take 1)} {encode r.book} {placement}"
