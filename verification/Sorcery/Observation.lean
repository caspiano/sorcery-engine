import Std

namespace Sorcery.Observation

inductive Back where
  | avatar
  | site
  | spell
  deriving DecidableEq

structure Card where
  name : Nat
  back : Back

abbrev Counts := Back → Nat

def count (cards : List Card) (back : Back) : Nat :=
  cards.countP (fun card => decide (card.back = back))

def Valid (known : Counts) (hand : List Card) : Prop :=
  ∀ back, known back ≤ count hand back

def disclose (known : Counts) (back : Back) : Counts :=
  fun b => known b + if back = b then 1 else 0

/-- A hidden departure can consume one known copy of any compatible back. -/
def depart (known : Counts) (possible : Back → Bool) : Counts :=
  fun back => known back - if possible back then 1 else 0

structure World where
  hand : List Card
  collection : List Card
  known : Counts

structure PublicView where
  handCount : Nat
  collectionCount : Nat
  handBacks : Counts

def publicView (world : World) : PublicView :=
  ⟨world.hand.length, world.collection.length, world.known⟩

/-- Transfer a selected occurrence, with the remaining Collection supplied by the caller. -/
def transfer (world : World) (chosen : Card) (remaining : List Card) : World :=
  ⟨chosen :: world.hand, remaining, disclose world.known chosen.back⟩

def leaveHand (world : World) (remaining : List Card) (possible : Back → Bool) : World :=
  ⟨remaining, world.collection, depart world.known possible⟩

/-- The Collection chooser sees unique names in the order first offered. -/
def drawOffers (world : World) (isChooser : Bool) : List Nat :=
  if isChooser then (world.collection.map Card.name).eraseDups else []

theorem departure_preserves_bound (known : Counts) (possible : Back → Bool)
    (before after : List Card) (card : Card)
    (valid : Valid known (before ++ card :: after)) (compatible : possible card.back = true) :
    Valid (depart known possible) (before ++ after) := by
  intro back
  have h := valid back
  by_cases eq : card.back = back
  · simp [depart, count, List.countP_append, ← eq, compatible] at h ⊢
    omega
  · simp [count, List.countP_append, eq] at h
    simpa [depart, count, List.countP_append] using
      Nat.le_trans (Nat.sub_le (known back) (if possible back then 1 else 0)) h

theorem disclosure_preserves_bound (known : Counts) (hand : List Card) (card : Card)
    (valid : Valid known hand) : Valid (disclose known card.back) (card :: hand) := by
  intro back
  by_cases eq : card.back = back <;> simpa [disclose, count, eq] using valid back

theorem collection_choice_private (left right : World) :
    drawOffers left false = drawOffers right false := rfl

theorem transfer_visibility (left right : World) (l r : Card) (ls rs : List Card)
    (lDraw : left.collection.length = ls.length + 1)
    (rDraw : right.collection.length = rs.length + 1)
    (same : publicView left = publicView right) (back : l.back = r.back) :
    publicView (transfer left l ls) = publicView (transfer right r rs) := by
  simp [publicView, transfer, lDraw, rDraw, back] at same ⊢
  exact ⟨same.1, same.2.1, congrArg (fun k => disclose k r.back) same.2.2⟩

theorem departure_visibility (left right : World) (ls rs : List Card)
    (lLeave : left.hand.length = ls.length + 1) (rLeave : right.hand.length = rs.length + 1)
    (same : publicView left = publicView right) (possible : Back → Bool) :
    publicView (leaveHand left ls possible) = publicView (leaveHand right rs possible) := by
  simp [publicView, leaveHand, lLeave, rLeave] at same ⊢
  exact ⟨same.1, same.2.1, congrArg (fun k => depart k possible) same.2.2⟩

/-- The hand component of any finite sequence of the two public updates. -/
inductive History (hand : List Card) (known : Counts) : List Card → Counts → Prop where
  | start : History hand known hand known
  | draw {current visible} (previous : History hand known current visible) (card : Card) :
    History hand known (card :: current) (disclose visible card.back)
  | remove {before after visible card possible}
      (previous : History hand known (before ++ card :: after) visible)
      (compatible : possible card.back = true) :
    History hand known (before ++ after) (depart visible possible)

theorem history_preserves_bound {hand known current visible}
    (initial : Valid known hand) (history : History hand known current visible) :
    Valid visible current := by
  induction history with
  | start => exact initial
  | draw _ card ih => exact disclosure_preserves_bound _ _ card ih
  | remove _ compatible ih => exact departure_preserves_bound _ _ _ _ _ ih compatible

#print axioms departure_preserves_bound
#print axioms disclosure_preserves_bound
#print axioms collection_choice_private
#print axioms transfer_visibility
#print axioms departure_visibility
#print axioms history_preserves_bound

end Sorcery.Observation
