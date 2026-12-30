import Sorcery.Observation

open Sorcery.Observation

def card (letter : Char) : Card :=
  ⟨letter.toNat,
    match letter with
    | 'a' => .avatar
    | 'v' | 't' => .site
    | _ => .spell⟩

def formatView (world : World) : String :=
  let view := publicView world
  s!"{view.handCount},{view.collectionCount},{view.handBacks .avatar},{view.handBacks .site},{view.handBacks .spell}"

def trace (dealt : List Card) (played : Option Char) : String := Id.run do
  let mut world : World := ⟨[], dealt.reverse, fun _ => 0⟩
  let mut output := formatView world
  for chosen in dealt do
    let offers := drawOffers world true
    output := output ++ " " ++ formatView world ++ " " ++ String.mk (offers.map Char.ofNat)
    let remaining := world.collection.eraseP (fun entry => entry.name == chosen.name)
    world := transfer world chosen remaining
    output := output ++ " " ++ formatView world
  if let some letter := played then
    let remaining := world.hand.eraseP (fun entry => entry.name == letter.toNat)
    world := leaveHand world remaining (fun back => decide (back = Back.site))
    output := output ++ " " ++ formatView world
  return output

def main : IO Unit := do
  let input ← IO.getStdin
  repeat
    let line ← input.getLine
    if line.isEmpty then break
    let [draws, play] := line.trim.splitOn "/" | throw (IO.userError "expected draws/play")
    IO.println s!"{line.trim} {trace (draws.toList.map card) play.toList.head?}"
