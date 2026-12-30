import Sorcery

/-!
Sequences of pickups, drops, moves and deaths. Units 0 to 3 are Beast of Burden
(carries allied minions), Stagecoach (carries any minions), and an allied and an
enemy Foot Soldier. Units 4 and 5 are artifacts. A line gives the starting
squares, one operation per turn, and what each thing's square and carrier are at
the end. The last field lists all that each unit may then pick up.
-/
namespace Sorcery.Attachment

structure Realm where
  cargo : Cargo
  present : List Nat

def fuel : Nat := 6

def units : List Nat := [0, 1, 2, 3]
def isUnit (id : Nat) : Bool := id < 4

/-- Printed permission, for things not already carried and not above the carrier. -/
def Realm.canPick (r : Realm) (carrier id : Nat) : Bool :=
  let permitted := if isUnit id then (carrier == 0 && id != 3) || carrier == 1 else true
  permitted && r.cargo.parent id == none && r.cargo.position id == r.cargo.position carrier
    && !(below r.cargo.parent id fuel carrier)

def Realm.pickable (r : Realm) (carrier : Nat) : List Nat := r.present.filter (r.canPick carrier)

def Realm.carried (r : Realm) (carrier : Nat) : List Nat :=
  r.present.filter fun id => r.cargo.parent id == some carrier

/-- Everything, and each thing alone. -/
def selections (ids : List Nat) : List (List Nat) :=
  if ids.length > 1 then ids :: ids.map (fun id => [id]) else ids.map fun id => [id]

def Realm.ops (r : Realm) : List Op :=
  let mine := [0, 1, 2].filter r.present.contains
  (mine.bind fun u => (selections (r.pickable u)).map (Op.pick u ·))
    ++ (mine.bind fun u => (selections (r.carried u)).map (Op.drop u ·))
    ++ (mine.map fun u => .move u (if r.cargo.position u == 6 then 7 else 6))
    ++ (units.filter r.present.contains).map .leave

/-- Copying the functions into a table keeps long sequences cheap. -/
def Realm.apply (r : Realm) (op : Op) : Realm :=
  let next := r.cargo.apply fuel op
  let squares := (List.range 6).map next.position
  let parents := (List.range 6).map next.parent
  { cargo := { position := fun id => squares.getD id 0, parent := fun id => parents.getD id none }
    present := match op with | .leave unit => r.present.filter (· != unit) | _ => r.present }

def Op.code : Op → String
  | .pick c ids => s!"p{c}{String.join (ids.map toString)}"
  | .drop c ids => s!"d{c}{String.join (ids.map toString)}"
  | .move u sq => s!"m{u}{sq}"
  | .leave u => s!"x{u}"

def Realm.show (r : Realm) : String :=
  let things := r.present.map fun id =>
    s!"{id}@{r.cargo.position id}{match r.cargo.parent id with | some c => s!"^{c}" | none => ""}"
  let offers := ([0, 1, 2].filter r.present.contains).map fun u =>
    s!"{u}:{String.join ((r.pickable u).map toString)}"
  " ".intercalate things ++ "\t" ++ " ".intercalate offers

def explore (start : String) : Nat → List String → Realm → List String
  | 0, done, r => [s!"{start}\t{" ".intercalate done.reverse}\t{r.show}"]
  | n + 1, done, r => r.ops.bind fun op => explore start n (op.code :: done) (r.apply op)

end Sorcery.Attachment

open Sorcery.Attachment in
def main : IO Unit := do
  let out ← IO.getStdout
  for (start, depth) in [("666666", 3), ("666667", 3), ("667676", 3), ("676667", 3)] do
    let squares := start.toList.map fun c => c.toNat - '0'.toNat
    let r : Realm := { present := List.range 6, cargo := { position := fun id => squares.getD id 0, parent := fun _ => none } }
    for line in explore start depth [] r do out.putStrLn line
