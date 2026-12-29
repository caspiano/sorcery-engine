import Std

namespace Sorcery.Projectile

structure Volley where
  remaining : Nat
  spent : Nat := 0
  blocked : Bool := false

def start (shots : Nat) : Volley :=
  { remaining := shots }

def spend (volley : Volley) (opensChild : Bool) : Option Volley :=
  if volley.blocked then none else
    match volley.remaining with
    | 0 => none
    | n + 1 => some ⟨n, volley.spent + 1, opensChild⟩

def childReturned (volley : Volley) : Option Volley :=
  if volley.blocked then some { volley with blocked := false } else none

def finish (volley : Volley) : Option Nat :=
  if volley.blocked || volley.remaining != 0 then none else some volley.spent

def budget (volley : Volley) : Nat :=
  volley.spent + volley.remaining

theorem initial_budget (shots : Nat) : budget (start shots) = shots := by
  simp [budget, start]

theorem spend_preserves_budget {volley next : Volley} {opensChild : Bool}
    (spent : spend volley opensChild = some next) : budget next = budget volley := by
  cases volley with
  | mk remaining consumed blocked =>
    cases blocked <;> cases remaining <;> simp [spend] at spent
    simp [budget, ← spent, Nat.add_assoc, Nat.add_comm, Nat.add_left_comm]

theorem waiting_cannot_spend (volley : Volley) (child : Bool)
    (waiting : volley.blocked = true) : spend volley child = none := by
  simp [spend, waiting]

theorem child_return_does_not_spend {volley next : Volley}
    (returned : childReturned volley = some next) :
    next.remaining = volley.remaining ∧ next.spent = volley.spent := by
  simp [childReturned] at returned
  simp [← returned.2]

theorem finish_requires_zero {volley : Volley} {count : Nat}
    (completed : finish volley = some count) : volley.remaining = 0 := by
  by_cases zero : volley.remaining = 0
  · exact zero
  · simp [finish, zero] at completed

theorem waiting_cannot_finish (volley : Volley)
    (waiting : volley.blocked = true) : finish volley = none := by
  simp [finish, waiting]

inductive Prefix (shots : Nat) : Volley → Prop where
  | initial : Prefix shots (start shots)
  | shot {before after : Volley} (prefixValid : Prefix shots before)
      (opensChild : Bool) (fired : spend before opensChild = some after) :
      Prefix shots after
  | child {before after : Volley} (prefixValid : Prefix shots before)
      (returned : childReturned before = some after) : Prefix shots after

theorem prefix_preserves_budget {shots : Nat} {volley : Volley}
    (valid : Prefix shots volley) : budget volley = shots := by
  induction valid with
  | initial => exact initial_budget shots
  | shot _ _ fired ih => exact (spend_preserves_budget fired).trans ih
  | child _ returned ih =>
    have equal := child_return_does_not_spend returned
    simpa [budget, equal.1, equal.2] using ih

/-! ## What a shot hits

From the Codex entries "Projectile" and "Ranged": a projectile keeps to its
region, stops at the first unit on either side, ignores its own side where it
starts and passes minions with Stealth. Its controller settles a tie. -/

inductive Terrain | land | water | gap
  deriving Repr, DecidableEq

inductive Region | surface | underground | underwater | void
  deriving Repr, DecidableEq

def Terrain.has : Terrain → Region → Bool
  | .land, .surface | .water, .surface | .land, .underground | .water, .underwater | .gap, .void => true
  | _, _ => false

structure Target where
  id : Nat
  sq : Nat
  region : Region
  ally : Bool
  stealth : Bool
  ward : Bool
  life : Nat
  deriving Repr, DecidableEq

/-- The squares a shot can pass through before its region ends. -/
def flight (terrain : Nat → Terrain) (region : Region) (squares : List Nat) : List Nat :=
  squares.takeWhile fun sq => (terrain sq).has region

def hittable (origin : Nat) (t : Target) : Bool := !(t.sq == origin && t.ally) && !t.stealth

def atSquare (origin : Nat) (region : Region) (units : List Target) (sq : Nat) : List Target :=
  units.filter fun t => t.sq == sq && decide (t.region = region) && hittable origin t

/-- The units tied for the first hit. -/
def hits (origin : Nat) (region : Region) (units : List Target) : List Nat → List Target
  | [] => []
  | sq :: rest =>
    match atSquare origin region units sq with
    | [] => hits origin region units rest
    | here => here

def land (damage id : Nat) (units : List Target) : List Target :=
  (units.map fun t =>
    if t.id = id then (if t.ward then { t with ward := false } else { t with life := t.life - damage })
    else t).filter fun t => t.life != 0

/-- Every result of firing the shots one at a time. -/
def fire (origin : Nat) (region : Region) (path : List Nat) (damage : Nat) :
    Nat → List Target → List (List Target)
  | 0, units => [units]
  | n + 1, units =>
    match hits origin region units path with
    | [] => [units]
    | tied => tied.bind fun t => fire origin region path damage n (land damage t.id units)

theorem flight_stays_in_region {terrain : Nat → Terrain} {region : Region} {squares : List Nat}
    {sq : Nat} (h : sq ∈ flight terrain region squares) : (terrain sq).has region = true := by
  unfold flight at h
  induction squares with
  | nil => simp at h
  | cons a rest ih =>
    rw [List.takeWhile_cons] at h
    split at h
    · rcases List.mem_cons.mp h with rfl | h
      · assumption
      · exact ih h
    · simp at h

/-- A shot never crosses a square without its region. -/
theorem flight_stops {terrain : Nat → Terrain} {region : Region} (before after : List Nat) {sq : Nat}
    (blocked : (terrain sq).has region = false) :
    ∀ s ∈ flight terrain region (before ++ sq :: after), s ∈ before := by
  induction before with
  | nil => simp [flight, List.takeWhile_cons, blocked]
  | cons a rest ih =>
    intro s h
    simp only [flight, List.cons_append, List.takeWhile_cons] at h ih
    split at h
    · rcases List.mem_cons.mp h with rfl | h
      · exact List.mem_cons_self _ _
      · exact List.mem_cons_of_mem _ (ih s h)
    · simp at h

/-- A hit unit is legal, and no legal unit stood on an earlier square. -/
theorem hits_are_nearest {origin : Nat} {region : Region} {units : List Target} {path : List Nat}
    {t : Target} (h : t ∈ hits origin region units path) :
    t ∈ units ∧ t.region = region ∧ hittable origin t = true ∧
      ∃ before after, path = before ++ t.sq :: after ∧
        ∀ sq ∈ before, atSquare origin region units sq = [] := by
  induction path with
  | nil => simp [hits] at h
  | cons sq rest ih =>
    unfold hits at h
    split at h
    · rename_i none
      obtain ⟨a, b, c, before, after, split, clear⟩ := ih h
      refine ⟨a, b, c, sq :: before, after, by rw [split]; rfl, ?_⟩
      intro s mem
      rcases List.mem_cons.mp mem with rfl | mem
      · exact none
      · exact clear s mem
    · have found : t ∈ atSquare origin region units sq := h
      simp only [atSquare, List.mem_filter, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at found
      obtain ⟨mem, ⟨same, inside⟩, legal⟩ := found
      exact ⟨mem, inside, legal, [], rest, by rw [same]; rfl, by simp⟩

theorem own_side_is_safe_at_the_start {origin : Nat} {region : Region} {units : List Target}
    {path : List Nat} {t : Target} (h : t ∈ hits origin region units path) (ally : t.ally = true) :
    t.sq ≠ origin := by
  have legal := (hits_are_nearest h).2.2.1
  intro same
  simp [hittable, same, ally] at legal

theorem fire_has_a_result (origin : Nat) (region : Region) (path : List Nat) (damage shots : Nat)
    (units : List Target) : fire origin region path damage shots units ≠ [] := by
  induction shots generalizing units with
  | zero => simp [fire]
  | succ n ih =>
    unfold fire
    split
    · simp
    · rename_i none
      cases found : hits origin region units path with
      | nil => exact absurd found none
      | cons t rest =>
        simp only [List.bind_cons, ne_eq, List.append_eq_nil, not_and]
        intro empty
        exact absurd empty (ih _)

#print axioms spend_preserves_budget
#print axioms waiting_cannot_spend
#print axioms child_return_does_not_spend
#print axioms finish_requires_zero
#print axioms waiting_cannot_finish
#print axioms prefix_preserves_budget

end Sorcery.Projectile
