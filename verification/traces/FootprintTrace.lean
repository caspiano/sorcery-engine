import Sorcery

/-!
Where a unit of any size may step or be pushed. Each line gives the mover's
seat, twenty squares (`.` void, `L` land, `W` water), walls, the edges, the
body's offsets, its abilities (`V` marks an Avatar), its steps and its start,
then every move as `place of the anchor>resulting bodies`, then every push.
-/
namespace Sorcery.Footprint
open Movement

def Region.letter : Region → String
  | .surface => "s" | .underground => "g" | .underwater => "w" | .void => "v"

def showLoc (l : Loc) : String := s!"{Region.letter l.region}{l.sq}"

def sorted (l : List String) : List String := (l.toArray.qsort (· < ·)).toList.eraseDups

def body (r : Realm) (shape : Shape) (p : Pos) : String := ",".intercalate ((parts r shape p).map showLoc)

/-- How a move names where the anchor goes. Over a void, `g` says that the rest of the body is below. -/
def destination (r : Realm) (p : Pos) : String :=
  let here := place r.board p.above p.anchor
  if here.region == .void && !p.above then s!"g{here.sq}" else showLoc here

def next (seed : Nat) : Nat := (seed * 1103515245 + 12345) % 2147483648

/-- A number below `n`, and the next seed. -/
def roll (n : Nat) : StateM Nat Nat := modifyGet fun s => (s / 65536 % n, next s)

def minions : List Shape := [single, giant, giant, giant]
/-- Shapes that The Rack can make, anchored at any of their parts. -/
def stretched : List Shape :=
  [[⟨0, 0⟩, ⟨1, 0⟩], [⟨0, 0⟩, ⟨-1, 0⟩], [⟨0, 0⟩, ⟨0, 1⟩], [⟨0, 0⟩, ⟨0, -1⟩], [⟨0, 0⟩, ⟨1, 0⟩, ⟨0, 1⟩],
   [⟨0, 0⟩, ⟨-1, 0⟩, ⟨0, 1⟩], [⟨0, 0⟩, ⟨1, 0⟩, ⟨0, -1⟩], [⟨0, 0⟩, ⟨-1, 0⟩, ⟨1, 0⟩], [⟨0, 0⟩, ⟨0, 1⟩, ⟨1, 1⟩]]

structure Case where
  seat : Nat
  realm : Realm
  shape : Shape
  avatar : Bool
  mover : Mover
  range : Nat
  start : Pos

def deal : StateM Nat Case := do
  let seat ← roll 2
  let voids ← roll 4
  let mut squares : List Terrain := []
  for _ in List.range 20 do
    let n ← roll 12
    squares := squares ++ [if n < 2 * voids then .none else if n % 3 == 0 then .water else .land]
  let avatar := (← roll 3) == 0
  let shapes := if avatar then stretched else minions
  let shape := shapes.getD (← roll shapes.length) single
  let m ← roll 16
  let mover : Mover := ⟨m % 2 == 1, m / 2 % 2 == 1, m / 4 % 2 == 1, m / 8 == 1⟩
  let anchor ← roll 20
  let above := (← roll 3) != 0
  let edges := [Edges.apart, .poles, .joined].getD (← roll 3) .apart
  -- Most walls stand where the body could reach them. Sites with a wall are land.
  let mut walls : List Wall := []
  for _ in List.range (← roll 4) do
    let near := (anchor + [0, 5, 15, 1, 6, 16].getD (← roll 6) 0) % 20
    unless walls.any (·.sq == near) do
      walls := walls ++ [⟨near, ← roll 2, (← roll 2) == 0⟩]
  let board := fun sq => if walls.any (·.sq == sq) then .land else squares.getD sq .none
  let falls := edges == .poles && shape.length > 1
  let twice := (← roll 2) == 1
  let range := if falls || avatar || !twice then 1 else 2
  return ⟨seat, ⟨board, edges, walls⟩, shape, avatar, if avatar then mover.avatar else mover, range, level ⟨board, edges, walls⟩ shape ⟨anchor, above⟩⟩

/-- Places reached with at most `n` steps, without the falls of a unit that spans `poles`. -/
def reach (c : Case) : Nat → List Pos
  | 0 => [c.start]
  | n + 1 =>
    let seen := reach c n
    (seen ++ seen.bind (steps c.realm c.seat c.mover c.shape)).eraseDups

/-- Where the single square is, the older movement model must agree. -/
def agrees (c : Case) : Bool :=
  c.shape.length != 1 || c.realm.edges != .apart || !c.realm.walls.isEmpty ||
    let here := fun (p : Pos) => place c.realm.board p.above p.anchor
    let mine := sorted ((reach c c.range).map fun p => showLoc (here p))
    mine == sorted ((Movement.reach c.realm.board c.mover (here c.start) c.range).map showLoc)

def Case.line (c : Case) : String :=
  let r := c.realm
  let picture := String.mk ((List.range 20).map fun sq => match r.board sq with | .none => '.' | .land => 'L' | .water => 'W')
  let walls := " ".intercalate (r.walls.map fun w => s!"{if w.enemiesOnly then "G" else "B"}{w.sq}:{w.owner}")
  let edges := match r.edges with | .apart => "apart" | .poles => "poles" | .joined => "joined"
  let m := c.mover
  let flags := (if c.avatar then "V" else "") ++ (if m.airborne then "A" else "") ++ (if m.burrowing then "B" else "")
    ++ (if m.submerge then "S" else "") ++ (if m.voidwalk then "X" else "")
  let here := body r c.shape c.start
  let moves := (reach c c.range).filterMap fun p =>
    if body r c.shape p == here then none
    else
      let ends := (settle r c.mover c.shape p).map (body r c.shape)
      some s!"{destination r p}>{if ends.isEmpty then "dead" else "|".intercalate (sorted ends)}"
  let pushes := straight.filterMap fun w => (push r c.seat c.mover c.shape c.start w).map (body r c.shape)
  "\t".intercalate [toString c.seat, picture, walls, edges, ";".intercalate (c.shape.map fun o => s!"{o.east},{o.north}"),
    flags, toString c.range, here, " ".intercalate (sorted moves), " ".intercalate (sorted pushes)]

end Sorcery.Footprint

open Sorcery.Footprint in
def main : IO Unit := do
  let out ← IO.getStdout
  let mut seed := 20270101
  let mut found := 0
  while found < 6000 do
    let (c, after) := deal.run seed
    seed := after
    if legal c.realm c.mover c.shape c.start then
      unless agrees c do throw (IO.userError s!"the two movement models disagree: {c.line}")
      found := found + 1
      out.putStrLn c.line
