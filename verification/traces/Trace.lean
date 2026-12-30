import Sorcery

open Sorcery.TriggerOrder

def step (s : State) (op : Char) : String × State :=
  match op with
  | 'f' =>
    let (done, t) := completeIfForced s
    (toString done, t)
  | 'n' =>
    match nextDeclared s with
    | some (id, t) => (toString id, t)
    | none => ("empty", s)
  | c =>
    match choose s (c.toNat - '0'.toNat) with
    | some t => ("ok", t)
    | none => ("invalid", s)

def main : IO Unit := do
  let input ← IO.getStdin
  repeat
    let line ← input.getLine
    if line.isEmpty then break
    let [ids, ops] := line.trim.splitOn "/" | throw (IO.userError "expected ids/ops")
    let mut s : State := { remaining := ids.toList.map (·.toNat - '0'.toNat) }
    let mut results := ""
    for op in ops.toList do
      let (result, t) := step s op
      results := results ++ " " ++ result
      s := t
    IO.println s!"{line.trim}{results} {s.remaining} {s.declared}"
