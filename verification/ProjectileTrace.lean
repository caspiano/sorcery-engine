import Sorcery

/-!
Shots along each direction, in each region, past gaps, allies, Stealth and Ward.
A line gives the kind of shot (`volley` is Firebolts, `ranged` a Ranged 1 strike
for 2), its start, direction and region, the terrain of all twenty squares, the
units (square, region, side, trait, life) and every possible result.
-/
namespace Sorcery.Projectile

def ray : String → List Nat
  | "E" => [5, 6, 7, 8, 9]
  | "W" => [9, 8, 7, 6, 5]
  | "N" => [2, 7, 12, 17]
  | _ => [17, 12, 7, 2]

def Region.code : Region → String
  | .surface => "s" | .underground => "u" | .underwater => "w" | .void => "v"

def Terrain.code : Terrain → String
  | .land => "L" | .water => "W" | .gap => "G"

/-- Terrain that has the region, varied by distance, and terrain that lacks it. -/
def open_ (region : Region) (dist : Nat) : Terrain :=
  match region with
  | .surface => if dist % 2 = 0 then .land else .water
  | .underground => .land
  | .underwater => .water
  | .void => .gap

def shut : Region → Terrain
  | .surface => .gap | .underground => .water | .underwater | .void => .land

def terrain (path : List Nat) (region : Region) (gap : Nat) (sq : Nat) : Terrain :=
  if sq ∈ path then
    let dist := path.indexOf sq
    if gap ≠ 0 ∧ dist = gap then shut region else open_ region dist
  else .land

structure Kind where
  dist : Nat
  ally : Bool
  trait : Char
  life : Nat

def kinds : List Kind :=
  [0, 1, 2, 3].bind fun dist => [false, true].bind fun ally =>
    [⟨dist, ally, '-', 1⟩, ⟨dist, ally, '-', 3⟩, ⟨dist, ally, 's', 1⟩, ⟨dist, ally, 'w', 2⟩]

def crowd : List Kind :=
  [1, 2].bind fun dist => [false, true].bind fun ally => [⟨dist, ally, '-', 1⟩, ⟨dist, ally, 'w', 2⟩]

def pairs (kinds : List Kind) : List (List Kind) :=
  (List.range kinds.length).bind fun i => (kinds.drop i).map fun b => [kinds.getD i ⟨0, false, '-', 1⟩, b]

def triples (kinds : List Kind) : List (List Kind) :=
  (List.range kinds.length).bind fun i => (pairs (kinds.drop i)).map fun rest => kinds.getD i ⟨0, false, '-', 1⟩ :: rest

def Target.spec (t : Target) : String :=
  s!"{t.sq}{t.region.code}{if t.ally then "a" else "e"}{if t.stealth then "s" else if t.ward then "w" else "-"}{t.life}"

def result (units : List Target) : String :=
  " ".intercalate (units.map fun t => s!"{t.id}:{t.life}{if t.ward then "w" else ""}")

def place (path : List Nat) (region : Region) (kinds : List Kind) : List Target :=
  (kinds.zip (List.range kinds.length)).map fun (k, id) =>
    { id, sq := path.getD k.dist 0, region, ally := k.ally, stealth := k.trait == 's', ward := k.trait == 'w', life := k.life }

/-- The same square in another region must not matter. -/
def elsewhere (ground : Terrain) : Region → Option Region
  | .surface => match ground with | .land => some .underground | .water => some .underwater | .gap => none
  | .underground | .underwater => some .surface
  | .void => none

def line (dir : String) (region : Region) (gap : Nat) (units : List Target) (volley : Bool) : String :=
  let path := ray dir
  let ground := terrain path region gap
  let clear := flight ground region path
  let results := if volley then fire path.head! region clear 1 3 units
    else fire path.head! region (clear.take 2) 2 1 units
  "\t".intercalate [if volley then "volley" else "ranged", toString path.head!, dir, region.code,
    String.join ((List.range 20).map fun sq => (ground sq).code), " ".intercalate (units.map Target.spec),
    "|".intercalate (results.map result).eraseDups]

end Sorcery.Projectile

open Sorcery.Projectile in
def main : IO Unit := do
  let out ← IO.getStdout
  let print := fun dir region gap units => do
    out.putStrLn (line dir region gap units true)
    out.putStrLn (line dir region gap units false)
  for dir in ["E", "W", "N", "S"] do
    for region in [Region.surface, .underground, .underwater, .void] do
      for gap in [0, 1, 2, 3] do
        let path := ray dir
        let ground := terrain path region gap
        for kinds in pairs kinds do
          let units := place path region kinds
          -- A unit of this region cannot stand on the square that lacks it.
          if units.all fun t => (ground t.sq).has region then
            print dir region gap units
            if let some other := elsewhere (ground (path.getD ((kinds.map Kind.dist).headD 0) 0)) region then
              print dir region gap (units.map fun t => if t.id = 0 then { t with region := other } else t)
      for kinds in triples crowd do
        print dir region 0 (place (ray dir) region kinds)
