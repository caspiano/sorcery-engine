import Std
import Sorcery.Movement

/-!
Steps and pushes of units of any size, from the Codex entries "Oversized
Units", "Traversing Borders", "As If Connected" and "Forced Movement", and the
FAQs of Magellan Globe and Polar Explorers. A body keeps its parts in the same
order, so that whatever it carries stays on the same part.
-/
namespace Sorcery.Footprint
open Movement

/-- The edges that a unit's own step can cross. With `poles` it moves "as if the
    top and bottom edges of the realm were connected". -/
inductive Edges
  | apart | poles | joined
  deriving Repr, BEq, DecidableEq

/-- The edges that are connected for everything else too. -/
def Edges.real : Edges → Edges
  | .joined => .joined
  | _ => .apart

structure Way where
  east : Int
  north : Int
  deriving Repr, BEq, DecidableEq

def around (joined : Bool) (size : Nat) (x : Int) : Option Nat :=
  if joined then some (x % size).toNat
  else if 0 ≤ x ∧ x < size then some x.toNat else none

def shift (e : Edges) (w : Way) (sq : Nat) : Option Nat := do
  let x ← around (e == .joined) 5 ((sq % 5 : Nat) + w.east)
  let y ← around (e != .apart) 4 ((sq / 5 : Nat) + w.north)
  return y * 5 + x

/-- A site whose top border stops units on the ground: everyone, or only the
    enemies of its controller. The top is the side farthest from the
    controller's own edge, and player 0 starts in the south. -/
structure Wall where
  sq : Nat
  owner : Nat
  enemiesOnly : Bool
  deriving Repr

def Wall.top (w : Wall) : Way := ⟨0, if w.owner == 0 then 1 else -1⟩

structure Realm where
  board : Board
  edges : Edges
  walls : List Wall

/-- Offsets of the parts from the anchor. -/
abbrev Shape := List Way

/-- A unit is above or below as a whole: "It cannot occupy the surface and
    subsurface simultaneously". Above, its parts are on the surface or in the void. -/
structure Pos where
  anchor : Nat
  above : Bool
  deriving Repr, BEq, DecidableEq

def place (board : Board) (above : Bool) (sq : Nat) : Loc :=
  ⟨sq, match board sq with
    | .none => .void
    | .land => if above then .surface else .underground
    | .water => if above then .surface else .underwater⟩

def parts (r : Realm) (shape : Shape) (p : Pos) : List Loc :=
  shape.filterMap fun o => (shift .joined o p.anchor).map (place r.board p.above)

/-- A body wholly in the void is neither above nor below. It counts as above. -/
def level (r : Realm) (shape : Shape) (p : Pos) : Pos :=
  if (parts r shape p).all (·.region == .void) then { p with above := true } else p

/-- "The border is the edge of the square": a top border lies between two squares. -/
def Wall.between (w : Wall) (e : Edges) (a b : Nat) : Bool :=
  (a == w.sq && shift e w.top a == some b) || (b == w.sq && shift e w.top b == some a)

def Wall.stops (w : Wall) (seat : Nat) : Bool := !w.enemiesOnly || w.owner != seat

/-- Moving "as if connected" crosses borders normally. A unit doesn't traverse a
    border that it was straddling. -/
def barred (r : Realm) (e : Edges) (seat : Nat) (m : Mover) (body : List Loc) (a b : Loc) : Bool :=
  a.region == .surface && b.region == .surface && !m.airborne &&
    !(body.any (·.sq == b.sq)) &&
    r.walls.any fun w => w.stops seat && w.between e a.sq b.sq

/-- Every part moves the same way, and each must be able to. `allowed` judges one part. -/
def translate (r : Realm) (e : Edges) (shape : Shape) (p : Pos) (w : Way) (above : Bool)
    (allowed : Loc → Loc → Bool) : Option Pos := do
  let anchor ← shift e w p.anchor
  let body := parts r shape p
  guard (body.all fun a => match shift e w a.sq with
    | some b => allowed a (place r.board above b)
    | none => false)
  return ⟨anchor, above⟩

def straight : List Way := [⟨1, 0⟩, ⟨-1, 0⟩, ⟨0, 1⟩, ⟨0, -1⟩]
def diagonals : List Way := [⟨1, 1⟩, ⟨-1, 1⟩, ⟨1, -1⟩, ⟨-1, -1⟩]

def slide (r : Realm) (seat : Nat) (m : Mover) (shape : Shape) (p : Pos) (w : Way) (above : Bool) : Option Pos :=
  translate r r.edges shape p w above fun a b =>
    enters r.board m b && joined a.region b.region
      && (w.east == 0 || w.north == 0 || (m.airborne && a.region == .surface))
      && !barred r r.edges seat m (parts r shape p) a b

/-- Between the surface and the subsurface, which a void doesn't have. -/
def dive (r : Realm) (m : Mover) (shape : Shape) (p : Pos) : Option Pos := do
  let q : Pos := { p with above := !p.above }
  guard ((parts r shape p).all (·.region != .void) && (parts r shape q).all (enters r.board m))
  return q

def steps (r : Realm) (seat : Nat) (m : Mover) (shape : Shape) (p : Pos) : List Pos :=
  (((straight ++ diagonals).bind fun w => [true, false].filterMap (slide r seat m shape p w))
    ++ (dive r m shape p).toList).map (level r shape)

/-- Forced movement keeps every part in its region, and crosses only edges that
    are really connected. -/
def push (r : Realm) (seat : Nat) (m : Mover) (shape : Shape) (p : Pos) (w : Way) : Option Pos :=
  translate r r.edges.real shape p w p.above fun a b =>
    a.region == b.region && !barred r r.edges.real seat m (parts r shape p) a b

/-! ## Falling to one side -/

def fits (e : Edges) (shape : Shape) (anchor : Nat) : Bool :=
  shape.all fun o => (shift e o anchor).isSome

def legal (r : Realm) (m : Mover) (shape : Shape) (p : Pos) : Bool :=
  decide (p.anchor < 20) && fits r.edges.real shape p.anchor && (parts r shape p).all (enters r.board m)

def gap (joined : Bool) (size a b : Nat) : Nat :=
  let d := max a b - min a b
  if joined then min d (size - d) else d

/-- Steps from one square to another over the edges that the unit could cross. -/
def distance (e : Edges) (a b : Nat) : Nat :=
  gap (e == .joined) 5 (a % 5) (b % 5) + gap (e != .apart) 4 (a / 5) (b / 5)

/-- "Units cannot balance on the edge of the realm". The closest legal positions.
    With none, the unit dies. -/
def settle (r : Realm) (m : Mover) (shape : Shape) (p : Pos) : List Pos :=
  if fits r.edges.real shape p.anchor then [p]
  else
    let all := ((List.range 20).map fun sq => (⟨sq, p.above⟩ : Pos)).filter (legal r m shape)
    all.filter fun q => all.all fun o => distance r.edges p.anchor q.anchor ≤ distance r.edges p.anchor o.anchor

/-! ## Laws -/

/-- If a body moved, every part did, the same way, and was allowed to. -/
theorem translate_moves_every_part {r : Realm} {e : Edges} {shape : Shape} {p q : Pos} {w : Way} {above : Bool}
    {allowed : Loc → Loc → Bool} (h : translate r e shape p w above allowed = some q) :
    ∀ a ∈ parts r shape p, ∃ b, shift e w a.sq = some b ∧ allowed a (place r.board above b) = true := by
  intro a ha
  simp only [translate, Option.bind_eq_bind, Option.bind_eq_some] at h
  obtain ⟨_, _, _, checked, _⟩ := h
  have every : (parts r shape p).all (fun a => match shift e w a.sq with
      | some b => allowed a (place r.board above b)
      | none => false) = true := by
    simp only [guard] at checked
    split at checked
    · assumption
    · cases checked
  have this := List.all_eq_true.mp every a ha
  split at this
  · rename_i b hb
    exact ⟨b, hb, this⟩
  · cases this

/-- A legal step never leaves a part where the unit couldn't be. -/
theorem slide_is_safe {r : Realm} {seat : Nat} {m : Mover} {shape : Shape} {p q : Pos} {w : Way} {above : Bool}
    (h : slide r seat m shape p w above = some q) :
    ∀ a ∈ parts r shape p, ∃ b, shift r.edges w a.sq = some b ∧ enters r.board m (place r.board above b) = true := by
  intro a ha
  obtain ⟨b, moved, ok⟩ := translate_moves_every_part h a ha
  simp only [Bool.and_eq_true] at ok
  exact ⟨b, moved, ok.1.1.1⟩

/-- A push never moves a part into another region. -/
theorem push_keeps_regions {r : Realm} {seat : Nat} {m : Mover} {shape : Shape} {p q : Pos} {w : Way}
    (h : push r seat m shape p w = some q) :
    ∀ a ∈ parts r shape p, ∃ b, shift r.edges.real w a.sq = some b ∧ (place r.board p.above b).region = a.region := by
  intro a ha
  obtain ⟨b, moved, ok⟩ := translate_moves_every_part h a ha
  simp only [Bool.and_eq_true, beq_iff_eq] at ok
  exact ⟨b, moved, ok.1.symm⟩

/-- Edges that connect only for a unit's own steps don't matter to a push. -/
theorem poles_do_not_help_a_push (r : Realm) (seat : Nat) (m : Mover) (shape : Shape) (p : Pos) (w : Way) :
    push { r with edges := .poles } seat m shape p w = push { r with edges := .apart } seat m shape p w := rfl

/-- After settling, no unit spans edges that aren't really connected. -/
theorem settled_units_fit {r : Realm} {m : Mover} {shape : Shape} {p q : Pos} (h : q ∈ settle r m shape p) :
    fits r.edges.real shape q.anchor = true := by
  unfold settle at h
  split at h
  · rename_i ok
    rw [List.mem_singleton] at h
    subst h
    exact ok
  · simp only [List.mem_filter, legal, Bool.and_eq_true] at h
    exact h.1.2.1.2

/-- Connected edges hold every unit, so nobody falls. -/
theorem joined_edges_hold_everyone (r : Realm) (m : Mover) (shape : Shape) (p : Pos) (h : r.edges = .joined) :
    settle r m shape p = [p] := by
  have shifts : ∀ o, (shift .joined o p.anchor).isSome = true := fun _ => rfl
  have : fits .joined shape p.anchor = true := List.all_eq_true.mpr fun o _ => shifts o
  simp only [settle, h, Edges.real, this, if_true]

/-! ## Examples from the Codex -/

def single : Shape := [⟨0, 0⟩]
def giant : Shape := [⟨0, 0⟩, ⟨1, 0⟩, ⟨0, 1⟩, ⟨1, 1⟩]
def valleys (walls : List Wall) (edges : Edges) : Realm := ⟨fun _ => .land, edges, walls⟩

/-- "The Mountain Giant can step forward to square 1, because it will not be
    traversing the border between 2 and P. It could not step back down." -/
example :
    let r := valleys [⟨6, 0, false⟩] .apart
    slide r 0 {} giant ⟨6, true⟩ ⟨0, 1⟩ true = some ⟨11, true⟩
      ∧ slide r 0 {} giant ⟨11, true⟩ ⟨0, -1⟩ true = none := by decide

/-- Magellan Globe: "the oversized unit can occupy 2 locations on the top row
    and 2 locations on the bottom row". -/
example :
    let r := valleys [] .joined
    slide r 0 {} giant ⟨11, true⟩ ⟨0, 1⟩ true = some ⟨16, true⟩
      ∧ settle r {} giant ⟨16, true⟩ = [⟨16, true⟩]
      ∧ (parts r giant ⟨16, true⟩).map (·.sq) = [16, 17, 1, 2] := by decide

/-- Polar Explorers: it "falls to one side or the other", "controller's choice if tied". -/
example :
    let r := valleys [] .poles
    slide r 0 {} giant ⟨11, true⟩ ⟨0, 1⟩ true = some ⟨16, true⟩
      ∧ settle r {} giant ⟨16, true⟩ = [⟨1, true⟩, ⟨11, true⟩] := by decide

/-- Moving "as if connected" does cross borders normally, here a Perilous Bridge on the top row. -/
example :
    slide (valleys [⟨17, 0, false⟩] .poles) 0 {} single ⟨17, true⟩ ⟨0, 1⟩ true = none
      ∧ slide (valleys [] .poles) 0 {} single ⟨17, true⟩ ⟨0, 1⟩ true = some ⟨2, true⟩ := by decide

end Sorcery.Footprint
