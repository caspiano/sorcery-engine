import Std

/-!
One instance of damage, from the Codex entry "Damage". The active player applies
all of their modifiers in any order, then the other player does. Prevention
follows in the same way. A redirection is a modifier. Geometry, silence and
control are resolved beforehand: `reach` lists the units an effect applies to.
-/
namespace Sorcery.Damage

inductive Op
  | raise (n : Nat) | times (n : Nat) | least (n : Nat) | most (n : Nat)
  deriving Repr, BEq, DecidableEq

def Op.eval : Op → Nat → Nat
  | .raise n, x => x + n
  | .times n, x => x * n
  | .least n, x => max x n
  | .most n, x => min x n

inductive Act
  | amount (op : Op)
  /-- This unit takes the damage instead. -/
  | take (unit : Nat) (optional : Bool)
  | less (n : Nat)
  | immune
  /-- Prevent all of it and use up the source. -/
  | shield
  deriving Repr, BEq, DecidableEq

structure Source where
  id : Nat
  owner : Nat
  act : Act
  reach : List Nat
  deriving Repr, BEq, DecidableEq

structure Hit where
  unit : Nat
  amount : Nat
  spent : List Nat := []
  deriving Repr, BEq, DecidableEq

def Source.optional (s : Source) : Bool :=
  match s.act with
  | .take _ o => o
  | _ => false

def Source.applies (s : Source) (player : Nat) (h : Hit) : Bool :=
  s.owner == player && decide (0 < h.amount) && s.reach.contains h.unit
    && (match s.act with | .take u _ => u != h.unit | _ => true)

def Source.apply (s : Source) (h : Hit) : Hit :=
  match s.act with
  | .amount op => { h with amount := op.eval h.amount }
  | .take u _ => { h with unit := u }
  | .less n => { h with amount := h.amount - n }
  | .immune => { h with amount := 0 }
  | .shield => { h with amount := 0, spent := s.id :: h.spent }

/-- Each source paired with the sources left once it has been used. -/
def picks : List Source → List (Source × List Source)
  | [] => []
  | s :: rest => (s, rest) :: (picks rest).map fun (t, left) => (t, s :: left)

theorem picks_length {s : Source} {left all : List Source} (h : (s, left) ∈ picks all) :
    left.length + 1 = all.length := by
  induction all generalizing s left with
  | nil => simp [picks] at h
  | cons x rest ih =>
    simp only [picks, List.mem_cons, Prod.mk.injEq, List.mem_map, Prod.exists] at h
    rcases h with ⟨_, rfl⟩ | ⟨t, l, ht, _, rfl⟩
    · rfl
    · simp [ih ht]

theorem exists_pick {s : Source} {all : List Source} (h : s ∈ all) : ∃ left, (s, left) ∈ picks all := by
  induction all with
  | nil => simp at h
  | cons x rest ih =>
    simp only [picks, List.mem_cons, Prod.mk.injEq, List.mem_map, Prod.exists]
    cases h with
    | head => exact ⟨rest, .inl ⟨rfl, rfl⟩⟩
    | tail _ h =>
      obtain ⟨left, pick⟩ := ih h
      exact ⟨x :: left, .inr ⟨s, left, pick, rfl, rfl⟩⟩

theorem picks_mem {s : Source} {left all : List Source} (h : (s, left) ∈ picks all) :
    s ∈ all ∧ ∀ t ∈ left, t ∈ all := by
  induction all generalizing left with
  | nil => simp [picks] at h
  | cons x rest ih =>
    simp only [picks, List.mem_cons, Prod.mk.injEq, List.mem_map, Prod.exists] at h
    rcases h with ⟨rfl, rfl⟩ | ⟨t, l, pick, rfl, rfl⟩
    · exact ⟨List.mem_cons_self _ _, fun _ => List.mem_cons_of_mem _⟩
    · have ⟨mem, sub⟩ := ih pick
      refine ⟨List.mem_cons_of_mem _ mem, fun u hu => ?_⟩
      cases hu with
      | head => exact List.mem_cons_self _ _
      | tail _ hu => exact List.mem_cons_of_mem _ (sub u hu)

/-- `Turn player before sources after`: one player's complete turn at the damage. -/
inductive Turn (player : Nat) : Hit → List Source → Hit → Prop where
  | stop {h : Hit} {sources : List Source}
      (done : ∀ s ∈ sources, s.applies player h = true → s.optional = true) :
      Turn player h sources h
  | use {h after : Hit} {sources left : List Source} {s : Source}
      (pick : (s, left) ∈ picks sources) (applies : s.applies player h = true)
      (rest : Turn player (s.apply h) left after) : Turn player h sources after

/-- Every result of one player's turn. Fuel is the number of unused sources. -/
def turnAux (player : Nat) : Nat → Hit → List Source → List Hit
  | 0, h, _ => [h]
  | fuel + 1, h, sources =>
    let usable := (picks sources).filter fun (s, _) => s.applies player h
    let stop := if sources.all fun s => !s.applies player h || s.optional then [h] else []
    stop ++ usable.bind fun (s, left) => turnAux player fuel (s.apply h) left

def turn (player : Nat) (sources : List Source) (h : Hit) : List Hit :=
  turnAux player sources.length h sources

theorem mem_turnAux {player : Nat} {sources : List Source} {h after : Hit} :
    after ∈ turnAux player sources.length h sources ↔ Turn player h sources after := by
  constructor
  · intro mem
    generalize len : sources.length = fuel at mem
    induction fuel generalizing h sources with
    | zero =>
      have empty : sources = [] := List.eq_nil_of_length_eq_zero len
      subst empty
      simp [turnAux] at mem
      subst mem
      exact .stop (by simp)
    | succ fuel ih =>
      simp only [turnAux, List.mem_append, List.mem_bind, List.mem_filter, Prod.exists] at mem
      rcases mem with stop | ⟨s, left, ⟨pick, applies⟩, rest⟩
      · split at stop
        · rename_i all
          simp at stop
          subst stop
          refine .stop fun s hs happ => ?_
          have := List.all_eq_true.mp all s hs
          simpa [happ] using this
        · simp at stop
      · have := picks_length pick
        exact .use pick applies (ih (by omega) rest)
  · intro valid
    induction valid with
    | @stop h sources done =>
      cases sources with
      | nil => simp [turnAux]
      | cons s rest =>
        simp only [List.length_cons, turnAux, List.mem_append]
        left
        have all : ((s :: rest).all fun s => !s.applies player h || s.optional) = true := by
          rw [List.all_eq_true]
          intro t ht
          cases happ : t.applies player h with
          | false => simp
          | true => simp [done t ht happ]
        simp [all]
    | @use h after sources left s pick applies _ ih =>
      have len := picks_length pick
      rw [← len]
      simp only [turnAux, List.mem_append, List.mem_bind, List.mem_filter, Prod.exists]
      exact .inr ⟨s, left, ⟨pick, applies⟩, ih⟩

/-- Some order always completes, so the engine can never be left without a reply. -/
theorem turn_ne_nil (player : Nat) (sources : List Source) (h : Hit) : turn player sources h ≠ [] := by
  unfold turn
  generalize len : sources.length = fuel
  induction fuel generalizing h sources with
  | zero => simp [turnAux]
  | succ fuel ih =>
    simp only [turnAux]
    split
    · simp
    · rename_i blocked
      have ⟨s, hs, hsome⟩ : ∃ s, s ∈ sources ∧ ¬(!s.applies player h || s.optional) = true :=
        Classical.byContradiction fun none => blocked <| List.all_eq_true.mpr fun s hs =>
          Classical.byContradiction fun bad => none ⟨s, hs, bad⟩
      have applies : s.applies player h = true := by
        cases e : s.applies player h <;> simp [e] at hsome ⊢
      obtain ⟨left, pick⟩ := exists_pick hs
      have len' := picks_length pick
      obtain ⟨out, hout⟩ := List.exists_mem_of_ne_nil _ (ih left (s.apply h) (by omega))
      intro nil
      have : out ∈ ([] : List Hit) := by
        rw [← nil]
        simp only [List.mem_append, List.mem_bind, List.mem_filter, Prod.exists]
        exact .inr ⟨s, left, ⟨pick, applies⟩, hout⟩
      simp at this

/-- Both steps for both players, active player first in each. -/
def resolve (active : Nat) (modifiers preventions : List Source) (h : Hit) : List Hit :=
  (turn active modifiers h).bind fun h =>
    (turn (1 - active) modifiers h).bind fun h =>
      (turn active preventions h).bind fun h => turn (1 - active) preventions h

/-! ## Prevention -/

def Source.prevents (s : Source) : Bool :=
  match s.act with
  | .less _ | .immune | .shield => true
  | _ => false

theorem prevention_never_adds {player : Nat} {sources : List Source} {h after : Hit}
    (valid : Turn player h sources after) (only : ∀ s ∈ sources, s.prevents = true) :
    after.amount ≤ h.amount ∧ after.unit = h.unit := by
  induction valid with
  | stop => exact ⟨Nat.le_refl _, rfl⟩
  | @use h after sources left s pick _ _ ih =>
    have ⟨mem, sub⟩ := picks_mem pick
    have bound := ih fun t ht => only t (sub t ht)
    have kind := only s mem
    cases act : s.act <;> simp [Source.prevents, act] at kind <;>
      simp [Source.apply, act] at bound ⊢ <;> omega

/-- A shield is used up only when damage remains for it to stop, and then
    nothing gets through. -/
theorem zero_applies_nothing {player : Nat} {sources : List Source} {h after : Hit}
    (valid : Turn player h sources after) (zero : h.amount = 0) : after = h := by
  cases valid with
  | stop => rfl
  | use _ applies _ => simp [Source.applies, zero] at applies

/-! ## The shortcut the engine uses instead of asking -/

theorem eval_mono (op : Op) {a b : Nat} (h : a ≤ b) : op.eval a ≤ op.eval b := by
  cases op with
  | raise n => simp [Op.eval]; omega
  | times n => exact Nat.mul_le_mul_right n h
  | least n => simp only [Op.eval]; omega
  | most n => simp only [Op.eval]; omega

inductive Order : List Op → List Op → Prop where
  | nil : Order [] []
  | pick {op : Op} {before after rest : List Op} (tail : Order (before ++ after) rest) :
      Order (before ++ op :: after) (op :: rest)

def splits : List Op → List (Op × List Op)
  | [] => []
  | op :: rest => (op, rest) :: (splits rest).map fun (o, left) => (o, op :: left)

/-- Least and greatest result, extending only the extremes of each partial order. -/
def extremes : Nat → List Op → Nat × Nat → Nat × Nat
  | 0, _, range => range
  | fuel + 1, ops, (low, high) =>
    match splits ops with
    | [] => (low, high)
    | (op, left) :: more =>
      more.foldl (init := extremes fuel left (op.eval low, op.eval high)) fun best (o, l) =>
        let next := extremes fuel l (o.eval low, o.eval high)
        (min best.1 next.1, max best.2 next.2)

theorem foldl_bounds {α : Type} (f : α → Nat × Nat) (items : List α) (init : Nat × Nat) :
    let out := items.foldl (init := init) fun best a => (min best.1 (f a).1, max best.2 (f a).2)
    (out.1 ≤ init.1 ∧ init.2 ≤ out.2) ∧ ∀ a ∈ items, out.1 ≤ (f a).1 ∧ (f a).2 ≤ out.2 := by
  induction items generalizing init with
  | nil => simp
  | cons a rest ih =>
    simp only [List.foldl_cons]
    have step := ih (min init.1 (f a).1, max init.2 (f a).2)
    simp only at step
    refine ⟨⟨?_, ?_⟩, ?_⟩
    · omega
    · omega
    · intro b hb
      cases hb with
      | head => exact ⟨by omega, by omega⟩
      | tail _ hb => exact step.2 b hb

theorem splits_spec {op : Op} {before after : List Op} :
    (op, before ++ after) ∈ splits (before ++ op :: after) := by
  induction before with
  | nil => simp [splits]
  | cons x rest ih =>
    simp only [List.cons_append, splits, List.mem_cons, List.mem_map, Prod.exists]
    exact .inr ⟨op, rest ++ after, ih, rfl⟩

/-- Every order lands inside the computed range. If its ends agree, the
    engine is right not to ask. -/
theorem extremes_cover {ops order : List Op} (valid : Order ops order) {x low high : Nat}
    (lower : low ≤ x) (upper : x ≤ high) :
    (extremes ops.length ops (low, high)).1 ≤ order.foldl (fun a op => op.eval a) x
      ∧ order.foldl (fun a op => op.eval a) x ≤ (extremes ops.length ops (low, high)).2 := by
  induction valid generalizing x low high with
  | nil => exact ⟨lower, upper⟩
  | @pick op before after rest _ ih =>
    have len : (before ++ op :: after).length = (before ++ after).length + 1 := by
      simp; omega
    have mem := @splits_spec op before after
    have inner := ih (eval_mono op lower) (eval_mono op upper)
    rw [len]
    simp only [List.foldl_cons, extremes]
    split
    · rename_i empty; simp [empty] at mem
    · rename_i first left more eq
      have cover := foldl_bounds
        (fun a : Op × List Op => extremes (before ++ after).length a.2 (a.1.eval low, a.1.eval high))
        more (extremes (before ++ after).length left (first.eval low, first.eval high))
      simp only at cover
      rw [eq] at mem
      cases mem with
      | head => exact ⟨Nat.le_trans cover.1.1 inner.1, Nat.le_trans inner.2 cover.1.2⟩
      | tail _ mem =>
        have here := cover.2 _ mem
        exact ⟨Nat.le_trans here.1 inner.1, Nat.le_trans inner.2 here.2⟩

theorem equal_extremes_fix_the_result {ops order : List Op} (valid : Order ops order) (x : Nat)
    (same : (extremes ops.length ops (x, x)).1 = (extremes ops.length ops (x, x)).2) :
    order.foldl (fun a op => op.eval a) x = (extremes ops.length ops (x, x)).1 := by
  have := extremes_cover valid (Nat.le_refl x) (Nat.le_refl x)
  omega

end Sorcery.Damage
