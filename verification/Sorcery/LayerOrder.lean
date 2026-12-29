import Std

/-!
Order of ongoing effects, from the Codex entry "Ordering Ongoing Effects".
The input is every layered write in the compiled card catalogue. No card is
named here. Slots are doubled so that "just after layer n" is 2n + 1.
-/
namespace Sorcery.LayerOrder

structure Input where
  role : String
  resource : String
  need : String
  readAt : String
  deriving Repr, BEq, DecidableEq

structure Rule where
  id : String
  kind : String
  layer : String
  duration : String
  role : String
  change : String
  resource : String
  inputs : List Input
  deriving Repr, BEq, DecidableEq

/-- A site's controller and a unit's controller are different values, as are
    a site's affinity and a player's threshold. -/
def subject (role resource : String) : String :=
  if role == "Location" && ["Control", "Threshold"].contains resource then "Site" ++ resource else resource

def Rule.writes (r : Rule) : String := subject r.role r.resource

/-- Recomputed whenever the board changes, so its inputs can go stale. -/
def Rule.live (r : Rule) : Bool := ["Continuous", "SourcePresent"].contains r.duration

/-- A passive ability checks its conditions for as long as it applies. Any other
    ability checked them once, when it resolved, however long its effect lasts. -/
def Rule.passive (r : Rule) : Bool :=
  match r.id.splitOn "#" with
  | [_, key] => key.startsWith "Static/" || key.startsWith "Keyword/"
  | _ => true

/-- Conditions that can still change. -/
def Rule.conditions (r : Rule) : List Input := if r.passive then r.inputs else []

/-- Still applies after the ability that created it has resolved. -/
def Rule.ongoing (r : Rule) : Bool :=
  r.live || ["Turn", "NextTurn", "Permanent", "UntilReplaced"].contains r.duration

/-- Permission to enter or leave somewhere limits later events. It does not
    change where anything is now. -/
def Rule.permission (r : Rule) : Bool :=
  ["Grant", "Prevent"].contains r.change
    && ["Existence", "Location", "Region", "Site", "Cemetery", "Spellbook", "Banished"].contains r.resource

/-- The published layer of the effect before looking at its conditions.
    The Codex treats size as a characteristic, fixed ahead of every layer. -/
def Rule.base (r : Rule) : Nat :=
  if r.resource == "Location" && r.change == "Set" then 0
  else if ["Type", "Form"].contains r.resource then 2
  else if (r.resource == "Disabled" && r.change == "Set")
      || (["Abilities", "Keyword"].contains r.resource && ["Clear", "Remove"].contains r.change) then 3
  else if r.resource == "Control" then 4
  else if r.resource == "Power" then 6
  else 5

/-- The layer after which a condition on this value can be checked. Zero
    means no layer sets it. Ability removal is absent because the Codex
    moves it ahead of whichever ability it removes. -/
def settles (resource : String) : Nat :=
  if ["Type", "Form"].contains resource then 2
  else if resource == "Disabled" then 3
  else if resource == "Power" then 6
  else if ["Keyword", "Threshold", "Range", "Movement", "SelfMovement"].contains resource then 5
  else 0

/-- Allegiance selects recipients. The Codex Bannerman example shows that
    it does not postpone an effect in the way a condition does. -/
def Input.condition (i : Input) : Bool := i.need != "Observe" && i.resource != "Control"

/-- "First apply effects related to that condition, and only then check
    the condition." A one-shot checked its conditions when it resolved. -/
def Rule.slot (r : Rule) : Nat :=
  let own := 2 * r.base
  if r.live then
    r.conditions.foldl (init := own) fun slot i =>
      if i.condition && r.base ≤ settles i.resource then max slot (2 * settles i.resource + 1) else slot
  else own

/-- Whose controller "you" refers to. Avatars and Auras never change hands. -/
def Rule.you (r : Rule) : List String :=
  if r.kind == "Site" then ["SiteControl"]
  else if ["Minion", "Artifact"].contains r.kind then ["Control"] else []

/-- Declared inputs plus the controllers implied by words such as "allied".
    A player's threshold counts the affinity of the sites they control.
    Whether an ability is present is omitted: the Codex applies its addition
    or removal before that ability's own layer. -/
def Rule.reads (r : Rule) : List String :=
  let declared := r.conditions.map fun i => subject i.role i.resource
  let roles := r.role :: r.conditions.map (·.role)
  let allegiance := if roles.any ["Ally", "Enemy"].contains then "Control" :: r.you else []
  let you := if ["Controller", "Opponent"].contains r.role
      || (r.resource == "Control" && !declared.contains "Owner" && !declared.contains "Control")
    then r.you else []
  let supply := if declared.contains "Threshold" then ["SiteThreshold", "SiteControl"] else []
  (declared ++ allegiance ++ you ++ supply).eraseDups.filter (· != "Abilities")

/-- The checker's only test: `w` may change an input of `r` once `r` has applied. -/
def disturbs (w r : Rule) : Bool := decide (r.slot ≤ w.slot) && r.reads.contains w.writes

/-! ## Why an empty result is trustworthy -/

abbrev State (α : Type) := String → α

/-- `effect` stands for any card text. It may depend on the entire state. -/
def apply {α : Type} (effect : Rule → State α → α) (s : State α) (r : Rule) : State α :=
  fun x => if x = r.writes then effect r s else s x

def run {α : Type} (effect : Rule → State α → α) (s : State α) (rules : List Rule) : State α :=
  rules.foldl (apply effect) s

theorem run_untouched {α : Type} (effect : Rule → State α → α) (rules : List Rule) (s : State α)
    (x : String) (h : ∀ w ∈ rules, w.writes ≠ x) : run effect s rules x = s x := by
  induction rules generalizing s with
  | nil => rfl
  | cons w rest ih =>
    have hw : x ≠ w.writes := fun e => h w (List.mem_cons_self _ _) e.symm
    have step := ih (apply effect s w) (fun v hv => h v (List.mem_cons_of_mem _ hv))
    simp only [run, List.foldl] at step ⊢
    rw [step]
    simp [apply, hw]

/-- Take any order that respects the slots, including any timestamp order
    within a slot, and any card effects. If the checker reports nothing that
    disturbs `r`, every input `r` used still has that value at the end. -/
theorem undisturbed_inputs_are_final {α : Type} (effect : Rule → State α → α) (s : State α)
    (before after : List Rule) (r : Rule)
    (ordered : ∀ w ∈ after, r.slot ≤ w.slot)
    (clear : ∀ w ∈ r :: after, disturbs w r = false)
    (x : String) (hx : x ∈ r.reads) :
    run effect s (before ++ r :: after) x = run effect s before x := by
  have split : run effect s (before ++ r :: after)
      = run effect (run effect s before) (r :: after) := by simp [run, List.foldl_append]
  rw [split]
  apply run_untouched
  intro w hw e
  have hslot : r.slot ≤ w.slot := by
    cases hw with
    | head => exact Nat.le_refl _
    | tail _ h => exact ordered w h
  have hdisturbs := clear w hw
  simp [disturbs, hslot, e, hx] at hdisturbs

/-! ## Replacement effects on one number -/

inductive Kind
  | add | multiply | reduce | set
  deriving Repr, BEq, DecidableEq

def Kind.eval : Kind → Nat → Nat → Nat
  | .add, n, x => x + n
  | .multiply, n, x => x * n
  | .reduce, n, x => x - n
  | .set, n, _ => n

def commute (a b : Kind) : Bool := a == b && a != .set

/-- The table is exact: two kinds are independent of order for all amounts
    precisely when `commute` says so. -/
theorem commute_iff (a b : Kind) :
    commute a b = true ↔ ∀ m n x, a.eval m (b.eval n x) = b.eval n (a.eval m x) := by
  constructor
  · intro h m n x
    cases a <;> cases b <;> first
      | exact absurd h (by decide)
      | (simp only [Kind.eval]; omega)
      | (simp only [Kind.eval]; rw [Nat.mul_assoc, Nat.mul_assoc, Nat.mul_comm n m])
  · intro h
    cases a <;> cases b <;> first
      | rfl
      | (have := h 1 2 0; simp [Kind.eval] at this; done)
      | (have := h 2 1 0; simp [Kind.eval] at this; done)
      | (have := h 1 2 1; simp [Kind.eval] at this; done)
      | (have := h 2 1 1; simp [Kind.eval] at this; done)
      | (have := h 1 1 0; simp [Kind.eval] at this; done)

end Sorcery.LayerOrder
