import Std
import Sorcery.Reachability

/-!
Steps, from the Codex entries "Step", "Airborne", "Burrowing", "Submerge",
"Voidwalk" and "Movement +X". Squares count from 0 along rows of five.
-/
namespace Sorcery.Movement

inductive Region
  | surface | underground | underwater | void
  deriving Repr, DecidableEq

inductive Terrain
  | none | land | water
  deriving Repr, DecidableEq

structure Loc where
  sq : Nat
  region : Region
  deriving Repr, DecidableEq

structure Mover where
  airborne : Bool := false
  burrowing : Bool := false
  submerge : Bool := false
  voidwalk : Bool := false
  deriving Repr, DecidableEq

abbrev Board := Nat → Terrain

/-- An Avatar can never leave the surface of the sites. -/
def Mover.avatar (m : Mover) : Mover := { airborne := m.airborne }

/-- The location exists and this unit could be there after a step. -/
def enters (board : Board) (m : Mover) (l : Loc) : Bool :=
  decide (l.sq < 20) &&
  match l.region with
  | .surface => board l.sq != .none
  | .underground => board l.sq == .land && m.burrowing
  | .underwater => board l.sq == .water && m.submerge
  | .void => board l.sq == .none && m.voidwalk

def diagonal (a b : Nat) : Bool :=
  Reachability.beside false 5 (a % 5) (b % 5) && Reachability.beside false 4 (a / 5) (b / 5)

/-- Regions joined by one step between neighbouring squares. The surface and
    the subsurface of different sites are not neighbours. -/
def joined : Region → Region → Bool
  | .surface, .surface | .surface, .void | .void, _ | _, .void => true
  | .underground, .underground | .underground, .underwater
  | .underwater, .underground | .underwater, .underwater => true
  | _, _ => false

def step (board : Board) (m : Mover) (a b : Loc) : Bool :=
  enters board m b &&
    ((a.sq == b.sq && a.region != b.region && (a.region == .surface || b.region == .surface))
      || (Reachability.adjacent false a.sq b.sq && joined a.region b.region)
      || (m.airborne && a.region == .surface && diagonal a.sq b.sq && joined a.region b.region))

/-- Every place within a king's move, which includes every possible step. -/
def candidates (a : Loc) : List Loc :=
  ((List.range 3).bind fun dy => (List.range 3).map fun dx => a.sq + 5 * dy + dx - 6).bind fun sq =>
    [Region.surface, .underground, .underwater, .void].map (Loc.mk sq)

def grow (board : Board) (m : Mover) (seen : List Loc) : List Loc :=
  (seen ++ seen.bind fun a => (candidates a).filter (step board m a)).eraseDups

/-- Where a unit can stop using at most `range` steps. -/
def reach (board : Board) (m : Mover) (start : Loc) : Nat → List Loc
  | 0 => [start]
  | n + 1 => grow board m (reach board m start n)

inductive Path (board : Board) (m : Mover) (start : Loc) : Nat → Loc → Prop where
  | stay (n : Nat) : Path board m start n start
  | step {n : Nat} {a b : Loc} (before : Path board m start n a) (next : step board m a b = true) :
      Path board m start (n + 1) b

theorem Path.longer {board : Board} {m : Mover} {start l : Loc} {n : Nat}
    (p : Path board m start n l) : Path board m start (n + 1) l := by
  induction p with
  | stay n => exact .stay _
  | step _ next ih => exact .step ih next

theorem mem_eraseDups_aux {α : Type} [BEq α] [LawfulBEq α] (x : α) (rest seen : List α) :
    x ∈ List.eraseDups.loop rest seen ↔ x ∈ rest ∨ x ∈ seen := by
  induction rest generalizing seen with
  | nil => simp [List.eraseDups.loop]
  | cons a rest ih =>
    simp only [List.eraseDups.loop]
    split
    · rename_i h
      have : a ∈ seen := by simpa using h
      rw [ih]
      constructor
      · rintro (h | h)
        · exact .inl (List.mem_cons_of_mem _ h)
        · exact .inr h
      · rintro (h | h)
        · cases h with
          | head => exact .inr this
          | tail _ h => exact .inl h
        · exact .inr h
    · rw [ih]
      simp only [List.mem_cons]
      constructor
      · rintro (h | h | h) <;> simp [h]
      · rintro ((h | h) | h) <;> simp [h]

theorem mem_eraseDups {α : Type} [BEq α] [LawfulBEq α] (x : α) (l : List α) :
    x ∈ l.eraseDups ↔ x ∈ l := by
  simp [List.eraseDups, mem_eraseDups_aux]

theorem reach_sound {board : Board} {m : Mover} {start l : Loc} {n : Nat}
    (h : l ∈ reach board m start n) : Path board m start n l := by
  induction n generalizing l with
  | zero => simp [reach] at h; subst h; exact .stay 0
  | succ n ih =>
    simp only [reach, grow, mem_eraseDups, List.mem_append, List.mem_bind, List.mem_filter] at h
    rcases h with h | ⟨a, ha, _, next⟩
    · exact (ih h).longer
    · exact .step (ih ha) next

/-- Wherever a unit stops, it was allowed to be: no path ends in a place that
    would banish or kill it for lack of a keyword. -/
theorem path_is_safe {board : Board} {m : Mover} {start l : Loc} {n : Nat}
    (safe : enters board m start = true) (p : Path board m start n l) : enters board m l = true := by
  cases p with
  | stay => exact safe
  | step _ next => simp only [step, Bool.and_eq_true] at next; exact next.1

/-- "An avatar may never enter the void", nor go below the surface. -/
theorem avatar_stays_up {board : Board} {m : Mover} {start l : Loc} {n : Nat}
    (up : start.region = .surface) (p : Path board m.avatar start n l) : l.region = .surface := by
  cases p with
  | stay => exact up
  | step _ next =>
    simp only [step, enters, Mover.avatar, Bool.and_eq_true] at next
    cases r : l.region <;> simp [r] at next ⊢

/-- Without Airborne every step can be taken back. -/
theorem step_back {board : Board} {m : Mover} {a b : Loc} (ground : m.airborne = false)
    (here : enters board m a = true) (go : step board m a b = true) : step board m b a = true := by
  simp only [step, ground, Bool.false_and, Bool.or_false, Bool.and_eq_true, Bool.or_eq_true] at go ⊢
  refine ⟨here, ?_⟩
  have flip : ∀ r s : Region, (r != s) = (s != r) := by intro r s; cases r <;> cases s <;> rfl
  have join : ∀ r s : Region, joined r s = joined s r := by intro r s; cases r <;> cases s <;> rfl
  have square : (b.sq == a.sq) = (a.sq == b.sq) := by
    rw [Bool.eq_iff_iff, beq_iff_eq, beq_iff_eq]; exact ⟨Eq.symm, Eq.symm⟩
  rw [square, flip, join b.region, Reachability.adjacent_symm]
  exact go.2.imp (fun h => ⟨h.1, h.2.symm⟩) id

end Sorcery.Movement
