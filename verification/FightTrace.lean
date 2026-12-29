import Sorcery

/-!
Fights with one to three units against an attacker. Each line gives the target,
how many Critical Strikes each side has, the attacker and the others, and every
possible outcome: what is left of each unit, then the life each side gained.
-/
namespace Sorcery.Fight

def Fighter.spec (f : Fighter) : String :=
  s!"{f.power}/{f.health}/" ++ (if f.first then "F" else "") ++ String.join (List.replicate f.lances "L")
    ++ (if f.lethal then "X" else "") ++ (if f.ward then "W" else "") ++ (if f.heals then "H" else "")
    ++ String.join (List.replicate f.gifts "G")

def Fighter.left (f : Fighter) : String :=
  if f.health == 0 then "dead"
  else s!"{f.health}" ++ (if f.ward then "W" else "") ++ String.join (List.replicate f.lances "L")

/-- Each Avatar starts at 1 life, and healing stops at 20. -/
def gained (healed : Nat) : Nat := min healed 19

def State.show (s : State) (gone : Option Fighter) : String :=
  let units := s.attacker :: gone.toList ++ s.others
  ",".intercalate (units.map Fighter.left ++ [s!"{gained s.healed.1} {gained s.healed.2}"])

def plain (power health : Nat) : Fighter := { power, health }

def attackers : List Fighter :=
  let stats := [plain 1 1, plain 3 2, plain 5 5]
  stats.bind fun f => [f, { f with first := true }, { f with lances := 1 }, { f with lances := 2 },
    { f with lethal := true }, { f with ward := true }, { f with first := true, lethal := true, lances := 1 },
    { f with heals := true, health := f.health + 2 }, { f with heals := true, lances := 1, ward := true },
    { f with heals := true, gifts := 2 }]

def defenders : List Fighter :=
  let stats := [plain 1 1, plain 2 2, plain 5 4]
  stats.bind fun f => [f, { f with lances := 1 }, { f with lethal := true }, { f with ward := true },
    { f with lances := 2, lethal := true }, { f with heals := true, health := f.health + 2 },
    { f with heals := true, ward := true, lances := 1 }, { f with gifts := 1, lances := 1 }]

def few : List Fighter :=
  [plain 1 1, { plain 2 3 with lances := 1, power := 3 }, { plain 2 2 with lethal := true }, { plain 5 4 with ward := true }]

def pairsOf : List Fighter → List (List Fighter)
  | [] => []
  | f :: rest => (f :: rest).map (fun g => [f, g]) ++ pairsOf rest

def groups : List (List Fighter) :=
  defenders.map (fun f => [f]) ++ pairsOf defenders
    ++ few.bind fun a => few.bind fun b => few.map fun c => [a, b, c]

/-- The defending player decides whether an attacked unit stays with its defenders. -/
def outcomes (site : Bool) (s : State) : List String :=
  let stay := (fight s).map (·.show none)
  match site, s.others with
  | false, target :: rest@(_ :: _) => stay ++ (fight { s with others := rest }).map (·.show (some target))
  | _, _ => stay

end Sorcery.Fight

open Sorcery.Fight in
def main : IO Unit := do
  let out ← IO.getStdout
  for a in attackers do
    for others in groups do
      -- Three defenders multiply the splits, so those boards skip the extra Critical Strikes.
      for crit in (if others.length < 3 then [(0, 0), (1, 0), (0, 1), (2, 1)] else [(0, 0), (1, 1)]) do
        for site in [false, true] do
          let s : State := { attacker := a, others, doublings := crit }
          out.putStrLn <| (if site then "site" else "unit") ++ s!"\t{crit.1}/{crit.2}\t"
            ++ " ".intercalate ((a :: others).map Fighter.spec) ++ "\t"
            ++ "; ".intercalate ((outcomes site s).toArray.qsort (· < ·)).toList.eraseDups
