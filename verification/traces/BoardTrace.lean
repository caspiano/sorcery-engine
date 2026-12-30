import Sorcery.Board

/-! Read `codegen --board-rules`, an empty line, and one board on each line.
Print the controller, silence and power of every unit. A board is a list of
events in order of time: `u/OWNER/SQUARE/CARD` enters a unit, and
`g/UNIT/PLAYER` gives the unit from event UNIT to a player. -/

open Sorcery.Board

private def number (s : String) : Except String Nat :=
  s.toNat?.elim (.error s!"invalid number {s}") .ok

private def listed (s : String) : List String := (s.splitOn "+").filter (· != "")

private def parseRule (s : String) : Except String Rule := do
  let [effect, amount, area, flags, types] := s.splitOn ":" | throw s!"invalid rule {s}"
  let area ← match area with
    | "Realm" => pure Area.realm
    | "Nearby" => pure Area.nearby
    | "OuterRowSites" => pure Area.outerRows
    | _ => throw s!"unknown area {area}"
  -- Lean reads "-" as the number 0, so test for it first.
  let amount ← if amount == "-" then pure none else
    amount.toInt?.elim (throw s!"invalid amount {s}") (pure ∘ some)
  let effect ← match effect, amount with
    | "silence", none => pure Effect.silence
    | "control", limit => pure (Effect.control limit)
    | "power", some n => pure (Effect.power n)
    | _, _ => throw s!"unknown effect {s}"
  let has := (listed flags).contains
  return ⟨effect, ⟨area, has "allied", has "other", has "minions", listed types⟩⟩

private def parseCard (line : String) : Except String Card := do
  let [name, kind, attack, defence, own, types, rules] := line.splitOn "\t" | throw s!"invalid card {line}"
  let rules ← ((rules.splitOn " ").filter (· != "")).mapM parseRule
  return ⟨name, kind == "Avatar", ← number attack, ← number defence, listed types, own == "ability", rules⟩

private def parseBoard (cards : Array Card) (line : String) : Except String Board := do
  let mut units := []
  let mut gifts := []
  for (time, event) in (line.splitOn " ").enum do
    match event.splitOn "/" with
    | ["u", owner, sq, card] =>
      let sq ← number sq
      let some card := cards[← number card]? | throw s!"unknown card {card}"
      units := ⟨time, owner == "1", sq % 5, sq / 5, card⟩ :: units
    | ["g", unit, player] => gifts := ⟨time, ← number unit, player == "1"⟩ :: gifts
    | _ => throw s!"invalid event {event}"
  return ⟨units.reverse, gifts.reverse⟩

private def show_ (v : View) : String :=
  s!"{v.controller.toNat}/{v.silenced.toNat}/{v.attack}/{v.defence}"

def main : IO UInt32 := do
  let input ← IO.getStdin
  let read := do return (← input.getLine).dropRightWhile (· == '\n')
  let mut cards := #[]
  let mut line ← read
  while line != "" do
    cards := cards.push (← IO.ofExcept (parseCard line))
    line ← read
  line ← read
  while line != "" do
    let board ← IO.ofExcept (parseBoard cards line)
    IO.println (" ".intercalate ((view board).map show_))
    line ← read
  return 0
