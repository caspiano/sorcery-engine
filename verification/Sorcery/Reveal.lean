import Std

namespace Sorcery.Reveal

/-- The head is the top. Equal cards may occur more than once. -/
inductive Card where
  | minion | magic | artifact
  deriving DecidableEq, Repr

inductive Ability where
  | motherNature | lilith
  deriving DecidableEq, Repr

inductive Move where
  | leave | bottom | summon
  deriving DecidableEq

structure Input where
  ability : Ability
  controller : Bool
  accept : Bool

def owner (i : Input) : Bool :=
  match i.ability with
  | .motherNature => i.controller
  | .lilith => !i.controller

def choose (i : Input) (card : Card) : Move :=
  match i.ability, card with
  | .motherNature, .minion => if i.accept then .summon else .leave
  | .motherNature, _ => .leave
  | .lilith, .minion => .summon
  | .lilith, _ => .bottom

structure Placement where
  card : Card
  owner : Bool
  controller : Bool
  deriving DecidableEq

structure Result where
  book : List Card
  placed : Option Placement
  deriving DecidableEq

def applyMove (i : Input) (card : Card) (tail : List Card) : Move → Result
  | .leave => ⟨card :: tail, none⟩
  | .bottom => ⟨tail ++ [card], none⟩
  | .summon => ⟨tail, some ⟨card, owner i, i.controller⟩⟩

def resolve (i : Input) : List Card → Result
  | [] => ⟨[], none⟩
  | c :: cs => applyMove i c cs (choose i c)

def inventory (r : Result) := r.book ++ r.placed.toList.map Placement.card

theorem move_preserves (i : Input) (card : Card) (tail : List Card) :
    ∀ m, (inventory (applyMove i card tail m)).Perm (card :: tail)
  | .leave => by simp [inventory, applyMove]
  | .bottom => by simp [inventory, applyMove]
  | .summon => List.perm_append_comm (l₁ := tail) (l₂ := [card])

theorem conservation (i : Input) :
    ∀ book, (inventory (resolve i book)).Perm book
  | [] => .nil
  | c :: cs => move_preserves i c cs (choose i c)

theorem decline (controller : Bool) (book : List Card) :
    resolve ⟨.motherNature, controller, false⟩ book = ⟨book, none⟩ :=
  match book with
  | [] => rfl
  | .minion :: _ => rfl
  | .magic :: _ => rfl
  | .artifact :: _ => rfl

theorem lilith_placement (controller accept : Bool) (tail : List Card) :
    resolve ⟨.lilith, controller, accept⟩ (.minion :: tail) =
      ⟨tail, some ⟨.minion, !controller, controller⟩⟩ := rfl

theorem mother_placement (controller : Bool) (tail : List Card) :
    resolve ⟨.motherNature, controller, true⟩ (.minion :: tail) =
      ⟨tail, some ⟨.minion, controller, controller⟩⟩ := rfl

theorem lilith_bottom (controller accept : Bool) (tail : List Card) :
    ∀ card, card ≠ .minion →
      resolve ⟨.lilith, controller, accept⟩ (card :: tail) = ⟨tail ++ [card], none⟩
  | .minion, h => False.elim (h rfl)
  | .magic, _ => rfl
  | .artifact, _ => rfl

end Sorcery.Reveal
