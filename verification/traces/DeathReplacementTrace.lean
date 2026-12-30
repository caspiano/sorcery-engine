import Sorcery

/-!
One wave of up to four minions on the same square. Each line lists them in
storage order, then the expected fate of each.
-/
namespace Sorcery.DeathReplacement

def Minion.spec (m : Minion) : String :=
  s!"{m.name}/{m.owner}/" ++ (if m.dying then "D" else "")
    ++ (match m.request with | .none => "" | .destroy => "K" | .sacrifice => "S")
    ++ (if m.ward then "W" else "") ++ String.join (List.replicate m.aegis "A")

def Fate.show : Fate → String
  | .stays ward aegis lives => "stays" ++ (if ward then "W" else "") ++ String.join (List.replicate aegis "A") ++ s!"{lives}"
  | .hand => "hand"
  | .cemetery => "cemetery"

def causes (m : Minion) : List Minion :=
  [false, true].bind fun dying => [Request.none, .destroy, .sacrifice].map fun request => { m with dying, request }

def main_ : List Minion :=
  ([{ name := "Bosk Troll", owner := 0 }, { name := "Black Cat", owner := 0, lives := 8 }].bind causes).bind fun m =>
    [false, true].bind fun ward => [0, 1, 2].map fun aegis => { m with ward, aegis }

def lady (owner : Nat) : Minion := { name := "Lady Iseult", owner, rescuer := true }

def helpers : List (List Minion) :=
  let dying := { lady 0 with dying := true }
  [[], [lady 0], [dying], [{ lady 0 with request := .destroy }], [{ lady 0 with request := .sacrifice }],
    [lady 1], [{ lady 0 with request := .destroy, ward := true }], [{ dying with aegis := 1 }], [dying, dying]]

def others : List (List Minion) :=
  [[], [{ name := "Brown Bears", owner := 0, dying := true }], [{ name := "Brown Bears", owner := 1, request := .destroy }]]

end Sorcery.DeathReplacement

open Sorcery.DeathReplacement in
def main : IO Unit := do
  let out ← IO.getStdout
  for m in main_ do
    for h in helpers do
      for o in others do
        for wave in [m :: h ++ o, o ++ h ++ [m]] do
          let board := (List.range wave.length).zip wave
          out.putStrLn <| ", ".intercalate (wave.map Minion.spec) ++ "\t"
            ++ ", ".intercalate (board.map fun (i, m) => (replace board i m).show)
