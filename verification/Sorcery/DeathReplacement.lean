import Std

/-!
What replaces a minion's death, from the Codex entries "Die", "Sacrifice",
"Ward" and "Replacement Effect". Every minion in one wave is judged on the
board as it stood before any of them left.

No published rule says which replacement applies when several could. `replace`
follows the engine's order, and `options` lists what any order could give.
-/
namespace Sorcery.DeathReplacement

inductive Request
  | none | destroy | sacrifice
  deriving Repr, BEq, DecidableEq

structure Minion where
  name : String
  owner : Nat
  /-- It has damage equal to its power. -/
  dying : Bool := false
  request : Request := .none
  ward : Bool := false
  aegis : Nat := 0
  /-- "If another nearby allied minion would die, return it to hand." -/
  rescuer : Bool := false
  /-- Deaths it can still prevent itself. -/
  lives : Nat := 0
  deriving Repr, BEq, DecidableEq

inductive Fate
  | stays (ward : Bool) (aegis lives : Nat) | hand | cemetery
  deriving Repr, BEq, DecidableEq

/-- `i` is the minion's position, so that it never rescues itself. -/
def rescued (board : List (Nat × Minion)) (i : Nat) (m : Minion) : Bool :=
  board.any fun (j, r) => j != i && r.rescuer && r.owner == m.owner

/-- Ward prevents destruction. Damage that is already there still kills. -/
def warded (m : Minion) : Bool := m.request == .destroy && m.ward

def dies (m : Minion) : Bool := m.dying || (m.request == .destroy && !m.ward)

/-- Everything that could happen, whichever replacement goes first. -/
def options (board : List (Nat × Minion)) (i : Nat) (m : Minion) : List Fate :=
  let ward := m.ward && !warded m
  if m.request == .sacrifice then [.cemetery]
  else if !dies m then [.stays ward m.aegis m.lives]
  else
    let saved := (if 0 < m.aegis then [Fate.stays ward (m.aegis - 1) m.lives] else [])
      ++ (if rescued board i m then [Fate.hand] else [])
      ++ (if 0 < m.lives then [Fate.stays ward m.aegis (m.lives - 1)] else [])
    if saved.isEmpty then [.cemetery] else saved

/-- The engine tries an Aegis, then a rescuer, then the minion's own lives. -/
def replace (board : List (Nat × Minion)) (i : Nat) (m : Minion) : Fate :=
  let ward := m.ward && !warded m
  if m.request == .sacrifice then .cemetery
  else if !dies m then .stays ward m.aegis m.lives
  else if 0 < m.aegis then .stays ward (m.aegis - 1) m.lives
  else if rescued board i m then .hand
  else if 0 < m.lives then .stays ward m.aegis (m.lives - 1)
  else .cemetery

theorem replace_is_an_option (board : List (Nat × Minion)) (i : Nat) (m : Minion) :
    replace board i m ∈ options board i m := by
  simp only [replace, options]
  split
  · simp
  · split
    · simp
    · by_cases a : 0 < m.aegis <;> by_cases r : rescued board i m = true <;>
        by_cases l : 0 < m.lives <;> simp [a, r, l]

/-- "The sacrificed minion won't be saved by any prevention or replacement effects." -/
theorem sacrifice_is_final (board : List (Nat × Minion)) (i : Nat) (m : Minion)
    (h : m.request = .sacrifice) : options board i m = [.cemetery] := by
  have : (m.request == .sacrifice) = true := by rw [h]; rfl
  simp only [options, this, if_true]

/-- The unpublished order matters only when two different replacements apply. -/
theorem order_matters_only_when_two_apply (board : List (Nat × Minion)) (i : Nat) (m : Minion)
    (one : (m.aegis = 0 ∧ m.lives = 0) ∨ (m.aegis = 0 ∧ rescued board i m = false)
      ∨ (m.lives = 0 ∧ rescued board i m = false)) :
    options board i m = [replace board i m] := by
  simp only [replace, options]
  split
  · rfl
  · split
    · rfl
    · rcases one with ⟨a, l⟩ | ⟨a, r⟩ | ⟨l, r⟩
      · by_cases r : rescued board i m = true <;> simp [a, l, r]
      · by_cases l : 0 < m.lives <;> simp [a, r, l]
      · by_cases a : 0 < m.aegis <;> simp [a, l, r]

/-- The wave is simultaneous: the order units are stored in cannot matter. -/
theorem storage_order_is_irrelevant {a b : List (Nat × Minion)} (h : a.Perm b) (i : Nat) (m : Minion) :
    replace a i m = replace b i m := by
  have : rescued a i m = rescued b i m := by
    rw [Bool.eq_iff_iff]
    simp only [rescued, List.any_eq_true]
    exact ⟨fun ⟨x, hx, p⟩ => ⟨x, h.mem_iff.mp hx, p⟩, fun ⟨x, hx, p⟩ => ⟨x, h.mem_iff.mpr hx, p⟩⟩
  simp only [replace, this]

/-- Saving a minion never revives one that was going to die for another reason. -/
theorem survivors_keep_everything (board : List (Nat × Minion)) (i : Nat) (m : Minion)
    (request : m.request = .none) (healthy : m.dying = false) :
    replace board i m = .stays m.ward m.aegis m.lives := by
  have a : (m.request == .sacrifice) = false := by rw [request]; rfl
  have b : (m.request == .destroy) = false := by rw [request]; rfl
  simp [replace, dies, warded, a, b, healthy]

end Sorcery.DeathReplacement
