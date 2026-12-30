import Sorcery

/-!
Where Dodge Roll is after each reply, when an attacked Avatar moves to Vaults of
Zul or an ordinary site. A line gives whether the site is Vaults, how many equal
minions Chains of Prometheus can tap (`-` without Chains) and which draw finds an
empty pile (0 for none). Each step is a reply and the resulting place: `c` cast,
`m` move, `s` split the draw, `d` draw, `t` choose the tapped minion; then `H`
hand, `E` escrow, `C` cemetery and `X` once the game has ended.
-/
namespace Sorcery.DodgeRoll

def Custody.code : Custody → String
  | .hand => "H" | .escrow => "E" | .cemetery => "C" | .cancelled => "X"

def after (replies : List (String × List Input)) (stage : Stage) : List String :=
  match replies with
  | [] => []
  | (reply, inputs) :: rest =>
    let next := (run stage inputs).1
    s!"{reply}:{(custody next).code}" :: match next with | .cancelled => [] | _ => after rest next

/-- Each draw taps one of the equal minions. There is a choice while two are left. -/
def draw (minions empty i : Nat) : List (String × List Input) :=
  let back := if i = 2 then [Input.returnVaults, .finish] else []
  if empty = i + 1 then [("d", [.endGame])]
  else if minions - i ≥ 2 then [("d", [.openChains]), ("t", .returnChains :: back)]
  else [("d", back)]

def replies (vaults : Bool) (minions empty : Nat) : List (String × List Input) :=
  ("c", [.cast]) ::
    if vaults then ("m", [.move, .settleOnVaults]) :: ("s", []) :: (List.range 3).bind (draw minions empty)
    else [("m", [.move, .settleWithoutVaults, .finish])]

def line (vaults : Bool) (chains : Option Nat) (empty : Nat) : String :=
  let steps := after (replies vaults (chains.getD 0) empty) .inHand
  s!"{vaults}\t{match chains with | some n => toString n | none => "-"}\t{empty}\t{" ".intercalate steps}"

end Sorcery.DodgeRoll

open Sorcery.DodgeRoll in
def main : IO Unit := do
  for chains in [none, some 0, some 1, some 2, some 3, some 4] do
    IO.println (line false chains 0)
    for empty in [0, 1, 2, 3] do IO.println (line true chains empty)
