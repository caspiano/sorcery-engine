import Sorcery

/-!
Where one unit may move. Each line gives twenty squares (`.` void, `L` land,
`W` water), the unit's abilities (`V` marks an Avatar), its steps, its start,
and every place it may stop, as region letter and square.
-/
namespace Sorcery.Movement

/-- Fixed scattered terrain, plus four regular boards. -/
def terrain (pattern : Nat) (sq : Nat) : Terrain :=
  let mixed := ((pattern * 7919 + sq * 104729 + 12345) * 1103515245 + 12345) / 65536 % 3
  match (if pattern < 3 then pattern else if pattern == 3 then (sq / 5 + sq % 5) % 3 else mixed) with
  | 0 => .land
  | 1 => .water
  | _ => .none

def Region.letter : Region → String
  | .surface => "s" | .underground => "g" | .underwater => "w" | .void => "v"

def Loc.show (l : Loc) : String := s!"{l.region.letter}{l.sq}"

def flags (m : Mover) : String :=
  (if m.airborne then "A" else "") ++ (if m.burrowing then "B" else "")
    ++ (if m.submerge then "S" else "") ++ (if m.voidwalk then "X" else "")

def movers : List Mover :=
  let both := [false, true]
  both.bind fun airborne => both.bind fun burrowing => both.bind fun submerge =>
    both.map fun voidwalk => { airborne, burrowing, submerge, voidwalk }

def line (pattern : Nat) (m : Mover) (avatar : Bool) (steps : Nat) (start : Loc) : String :=
  let board := terrain pattern
  let picture := String.mk <| (List.range 20).map fun sq =>
    match board sq with | .none => '.' | .land => 'L' | .water => 'W'
  let ends := (reach board (if avatar then m.avatar else m) start steps).filter (· != start)
  s!"{picture}\t{if avatar then "V" else ""}{flags m}\t{steps}\t{start.show}\t"
    ++ " ".intercalate ((ends.map Loc.show).toArray.qsort (· < ·)).toList

end Sorcery.Movement

open Sorcery.Movement in
def main : IO Unit := do
  let out ← IO.getStdout
  for pattern in List.range 28 do
    let board := terrain pattern
    for m in movers do
      for k in List.range 5 do
        let sq := (pattern * 3 + k * 7) % 20
        for region in [Region.surface, .underground, .underwater, .void] do
          let start : Loc := ⟨sq, region⟩
          if enters board m start then
            for steps in [1, 2, 4] do
              if k < 2 || steps == 1 then out.putStrLn (line pattern m false steps start)
            -- An Avatar keeps only Airborne, whatever else it has been given.
            if region == .surface && k == 0 then out.putStrLn (line pattern m true 1 start)
