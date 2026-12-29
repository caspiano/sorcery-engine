import Std

namespace Sorcery.Attachment

/-- A finite prefix of the deterministic parent walk starting at one unit. -/
inductive Walk (parent : Nat → Option Nat) : Nat → Nat → Prop where
  | stop (id : Nat) : Walk parent id 0
  | step {child carrier length : Nat} (edge : parent child = some carrier)
      (tail : Walk parent carrier length) : Walk parent child (length + 1)

/-- A topological numbering of the live attachment forest.
    Each parent has a smaller rank than its children. -/
def Ranked (parent : Nat → Option Nat) (rank : Nat → Nat) : Prop :=
  ∀ child carrier, parent child = some carrier → rank carrier < rank child

theorem walk_le_rank {parent : Nat → Option Nat} {rank : Nat → Nat} {id length : Nat}
    (ordering : Ranked parent rank) (walk : Walk parent id length) :
    length ≤ rank id := by
  induction walk with
  | stop _ => exact Nat.zero_le _
  | step edge _ ih => exact Nat.le_trans (Nat.succ_le_succ ih) (ordering _ _ edge)

theorem visited_le_live {parent : Nat → Option Nat} {rank : Nat → Nat} {id length live : Nat}
    (ordering : Ranked parent rank) (liveRank : rank id < live)
    (walk : Walk parent id length) : length + 1 ≤ live :=
  Nat.le_trans (Nat.succ_le_succ (walk_le_rank ordering walk)) liveRank

/-- A simultaneous displacement uses one function of the original location.
Membership is fixed before any unit moves. -/
def displacedPosition (position : Nat → Position) (destination : Position → Position)
    (moving : Nat → Bool) (unit : Nat) : Position :=
  if moving unit then destination (position unit) else position unit

def displacedParent (parent : Nat → Option Nat) (moving : Nat → Bool) (rider : Nat) :
    Option Nat :=
  match parent rider with
  | some carrier => if moving rider = moving carrier then some carrier else none
  | none => none

theorem retained_edge {parent : Nat → Option Nat} {moving : Nat → Bool} {rider carrier : Nat}
    (kept : displacedParent parent moving rider = some carrier) :
    parent rider = some carrier ∧ moving rider = moving carrier := by
  unfold displacedParent at kept
  split at kept <;> simp_all

theorem displacement_preserves_retained_location
    {position : Nat → Position} {destination : Position → Position}
    {parent : Nat → Option Nat} {moving : Nat → Bool} {rider carrier : Nat}
    (colocated : ∀ a b, parent a = some b → position a = position b)
    (kept : displacedParent parent moving rider = some carrier) :
    displacedPosition position destination moving rider =
      displacedPosition position destination moving carrier := by
  simp [displacedPosition, (retained_edge kept).2, colocated rider carrier (retained_edge kept).1]

theorem displacement_preserves_ranked {parent : Nat → Option Nat} {rank : Nat → Nat}
    {moving : Nat → Bool} (ordering : Ranked parent rank) :
    Ranked (displacedParent parent moving) rank :=
  fun rider carrier kept => ordering rider carrier (retained_edge kept).1

theorem displacement_preserves_unmoved_position (position : Nat → Position)
    (destination : Position → Position) (moving : Nat → Bool) (unit : Nat)
    (stationary : moving unit = false) :
    displacedPosition position destination moving unit = position unit := by
  simp [displacedPosition, stationary]

/-- Following zero or more parent links from the first unit to the second. -/
inductive ParentPath (parent : Nat → Option Nat) : Nat → Nat → Prop where
  | stay (unit : Nat) : ParentPath parent unit unit
  | step {unit next ancestor : Nat} (edge : parent unit = some next)
      (tail : ParentPath parent next ancestor) : ParentPath parent unit ancestor

theorem parent_path_append {parent : Nat → Option Nat} {a b c : Nat}
    (path : ParentPath parent a b) (tail : ParentPath parent b c) :
    ParentPath parent a c := by
  induction path with
  | stay => exact tail
  | step edge _ ih => exact .step edge (ih tail)

def pickedUpParent (parent : Nat → Option Nat) (chosen : Nat → Bool)
    (carrier rider : Nat) : Option Nat :=
  if chosen rider then some carrier else parent rider

theorem pickup_preserves_carrier_path {parent : Nat → Option Nat} {chosen : Nat → Bool}
    {carrier start ancestor : Nat}
    (safe : ∀ unit, ParentPath parent carrier unit → chosen unit = false)
    (reachable : ParentPath parent carrier start)
    (path : ParentPath (pickedUpParent parent chosen carrier) start ancestor) :
    ParentPath parent start ancestor := by
  induction path with
  | stay unit => exact .stay unit
  | @step unit next _ edge _ ih =>
    have oldEdge : parent unit = some next := by
      simpa [pickedUpParent, safe unit reachable] using edge
    exact .step oldEdge (ih (parent_path_append reachable (.step oldEdge (.stay next))))

theorem pickup_cannot_link_back_to_a_chosen_rider
    {parent : Nat → Option Nat} {chosen : Nat → Bool} {carrier rider : Nat}
    (safe : ∀ unit, ParentPath parent carrier unit → chosen unit = false)
    (selected : chosen rider = true) :
    ¬ ParentPath (pickedUpParent parent chosen carrier) carrier rider := by
  intro path
  have stays := safe rider (pickup_preserves_carrier_path safe (.stay carrier) path)
  simp [selected] at stays

private theorem pickup_path_decompose {parent : Nat → Option Nat} {chosen : Nat → Bool}
    {carrier start target : Nat}
    (path : ParentPath (pickedUpParent parent chosen carrier) start target) :
    ParentPath parent start target ∨
      ∃ rider, chosen rider = true ∧
        ParentPath (pickedUpParent parent chosen carrier) start rider ∧
        ParentPath (pickedUpParent parent chosen carrier) carrier target := by
  induction path with
  | stay unit => exact Or.inl (.stay unit)
  | @step unit next _ edge tail ih =>
    cases selected : chosen unit with
    | false =>
      have oldEdge : parent unit = some next := by
        simpa [pickedUpParent, selected] using edge
      rcases ih with oldPath | ⟨rider, picked, before, after⟩
      · exact Or.inl (.step oldEdge oldPath)
      · exact Or.inr ⟨rider, picked, .step edge before, after⟩
    | true =>
      have same : carrier = next := by simpa [pickedUpParent, selected] using edge
      exact Or.inr ⟨unit, selected, .stay unit, same.symm ▸ tail⟩

def Acyclic (parent : Nat → Option Nat) : Prop :=
  ∀ unit next, parent unit = some next → ¬ ParentPath parent next unit

theorem batch_pickup_preserves_acyclic {parent : Nat → Option Nat} {chosen : Nat → Bool}
    {carrier : Nat} (acyclic : Acyclic parent)
    (safe : ∀ unit, ParentPath parent carrier unit → chosen unit = false) :
    Acyclic (pickedUpParent parent chosen carrier) := by
  intro unit next edge path
  rcases pickup_path_decompose path with oldPath | ⟨rider, selected, before, after⟩
  · cases selected : chosen unit with
    | false =>
      have oldEdge : parent unit = some next := by simpa [pickedUpParent, selected] using edge
      exact acyclic unit next oldEdge oldPath
    | true =>
      have same : carrier = next := by simpa [pickedUpParent, selected] using edge
      exact pickup_cannot_link_back_to_a_chosen_rider safe selected (same.symm ▸ path)
  · exact pickup_cannot_link_back_to_a_chosen_rider safe selected
      (parent_path_append after (.step edge before))

/-! ## Picking up, dropping, moving and leaving

From the Codex entries "Carrying Artifacts" and "Carrying Units": what a unit
carries moves with it, nothing is carried from another location, and what a
unit carried stays behind when that unit leaves the realm. -/

structure Cargo where
  position : Nat → Nat
  parent : Nat → Option Nat

/-- Does walking up from `id` reach `carrier` within `fuel` links? -/
def below (parent : Nat → Option Nat) (carrier : Nat) : Nat → Nat → Bool
  | 0, id => id == carrier
  | fuel + 1, id => id == carrier || match parent id with
    | some next => below parent carrier fuel next
    | none => false

inductive Op
  | pick (carrier : Nat) (chosen : List Nat)
  | drop (carrier : Nat) (chosen : List Nat)
  | move (unit : Nat) (dest : Nat)
  | leave (unit : Nat)
  deriving Repr

def Cargo.apply (fuel : Nat) (w : Cargo) : Op → Cargo
  | .pick carrier chosen => { w with parent := pickedUpParent w.parent chosen.contains carrier }
  | .drop carrier chosen =>
      { w with parent := fun id =>
          if chosen.contains id && w.parent id == some carrier then none else w.parent id }
  | .move unit dest =>
      let moving := below w.parent unit fuel
      { position := displacedPosition w.position (fun _ => dest) moving
        parent := displacedParent w.parent moving }
  | .leave unit =>
      { w with parent := fun id =>
          if id = unit ∨ w.parent id = some unit then none else w.parent id }

/-- Only a pickup has a condition: everything chosen is where the carrier is. -/
def Cargo.allows (w : Cargo) : Op → Prop
  | .pick carrier chosen => ∀ id, chosen.contains id = true → w.position id = w.position carrier
  | _ => True

def Cargo.Together (w : Cargo) : Prop :=
  ∀ id carrier, w.parent id = some carrier → w.position id = w.position carrier

/-- No operation leaves anything carried from another location. -/
theorem cargo_stays_with_its_carrier {w : Cargo} (fuel : Nat) (op : Op)
    (together : w.Together) (allowed : w.allows op) : (w.apply fuel op).Together := by
  intro id carrier edge
  cases op with
  | pick by_ chosen =>
    simp only [Cargo.apply, pickedUpParent] at edge ⊢
    split at edge
    · rename_i picked
      cases edge
      exact allowed id picked
    · exact together id carrier edge
  | drop by_ chosen =>
    simp only [Cargo.apply] at edge ⊢
    split at edge
    · cases edge
    · exact together id carrier edge
  | move unit dest =>
    exact displacement_preserves_retained_location (destination := fun _ => dest) together edge
  | leave unit =>
    simp only [Cargo.apply] at edge ⊢
    split at edge
    · cases edge
    · exact together id carrier edge

/-- Leaving moves nothing that was carried. -/
theorem leaving_moves_nothing (fuel : Nat) (w : Cargo) (unit : Nat) :
    (w.apply fuel (.leave unit)).position = w.position := rfl

/-- The mover itself is always free of the unit that carried it, if that stays. -/
theorem mover_leaves_its_carrier (fuel : Nat) (w : Cargo) (unit dest carrier : Nat)
    (carried : w.parent unit = some carrier) (stays : below w.parent unit fuel carrier = false) :
    (w.apply fuel (.move unit dest)).parent unit = none := by
  have moves : below w.parent unit fuel unit = true := by cases fuel <;> simp [below]
  simp [Cargo.apply, displacedParent, carried, moves, stays]

#print axioms walk_le_rank
#print axioms visited_le_live
#print axioms displacement_preserves_retained_location
#print axioms displacement_preserves_ranked
#print axioms displacement_preserves_unmoved_position
#print axioms pickup_preserves_carrier_path
#print axioms pickup_cannot_link_back_to_a_chosen_rider
#print axioms batch_pickup_preserves_acyclic

end Sorcery.Attachment
