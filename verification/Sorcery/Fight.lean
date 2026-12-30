import Std

/-!
A fight, from the Codex entries "Strike", "Lance", "Lethal" and "Ward".
Units that strike first do so together, then everyone who is still alive and
has not struck does so together. The attacker is the first fighter.
-/
namespace Sorcery.Fight

structure Fighter where
  power : Nat
  /-- Damage still needed to kill it. Zero means it is dead. -/
  health : Nat
  first : Bool := false
  lances : Nat := 0
  lethal : Bool := false
  ward : Bool := false
  /-- Its strike damage against units heals its controller. -/
  heals : Bool := false
  /-- Uses of "the next time they strike a unit this turn, the damage heals you". -/
  gifts : Nat := 0
  struck : Bool := false
  deriving Repr, BEq, DecidableEq

structure State where
  attacker : Fighter
  others : List Fighter
  /-- Uses of "the next time an ally strikes a unit, it deals double damage". -/
  doublings : Nat × Nat := (0, 0)
  healed : Nat × Nat := (0, 0)
  deriving Repr, BEq, DecidableEq

structure Blow where
  amount : Nat
  lethal : Bool
  /-- How many effects heal the striker's side for this damage. -/
  heals : Nat
  deriving Repr, BEq, DecidableEq

def total (amounts : List Nat) : Nat := amounts.foldr (· + ·) 0

/-- Every way to divide `power` among `count` units, using all of it. -/
def splits : Nat → Nat → List (List Nat)
  | 0, 0 => [[]]
  | 0, _ + 1 => []
  | count + 1, power =>
    (List.range (power + 1)).bind fun n => (splits count (power - n)).map (n :: ·)

theorem mem_splits {count power : Nat} {split : List Nat} :
    split ∈ splits count power ↔ split.length = count ∧ total split = power := by
  induction count generalizing power split with
  | zero => cases power <;> cases split <;> simp [splits, total]
  | succ count ih =>
    cases split with
    | nil => simp [splits]
    | cons n rest =>
      simp only [splits, List.mem_bind, List.mem_range, List.mem_map, List.cons.injEq, ih]
      have cons : total (n :: rest) = n + total rest := rfl
      simp only [cons, List.length_cons]
      constructor
      · rintro ⟨m, hm, r, ⟨hl, ht⟩, rfl, rfl⟩
        omega
      · rintro ⟨hl, ht⟩
        exact ⟨n, by omega, rest, ⟨by omega, by omega⟩, rfl, rfl⟩

def Fighter.strikes (f : Fighter) (firstPass : Bool) : Bool :=
  decide (0 < f.health) && !f.struck && (!firstPass || f.first || decide (0 < f.lances))

def Fighter.blow (f : Fighter) (amount : Nat) : Blow :=
  { amount, lethal := f.lethal, heals := f.heals.toNat + f.gifts }

/-- Each Lance adds one point. With d doubles, a point added before k of
them contributes 2^k. Choosing k independently for each Lance represents
all orders, including several additions between the same two doubles. -/
def amounts (power doubles : Nat) : Nat → List Nat
  | 0 => [power * 2 ^ doubles]
  | n + 1 => (amounts power doubles n).bind fun base =>
      (List.range (doubles + 1)).map fun k => base + 2 ^ k

private def combinations {α : Type} : List (List α) → List (List α)
  | [] => [[]]
  | options :: rest =>
      let tails := combinations rest
      options.bind fun head => tails.map (head :: ·)

/-- Split the base power and the available Lances independently. A bonus can
go to a recipient with no base power. The striker orders each hit independently. -/
def strikeSplits (f : Fighter) (count doubles : Nat) : List (List Nat) :=
  if doubles = 0 then splits count (f.power + f.lances)
  else ((splits count f.power).bind fun base =>
    (splits count f.lances).bind fun bonus =>
      combinations ((base.zip bonus).map fun (p, n) => amounts p doubles n)).eraseDups

def retaliation (fighters : List Fighter) (doubles : Nat) : List (List Blow) :=
  combinations (fighters.map fun f => (amounts f.power doubles f.lances).eraseDups.map f.blow)

/-- All blows of one pass land at once. A ward stops every one of them. -/
def Fighter.land (f : Fighter) (blows : List Blow) : Fighter :=
  let damage := total (blows.map (·.amount))
  if damage = 0 then f
  else if f.ward then { f with ward := false }
  else if blows.any fun b => b.lethal && decide (0 < b.amount) then { f with health := 0 }
  else { f with health := f.health - damage }

def Fighter.heal (f : Fighter) (blows : List Blow) : Nat :=
  if f.ward then 0 else total (blows.map fun b => b.amount * b.heals)

/-- Striking a unit breaks its lances and uses up its gifts, even if no damage gets through. -/
def Fighter.after (f : Fighter) (strikes : Bool) : Fighter :=
  if strikes then { f with struck := true, lances := 0, gifts := 0 } else f

/-- `split` divides the attacker's blow among the living, in order. -/
def deal : List Fighter → List Nat → List (Fighter × Nat)
  | [], _ => []
  | f :: rest, split =>
    if f.health = 0 then (f, 0) :: deal rest split
    else (f, split.headD 0) :: deal rest split.tail

def pass (firstPass : Bool) (s : State) (split : List Nat) (received : List Blow) : State :=
  let attacks := s.attacker.strikes firstPass
  let dealt := deal s.others split
  { attacker := (s.attacker.land received).after attacks
    others := dealt.map fun (f, n) =>
      (if attacks then f.land [s.attacker.blow n] else f).after (f.strikes firstPass)
    doublings := (if attacks then 0 else s.doublings.1, if received.isEmpty then s.doublings.2 else 0)
    healed :=
      (s.healed.1 + (if attacks then
          total (dealt.map fun (f, n) => f.heal [s.attacker.blow n]) else 0),
       s.healed.2 + s.attacker.heal received) }

def State.over (s : State) : Bool := s.attacker.health == 0 || s.others.all (·.health == 0)

def step (firstPass : Bool) (s : State) : List State :=
  if s.over then [s]
  else
    let back := retaliation (s.others.filter (·.strikes firstPass)) s.doublings.2
    let attacks := if s.attacker.strikes firstPass then
      strikeSplits s.attacker (s.others.filter (·.health != 0)).length s.doublings.1
    else [[]]
    attacks.bind fun split => back.map (pass firstPass s split)

def fight (s : State) : List State := (step true s).bind (step false)

/-! ## Properties -/

/-- Every bonus occurs once, scaled by precisely the doubles applied after it. -/
theorem mem_amounts {power doubles lances damage : Nat} :
    damage ∈ amounts power doubles lances ↔
    ∃ later : List Nat, later.length = lances ∧ (∀ k ∈ later, k ≤ doubles) ∧
      damage = power * 2 ^ doubles + total (later.map fun k => 2 ^ k) := by
  induction lances generalizing damage with
  | zero => simp [amounts, total]
  | succ n ih =>
    simp only [amounts, List.mem_bind, ih, List.mem_map, List.mem_range, Nat.lt_succ_iff]
    constructor
    · rintro ⟨_, ⟨xs, hl, hk, rfl⟩, k, h, rfl⟩
      refine ⟨k :: xs, ?_⟩
      simpa [hl, h, total, Nat.add_assoc, Nat.add_comm, Nat.add_left_comm] using hk
    · rintro ⟨_ | ⟨k, xs⟩, hl, hk, rfl⟩
      · cases hl
      simp at hl hk
      refine ⟨_, ⟨xs, hl, hk.2, rfl⟩, k, hk.1, ?_⟩
      simp [total, Nat.add_assoc, Nat.add_comm, Nat.add_left_comm]

theorem total_perm {a b : List Nat} (h : a.Perm b) : total a = total b := by
  induction h with
  | nil => rfl
  | cons _ _ ih => simp only [total, List.foldr_cons] at ih ⊢; omega
  | swap => simp only [total, List.foldr_cons]; omega
  | trans _ _ ih₁ ih₂ => exact ih₁.trans ih₂

theorem any_perm {α : Type} (p : α → Bool) {a b : List α} (h : a.Perm b) : a.any p = b.any p := by
  rw [Bool.eq_iff_iff, List.any_eq_true, List.any_eq_true]
  exact ⟨fun ⟨x, hx, hp⟩ => ⟨x, h.mem_iff.mp hx, hp⟩, fun ⟨x, hx, hp⟩ => ⟨x, h.mem_iff.mpr hx, hp⟩⟩

/-- Simultaneous: the order in which the engine visits strikers cannot matter. -/
theorem land_perm (f : Fighter) {a b : List Blow} (h : a.Perm b) : f.land a = f.land b := by
  simp only [Fighter.land, total_perm (h.map _), any_perm _ h]

/-- One ward stops the whole pass, however many units strike. -/
theorem ward_stops_all (f : Fighter) (blows : List Blow) (warded : f.ward = true) :
    (f.land blows).health = f.health ∧ f.heal blows = 0 := by
  simp only [Fighter.land, Fighter.heal, warded, if_true]
  split <;> simp

theorem zero_is_not_damage (f : Fighter) (blows : List Blow)
    (none : total (blows.map (·.amount)) = 0) : f.land blows = f := by
  simp [Fighter.land, none]

theorem lethal_kills (f : Fighter) (b : Blow) (more : List Blow) (bare : f.ward = false)
    (lethal : b.lethal = true) (some : 0 < b.amount) : (f.land (b :: more)).health = 0 := by
  have : ¬ total ((b :: more).map (·.amount)) = 0 := by
    simp only [List.map_cons, total, List.foldr_cons]; omega
  simp only [Fighter.land, if_neg this, bare]
  simp [lethal, some]

/-- Whoever dies in the first pass never strikes, and nobody strikes twice. -/
theorem dead_do_not_strike (f : Fighter) (firstPass : Bool) (dead : f.health = 0) :
    f.strikes firstPass = false := by simp [Fighter.strikes, dead]

theorem strikes_once (f : Fighter) (firstPass : Bool) :
    (f.after true).strikes firstPass = false := by simp [Fighter.after, Fighter.strikes]

theorem lance_spent (f : Fighter) : (f.after true).lances = 0 := rfl

theorem land_never_heals (f : Fighter) (blows : List Blow) : (f.land blows).health ≤ f.health := by
  simp only [Fighter.land]
  split
  · exact Nat.le_refl _
  · split
    · exact Nat.le_refl _
    · split
      · exact Nat.zero_le _
      · exact Nat.sub_le _ _

/-- Without a first striker the first pass changes nothing. -/
theorem no_first_strikes (s : State) (a : s.attacker.strikes true = false)
    (b : s.others.filter (·.strikes true) = []) : step true s = [s] := by
  have quiet : ∀ f ∈ s.others, f.strikes true = false := by
    intro f hf
    cases e : f.strikes true with
    | false => rfl
    | true =>
      have : f ∈ s.others.filter (·.strikes true) := List.mem_filter.mpr ⟨hf, e⟩
      simp [b] at this
  have same : ∀ fs : List Fighter, (∀ f ∈ fs, f.strikes true = false) →
      ((deal fs []).map fun (f, _) => f.after (f.strikes true)) = fs := by
    intro fs
    induction fs with
    | nil => intro _; rfl
    | cons f rest ih =>
      intro h
      have hf := h f (List.mem_cons_self _ _)
      have hr := ih fun g hg => h g (List.mem_cons_of_mem _ hg)
      simp only [deal]
      split <;> simp only [List.map_cons, List.tail_nil, hf, hr] <;> rfl
  simp only [step, a]
  split
  · rfl
  · simp [b, retaliation, combinations, pass, a, same _ quiet, Fighter.land, Fighter.heal, total]
    rfl

end Sorcery.Fight
