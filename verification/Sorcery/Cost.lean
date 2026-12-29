import Std

/-!
What a spell costs and when it can be cast, from the Codex entries "Cost",
"Mana" and "Elemental Threshold and Affinity".
-/
namespace Sorcery.Cost

inductive Change
  /-- An additional cost, or an effect that makes the spell cost more. -/
  | more (n : Nat)
  | less (n : Nat)
  deriving Repr, BEq, DecidableEq

def more (changes : List Change) : Nat :=
  changes.foldr (fun c n => match c with | .more k => k + n | .less _ => n) 0

def less (changes : List Change) : Nat :=
  changes.foldr (fun c n => match c with | .more _ => n | .less k => k + n) 0

/-- Everything that raises the cost, then everything that lowers it. `Nat`
    subtraction stops at zero: "Cost cannot be negative." -/
def price (base : Nat) (changes : List Change) : Nat := base + more changes - less changes

structure Affinity where
  air : Nat := 0
  earth : Nat := 0
  fire : Nat := 0
  water : Nat := 0
  deriving Repr, BEq, DecidableEq

def Affinity.meets (have_ need : Affinity) : Bool :=
  decide (need.air ≤ have_.air) && decide (need.earth ≤ have_.earth)
    && decide (need.fire ≤ have_.fire) && decide (need.water ≤ have_.water)

def castable (mana : Nat) (have_ need : Affinity) (waived : Bool) (cost : Nat) : Bool :=
  (waived || have_.meets need) && decide (cost ≤ mana)

/-- Apply the changes one at a time, never letting the cost go below zero. -/
def sequential (base : Nat) (changes : List Change) : Nat :=
  changes.foldl (fun n c => match c with | .more k => n + k | .less k => n - k) base

theorem more_cons (c : Change) (rest : List Change) :
    more (c :: rest) = more [c] + more rest := by cases c <;> simp [more]

theorem less_cons (c : Change) (rest : List Change) :
    less (c :: rest) = less [c] + less rest := by cases c <;> simp [less]

/-- The order in which effects are found on the board cannot change the price. -/
theorem price_perm (base : Nat) {a b : List Change} (h : a.Perm b) : price base a = price base b := by
  have : more a = more b ∧ less a = less b := by
    induction h with
    | nil => exact ⟨rfl, rfl⟩
    | @cons c l₁ l₂ _ ih =>
      have := more_cons c l₁; have := more_cons c l₂
      have := less_cons c l₁; have := less_cons c l₂
      omega
    | swap c d rest =>
      have := more_cons c (d :: rest); have := more_cons d (c :: rest)
      have := more_cons c rest; have := more_cons d rest
      have := less_cons c (d :: rest); have := less_cons d (c :: rest)
      have := less_cons c rest; have := less_cons d rest
      omega
    | trans _ _ ih₁ ih₂ => exact ⟨ih₁.1.trans ih₂.1, ih₁.2.trans ih₂.2⟩
  simp only [price, this.1, this.2]

/-- Stopping at zero early can only overcharge. -/
theorem sequential_overcharges (base : Nat) (changes : List Change) :
    price base changes ≤ sequential base changes := by
  induction changes generalizing base with
  | nil => simp [price, more, less, sequential]
  | cons c rest ih =>
    simp only [price] at ih ⊢
    simp only [sequential, List.foldl_cons] at ih ⊢
    rw [more_cons, less_cons]
    cases c with
    | more k => have := ih (base + k); simp only [more, less, List.foldr_cons, List.foldr_nil] at this ⊢; omega
    | less k => have := ih (base - k); simp only [more, less, List.foldr_cons, List.foldr_nil] at this ⊢; omega

theorem more_of_less (down : List Nat) : more (down.map .less) = 0 := by
  induction down with
  | nil => rfl
  | cons k rest ih => rw [List.map_cons, more_cons, ih]; rfl

/-- One at a time is right when every increase comes before any reduction. -/
theorem increases_first (base : Nat) (up down : List Nat) :
    sequential base (up.map .more ++ down.map .less) = price base (up.map .more ++ down.map .less) := by
  induction up generalizing base with
  | cons k rest ih =>
    simp only [List.map_cons, List.cons_append, price]
    rw [more_cons, less_cons]
    have := ih (base + k)
    simp only [sequential, price, List.foldl_cons, more, less, List.foldr_cons, List.foldr_nil] at this ⊢
    omega
  | nil =>
    simp only [List.map_nil, List.nil_append, price, more_of_less]
    induction down generalizing base with
    | nil => rfl
    | cons k rest ih =>
      have := ih (base - k)
      rw [List.map_cons, less_cons]
      simp only [sequential, List.foldl_cons, less, List.foldr_cons, List.foldr_nil] at this ⊢
      omega

/-- "You don't spend your affinity": having more never prevents a cast. -/
theorem more_affinity (mana : Nat) {a b need : Affinity} (waived : Bool) (cost : Nat)
    (grow : a.air ≤ b.air ∧ a.earth ≤ b.earth ∧ a.fire ≤ b.fire ∧ a.water ≤ b.water)
    (h : castable mana a need waived cost = true) : castable mana b need waived cost = true := by
  simp only [castable, Affinity.meets, Bool.and_eq_true, Bool.or_eq_true, decide_eq_true_eq] at h ⊢
  refine ⟨h.1.imp id fun h => ?_, h.2⟩
  omega

end Sorcery.Cost
