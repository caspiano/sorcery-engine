import Sorcery

open Sorcery

def wave (zero one : List Nat) : DeathWave.State :=
  ⟨fun p => ⟨if p = 0 then zero else one, []⟩⟩

def advance (active : DeathWave.Player) (isWave nested : Bool) :
    Nat → DeathFlow.State → String × DeathFlow.State
  | 0, s => ("!fuel", s)
  | fuel + 1, s =>
    match DeathFlow.step s active with
    | .fire id next =>
      let next := if nested && id == 0 then
          DeathFlow.completeScan { next with scanPending := true }
            (some (if active = 0 then wave [2, 3] [] else wave [] [2, 3]))
        else next
      let (events, final) := advance active isWave nested fuel next
      ((if isWave then "d" else toString id) ++ events, final)
    | .drained next => advance active isWave nested fuel next
    | .wait =>
      match DeathFlow.resume s with
      | none => ("", s)
      | some (sq, next) =>
        if sq < 4 then
          let first := 2 * (sq - 1)
          let next := DeathFlow.push { next with continuation := some (sq + 1) }
            (wave [first, first + 1] [])
          let (events, final) := advance active isWave nested fuel next
          (s!"m{sq}" ++ events, final)
        else (s!"m{sq}", next)

def digit (c : Char) : Nat := c.toNat - '0'.toNat

def snapshot (s : DeathFlow.State) (active : DeathWave.Player) (events : String) : String :=
  let offers := fun p => String.join (((DeathFlow.offered s active p).mergeSort (· ≤ ·)).map toString)
  s!" [{offers 0}|{offers 1}:{events}]"

def replay (active : DeathWave.Player) (isWave nested : Bool) :
    List Char → DeathFlow.State → String
  | player :: id :: rest, s =>
    let selected : DeathWave.Player := if player = '0' then 0 else 1
    let response := DeathFlow.respond s active selected (digit id)
    let (events, next) := advance active isWave nested 40 (response.getD s)
    (if response.isSome then " 1" else " 0") ++ snapshot next active events ++
      replay active isWave nested rest next
  | _, _ => ""

def main : IO Unit := do
  let input ← IO.getStdin
  repeat
    let line ← input.getLine
    if line.isEmpty then break
    let [setup, ops] := line.trim.splitOn "/" | throw (IO.userError "expected setup/ops")
    let isWave := setup == "w"
    let nested := setup.startsWith "n"
    let (active, state) ←
      if isWave then pure ((0 : DeathWave.Player), ({ continuation := some 1 } : DeathFlow.State))
      else
        match setup.toList with
        | ['n', active] =>
          let player : DeathWave.Player := if active = '0' then 0 else 1
          pure (player, DeathFlow.push {} (if player = 0 then wave [1] [0] else wave [0] [1]))
        | [active, zero, one] =>
          let player : DeathWave.Player := if active = '0' then 0 else 1
          pure (player, DeathFlow.push {} (wave ([0, 1].take (digit zero)) ([2, 3].take (digit one))))
        | _ => throw (IO.userError "expected active player and two queue sizes")
    let (events, next) := advance active isWave nested 40 state
    IO.println (line.trim ++ snapshot next active events ++ replay active isWave nested ops.toList next)
