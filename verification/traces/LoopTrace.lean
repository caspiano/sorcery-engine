import Sorcery

/-!
Chains of triggers, one board a line: the cards, the board, `|`, and every way that the chain ends.

- `idol idols chains minions minions|cards drawn by each,minions still untapped`. Minions are `a` (1 power)
  or `b` (2 power), in capitals when a False Idol is nearby. Player 0 draws first.
- `queens queens hands|hands`. Player 0 draws first.
- `cemetery squares places|fewest pushes,moments`. Four squares in a block, with a Cemetery at 0 where
  the last Undead has just entered.
- `boys life|fewest attacks,moments`. Undead with `i` are in ice.
-/
namespace Sorcery.Loops

def sorted (l : List String) : List String := (l.toArray.qsort (· < ·)).toList.eraseDups

def digits (l : List Nat) : String := String.join (l.map toString)

partial def ends {σ ε : Type} (rules : Rules σ ε) (a : Moment σ ε) : List σ :=
  if a.2.isEmpty then [a.1] else (next rules a).bind (ends rules)

/-- The fewest choices that end the chain, and how many moments the choices can lead to. -/
partial def explore {σ ε : Type} (rules : Rules σ ε) (over : Moment σ ε → Bool) (key : Moment σ ε → String)
    (start : Moment σ ε) : String := Id.run do
  let mut frontier := [start]
  let mut seen := [key start]
  let mut fewest := "never"
  let mut depth := 0
  while !frontier.isEmpty do
    if fewest == "never" && frontier.any over then fewest := toString depth
    let mut later := []
    for a in frontier do
      if !over a then
        for b in next rules a do
          if !seen.contains (key b) then
            seen := key b :: seen
            later := b :: later
    frontier := later
    depth := depth + 1
  return s!"{fewest},{seen.length}"

def sequences {α : Type} (items : List α) : Nat → List (List α)
  | 0 => [[]]
  | n + 1 => [] :: items.bind fun x => (sequences items n).map (x :: ·)

def kinds : List (Char × Nat × Bool) := [('a', 1, false), ('b', 2, false), ('A', 1, true), ('B', 2, true)]

def name (l : List (Char × Nat × Bool)) : String := "-" ++ String.mk (l.map (·.1))

def idolCases : List String := Id.run do
  let mut lines := []
  for idols in List.range 3 do for chains in [1, 2] do for mine in sequences kinds 2 do for theirs in sequences kinds 2 do
    let minions := (mine.map (false, ·) ++ theirs.map (true, ·)).enum.map fun (id, owner, _, power, near) =>
      (⟨id, owner, power, near⟩ : Minion)
    let results := (ends (drawRules idols chains) (⟨minions, fun _ => 0⟩, [.draw false])).map fun t =>
      s!"{t.drawn false} {t.drawn true} {digits (t.untapped.map (·.id))}"
    lines := s!"idol {idols} {chains} {name mine} {name theirs}|{",".intercalate (sorted results)}" :: lines
  return lines.reverse

def queenCases : List String := Id.run do
  let mut lines := []
  for q0 in List.range 3 do for q1 in List.range 3 do for h0 in List.range 4 do for h1 in List.range 4 do
    let start : Hands := ⟨fun p => if p then h1 else h0 + 1⟩
    let results := (ends (queenRules fun p => if p then q1 else q0) (start, List.replicate q1 true)).map fun h =>
      s!"{h.size false} {h.size true}"
    lines := s!"queens {q0} {q1} {h0} {h1}|{",".intercalate (sorted results)}" :: lines
  return lines.reverse

/-- Two rows of two squares. -/
def beside : Nat → List Nat
  | 0 => [1, 2] | 1 => [0, 3] | 2 => [0, 3] | _ => [1, 2]

def cemeteryCases : List String := Id.run do
  let mut lines := []
  for a in ['.', 'v', 'c'] do for b in ['.', 'v', 'c'] do for c in ['.', 'v', 'c'] do
    let squares := ['c', a, b, c]
    let kind := fun sq => squares.getD sq '.'
    let ground : Ground := ⟨fun sq => kind sq == 'c', fun sq => (beside sq).filter (kind · != '.')⟩
    let offered := fun (m : Moment Places (Nat × Nat)) => match m.2 with
      | [] => []
      | (sq, entrant) :: _ => sorted ((pushes ground m.1 sq entrant).map fun (id, to) => s!"{id}{to}")
    let key := fun (m : Moment Places (Nat × Nat)) => digits (m.1.map (·.2)) ++ ":" ++ ",".intercalate (offered m)
    let sites := (List.range 4).filter (kind · != '.')
    for first in sites do for second in sites do
      let start : Moment Places (Nat × Nat) := ([(0, first), (1, second), (2, 0)], [(0, 2)])
      let result := explore (pushRules ground) (fun m => (offered m).isEmpty) key start
      lines := s!"cemetery {String.mk squares} {first}{second}0|{result}" :: lines
  return lines.reverse

/-- Near the Mask, the Boys' 3 power does 6 damage. -/
def boysCases : List String :=
  ((sequences [(1, 6), (7, 6), (1, 0)] 3).filter (!·.isEmpty)).map fun undead =>
    let start : List Undead := undead.map fun (life, taken) => ⟨life, taken⟩
    let text := " ".intercalate (undead.map fun (life, taken) => s!"{life}{if taken == 0 then "i" else ""}")
    let key := fun (m : Moment (List Undead) Unit) => " ".intercalate (m.1.map fun u => s!"{u.life}/{u.taken}")
    s!"boys {text}|{explore attackRules (·.2.isEmpty) key (start, [()])}"

end Sorcery.Loops

open Sorcery.Loops in
def main : IO Unit := do
  for line in idolCases ++ queenCases ++ cemeteryCases ++ boysCases do IO.println line
