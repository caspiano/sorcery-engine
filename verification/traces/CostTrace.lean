import Sorcery

/-!
Prices on boards that combine every kind of cost change. A `minion` line gives
the spell, the plain sites, how many Maddening Bells are near the caster and
far away, and flags: C an enemy Court of Equity, M a spent Mix Terra, P a
Philosopher's Stone. Then the price at each site where it may be cast.
A `chain` line gives Chain Lightning's bells, flags and extra targets.
-/
namespace Sorcery.Cost

structure Spell where
  name : String
  cost : Nat
  need : Affinity
  earth : Bool
  rarity : String
  dragon : Bool := false
  knight : Bool := false

def spells : List Spell := [
  ⟨"Eltham Townsfolk", 1, { earth := 1 }, true, "Ordinary", false, false⟩,
  ⟨"Amazon Warriors", 5, { earth := 1 }, true, "Ordinary", false, false⟩,
  ⟨"Autumn Unicorn", 3, { earth := 2 }, true, "Exceptional", false, false⟩,
  ⟨"Wyvern", 6, { earth := 2 }, true, "Exceptional", true, false⟩,
  ⟨"East-West Dragon", 5, { air := 2 }, false, "Elite", true, false⟩,
  ⟨"Master Tracker", 2, { earth := 1 }, true, "Elite", false, false⟩,
  ⟨"Sir Gaheris", 4, { fire := 1, water := 2 }, false, "Unique", false, true⟩]

def near (a b : Nat) : Bool :=
  let d := fun (x y : Nat) => (x - y) + (y - x)
  d (a % 5) (b % 5) ≤ 1 && d (a / 5) (b / 5) ≤ 1

/-- The caster's own sites whose text changes a price. -/
def special : List (Nat × String) :=
  [(0, "Dragonlord's Lair"), (4, "Camelot"), (10, "Hamlet"), (14, "Town"), (15, "Major City"), (12, "Tournament Grounds")]

def supplies : List (List String) :=
  [[], ["Valley"], ["Valley", "Valley"], ["Spire", "Spire"], ["Wasteland", "Stream", "Stream"],
    ["Valley", "Spire", "Wasteland", "Stream"]]

/-- Two of these are near Camelot, the others are not. -/
def places : List Nat := [3, 1, 8, 6]

def affinity (sites : List String) : Affinity :=
  let count := fun (name : String) => (sites.filter (· == name)).length
  { air := count "Spire", earth := count "Valley", fire := count "Wasteland", water := count "Stream" }

structure Board where
  supply : List String
  bells : Nat
  far : Nat
  court : Bool
  mix : Bool
  stone : Bool

def Board.flags (b : Board) : String :=
  (if b.court then "C" else "") ++ (if b.mix then "M" else "") ++ (if b.stone then "P" else "")

def quote (b : Board) (s : Spell) (sq : Nat) (site : String) : Option Nat :=
  let mixed := b.mix && s.earth
  let changes : List Change :=
    [.more (2 * b.bells), .less (if mixed then 3 else 0), .less (if b.stone then 1 else 0),
      .more (if b.court then (match s.rarity with | "Elite" => 1 | "Unique" => 2 | _ => 0) else 0),
      .less (if site == "Dragonlord's Lair" && s.dragon then 1 else 0),
      .less (if near sq 4 && s.rarity == "Unique" then 1 else 0),
      .less (match site with
        | "Hamlet" => if s.rarity == "Ordinary" then 1 else 0
        | "Town" => if s.rarity == "Exceptional" then 1 else 0
        | "Major City" => if s.rarity == "Elite" then 1 else 0
        | _ => 0)]
  let waived := mixed || (site == "Dragonlord's Lair" && s.dragon) || (site == "Tournament Grounds" && s.knight)
  if waived || (affinity b.supply).meets s.need then some (price s.cost changes) else none

def Board.quotes (b : Board) (s : Spell) : String :=
  let sites := special ++ places.zip b.supply
  " ".intercalate <| sites.filterMap fun (sq, site) => (quote b s sq site).map fun p => s!"{sq}:{p}"

end Sorcery.Cost

open Sorcery.Cost in
def main : IO Unit := do
  let out ← IO.getStdout
  let both := [false, true]
  for supply in supplies do
    for (bells, far) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1)] do
      for court in both do
        for mix in both do
          for stone in both do
            let b : Board := { supply, bells, far, court, mix, stone }
            for s in spells do
              out.putStrLn s!"minion\t{s.name}\t{" ".intercalate supply}\t{bells} {far}\t{b.flags}\t{b.quotes s}"
  for bells in [0, 1] do
    for mix in both do
      for stone in both do
        for extra in [0, 1, 2] do
          let flags := (if mix then "M" else "") ++ (if stone then "P" else "")
          let changes := [.more (2 * bells), .more (2 * extra), .less (if mix then 3 else 0), .less (if stone then 1 else 0)]
          out.putStrLn s!"chain\tChain Lightning\t\t{bells} 0\t{flags}\t{extra}:{price 2 changes}"
