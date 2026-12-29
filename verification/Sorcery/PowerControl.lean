import Std

namespace Sorcery.PowerControl

/-- Two seats. The input controller includes earlier control effects, not ownership.
    Counts are active nearby allied bonuses for each seat before conditional control. -/
structure Inputs where
  prior : Bool
  base : Nat
  bonuses : Bool → Nat
  piper : Option Bool

structure View where
  controller : Bool
  power : Nat
  deriving DecidableEq

def control (prior : Bool) (piper : Option Bool) (power : Nat) : Bool :=
  if power ≤ 1 then piper.getD prior else prior

def resolve (i : Inputs) : View :=
  let power := i.base + i.bonuses i.prior
  ⟨control i.prior i.piper power, power⟩

/-- Active sources in timestamp order, newest first. -/
def withSources (i : Inputs) (sources : List Bool) : View :=
  resolve { i with piper := sources.head? }

theorem newest_wins_when_weak (i : Inputs) (newest : Bool) (older : List Bool)
    (h : i.base + i.bonuses i.prior ≤ 1) :
    (withSources i (newest :: older)).controller = newest := by
  simp [withSources, resolve, control, h]

theorem sources_preserve_power (i : Inputs) (sources : List Bool) :
    (withSources i sources).power = (resolve i).power := rfl

theorem locality (i j : Inputs) (a : i.prior = j.prior) (b : i.base = j.base)
    (c : i.bonuses i.prior = j.bonuses j.prior) (d : i.piper = j.piper) :
    resolve i = resolve j := by
  rw [a] at c
  simp only [resolve, a, b, c, d]

theorem strong_retains_control (i : Inputs) (h : 1 < i.base + i.bonuses i.prior) :
    (resolve i).controller = i.prior := by
  simp [resolve, control, Nat.not_le_of_lt h]

theorem stolen_is_weak (i : Inputs) (h : (resolve i).controller ≠ i.prior) :
    (resolve i).power ≤ 1 := by
  apply Nat.le_of_not_gt
  intro high
  exact h (strong_retains_control i high)

/-- Incorrect alternative semantics: use the final controller for the bonus. -/
def feedback (i : Inputs) (candidate : Bool) : Bool :=
  control i.prior i.piper (i.base + i.bonuses candidate)

/-- An enemy Skeleton with a bonus only on the Piper side oscillates forever. -/
theorem feedback_has_no_solution (prior candidate : Bool) :
    feedback ⟨prior, 1, fun seat => if seat = prior then 0 else 1, some (!prior)⟩
      candidate ≠ candidate := by
  cases prior <;> cases candidate <;> decide

/-- A consistent view exists and is unique under the ordered interpretation. -/
def consistent (i : Inputs) (v : View) : Prop :=
  v.power = i.base + i.bonuses i.prior ∧
  v.controller = control i.prior i.piper v.power

theorem unique_solution (i : Inputs) (v : View) :
    consistent i v ↔ v = resolve i := by
  constructor
  · intro h
    obtain ⟨c, p⟩ := v
    obtain ⟨hp, hc⟩ := h
    simp only at hp hc
    subst p
    subst c
    rfl
  · intro h
    subst v
    exact ⟨rfl, rfl⟩

/-- An opposing Piper gives the circular rule zero, one, or two fixed points.
    When both seats agree on weakness, the sole fixed point is the ordered controller. -/
theorem feedback_classification (i : Inputs) (opposing : i.piper = some (!i.prior))
    (v : View) (ordered : consistent i v) :
    let other := i.base + i.bonuses (!i.prior)
    ((∀ c, feedback i c ≠ c) ↔ v.power ≤ 1 ∧ 1 < other) ∧
    ((∀ c, feedback i c = c ↔ c = v.controller) ↔ (v.power ≤ 1 ↔ other ≤ 1)) ∧
    ((∀ c, feedback i c = c) ↔ 1 < v.power ∧ other ≤ 1) := by
  rw [(unique_solution i v).mp ordered]
  cases i with
  | mk prior base bonuses piper =>
    cases prior <;>
      simp_all [resolve, feedback, control, Bool.forall_bool, and_comm] <;> exact iff_comm

/-- Skeleton with only its prior seat's Bannerman. Either controller satisfies
    feedback, but the unique ordered result retains the Skeleton at power two. -/
theorem feedback_ambiguity_witness :
    let i : Inputs := ⟨false, 1, fun seat => if seat then 0 else 1, some true⟩
    (∀ c, feedback i c = c) ∧ (∀ v, consistent i v ↔ v = ⟨false, 2⟩) := by
  exact ⟨by intro c; cases c <;> decide, fun v => unique_solution _ v⟩

def mirror (i : Inputs) : Inputs :=
  ⟨!i.prior, i.base, fun seat => i.bonuses (!seat), i.piper.map Bool.not⟩

theorem swap_seats (i : Inputs) :
    resolve (mirror i) = ⟨!(resolve i).controller, (resolve i).power⟩ := by
  cases i with
  | mk prior base bonuses piper =>
    cases piper <;> simp [mirror, resolve, control] <;> split <;> rfl

end Sorcery.PowerControl
