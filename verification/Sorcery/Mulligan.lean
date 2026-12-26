import Std

namespace Sorcery.Mulligan

/-- Piles are read top first. Returned cards go below the existing pile. -/
def exchange (pile back : List α) : List α × List α :=
  ((pile ++ back).take back.length, (pile ++ back).drop back.length)

theorem ordered (pile back : List α) :
    (exchange pile back).1 ++ (exchange pile back).2 = pile ++ back := by
  simp [exchange]

theorem sizes (pile back : List α) :
    (exchange pile back).1.length = back.length ∧
    (exchange pile back).2.length = pile.length := by
  simp [exchange]
  omega

theorem fresh (pile back : List α) (h : back.length ≤ pile.length) :
    (exchange pile back).1 = pile.take back.length := by
  simp [exchange, List.take_append_of_le_length h]

/-- Indices refer to the original hand. The caller supplies distinct legal indices. -/
def replaceCards (site : Nat → Bool) (hand atlas spells picks : List Nat) :
    List Nat × List Nat × List Nat :=
  let kept := (hand.zip (List.range hand.length)).filterMap fun (c, i) => if picks.contains i then none else some c
  let back := picks.filterMap fun i => hand[i]?
  let (a, sites) := exchange atlas (back.filter site)
  let (b, book) := exchange spells (back.filter fun c => !site c)
  (kept ++ a ++ b, sites, book)

end Sorcery.Mulligan
