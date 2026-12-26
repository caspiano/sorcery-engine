import Sorcery.DeclaredDraw

open Sorcery.DeclaredDraw

def splitFor (cards : List Deck) : Draw :=
  let sites := (cards.filter fun d => match d with | .atlas => true | .spellbook => false).length
  ⟨sites, cards.length - sites, false⟩

-- Each step records the offered decks, then whether the draw continues (d),
-- the batch passes to the next declaration (n), resumes (r), or cancels (x).
def trace (cards : List Deck) (stop : Nat) (interrupt : Bool) : IO String := do
  let mut batch : Batch Unit := .active (splitFor (cards.take 3)) [splitFor (cards.drop 3)] ()
  let mut out := ""
  for (i, deck) in cards.enum do
    let .active draw queued caller := batch | throw (IO.userError "closed batch")
    let options := (if (takeCard draw .atlas false).isSome then 1 else 0) +
      (if (takeCard draw .spellbook false).isSome then 2 else 0)
    let some reserved := takeCard draw deck (interrupt && i != stop)
      | throw (IO.userError "invalid draw")
    let next ← if reserved.blocked then do
        let (.active waiting _ _, none) := complete false (.active reserved queued caller)
          | throw (IO.userError "advanced during Chains")
        if (takeCard waiting .atlas false).isSome || (takeCard waiting .spellbook false).isSome then
          throw (IO.userError "draw offered during Chains")
        let some returned := childReturned waiting | throw (IO.userError "lost child")
        pure returned
      else pure reserved
    let (after, resumed) := complete (i == stop) (.active next queued caller)
    let event := match after with
      | .closed => if resumed.isSome then "r" else "x"
      | .active .. => if remaining next == 0 then "n" else "d"
    out := out ++ toString options ++ event
    batch := after
    if i == stop then break
  return out

def main : IO Unit := do
  for bits in List.range 64 do
    let cards : List Deck := (List.range 6).map fun i =>
      if bits.testBit i then .atlas else .spellbook
    let codes := cards.map fun d => match d with | .atlas => 'A' | .spellbook => 'S'
    let traces ← (List.range 7).mapM fun stop => do
      let direct ← trace cards stop false
      let interrupted ← trace cards stop true
      if direct != interrupted then throw (IO.userError "child changed parent trace")
      pure direct
    IO.println (String.mk codes ++ " " ++ String.intercalate " " traces)
