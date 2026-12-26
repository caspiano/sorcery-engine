import Std

namespace Sorcery.Reachability

def squares := List.range 20

def beside (wrap : Bool) (size a b : Nat) : Bool :=
  a + 1 == b || b + 1 == a ||
    (wrap && ((a == 0 && b + 1 == size) || (b == 0 && a + 1 == size)))

def adjacent (wrap : Bool) (a b : Nat) : Bool :=
  (a / 5 == b / 5 && beside wrap 5 (a % 5) (b % 5)) ||
  (a % 5 == b % 5 && beside wrap 4 (a / 5) (b / 5))

theorem adjacent_symm (w : Bool) (a b : Nat) : adjacent w a b = adjacent w b a := by
  apply Bool.eq_iff_iff.mpr
  simp only [adjacent, beside, Bool.or_eq_true, Bool.and_eq_true,
    beq_iff_eq]
  simp only [eq_comm (a := a / 5) (b := b / 5), eq_comm (a := a % 5) (b := b % 5)]
  simp only [or_comm, or_left_comm, or_assoc, and_comm, and_left_comm, and_assoc]

/-- Both endpoints and any intervening square must lie in the chosen region. -/
def reaches (w : Bool) (inside : Nat → Bool) (a b : Nat) : Bool :=
  inside a && inside b && (a == b || adjacent w a b ||
    squares.any fun m => inside m && adjacent w a m && adjacent w m b)

theorem path (w : Bool) (p : Nat → Bool) (a b : Nat) :
    reaches w p a b = true ↔ p a = true ∧ p b = true ∧
      ((a = b ∨ adjacent w a b = true) ∨
       ∃ m ∈ squares, (p m = true ∧ adjacent w a m = true) ∧ adjacent w m b = true) := by
  simp [reaches, and_assoc]

theorem symmetric (w : Bool) (p : Nat → Bool) (a b : Nat)
    (h : reaches w p a b = true) : reaches w p b a = true := by
  rw [path] at h ⊢
  obtain ⟨ha, hb, h⟩ := h
  refine ⟨hb, ha, ?_⟩
  rcases h with (e | step) | ⟨m, hm, ⟨pm, am⟩, mb⟩
  · exact Or.inl (Or.inl e.symm)
  · exact Or.inl (Or.inr ((adjacent_symm w a b) ▸ step))
  · exact Or.inr ⟨m, hm, ⟨pm, (adjacent_symm w m b) ▸ mb⟩, (adjacent_symm w a m) ▸ am⟩

theorem enlarge (w : Bool) (p q : Nat → Bool) (a b : Nat)
    (sub : ∀ i, p i = true → q i = true)
    (h : reaches w p a b = true) : reaches w q a b = true := by
  rw [path] at h ⊢
  obtain ⟨ha, hb, h⟩ := h
  refine ⟨sub a ha, sub b hb, ?_⟩
  rcases h with direct | ⟨m, hm, ⟨pm, am⟩, mb⟩
  · exact Or.inl direct
  · exact Or.inr ⟨m, hm, ⟨sub m pm, am⟩, mb⟩

end Sorcery.Reachability
