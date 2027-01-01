import Std

/-! One trigger can cause others. This model says when that has to end, when a player can end it,
and when nobody can. -/

namespace Sorcery.Loops

/-- The realm, and the triggers that wait. The first one resolves next. -/
abbrev Moment (σ ε : Type) := σ × List ε

/-- One entry for each choice: the realm after this trigger, and the triggers that it caused. -/
abbrev Rules (σ ε : Type) := σ → ε → List (σ × List ε)

def next {σ ε : Type} (rules : Rules σ ε) : Moment σ ε → List (Moment σ ε)
  | (_, []) => []
  | (s, e :: rest) => (rules s e).map fun after => (after.1, after.2 ++ rest)

/-- `Run rules a n b`: from `a`, the players can resolve `n` triggers and be at `b`. -/
inductive Run {σ ε : Type} (rules : Rules σ ε) : Moment σ ε → Nat → Moment σ ε → Prop where
  | stop (a : Moment σ ε) : Run rules a 0 a
  | go {a b c : Moment σ ε} {n : Nat} : b ∈ next rules a → Run rules b n c → Run rules a (n + 1) c

/-! ### Chains that have to end -/

def cost {ε : Type} (price : ε → Nat) : List ε → Nat
  | [] => 0
  | e :: rest => price e + cost price rest

theorem cost_append {ε : Type} (price : ε → Nat) (xs ys : List ε) :
    cost price (xs ++ ys) = cost price xs + cost price ys := by
  induction xs with
  | nil => simp [cost]
  | cons x xs ih => simp [cost, ih]; omega

/-- While `ok` holds, every trigger keeps it, and uses up something that no trigger gives back. -/
def Paid {σ ε : Type} (rules : Rules σ ε) (ok : σ → Prop) (fuel : σ → Nat) (price : ε → Nat) : Prop :=
  ∀ s e after, ok s → after ∈ rules s e →
    ok after.1 ∧ fuel after.1 + cost price after.2 < fuel s + price e

theorem paid_step {σ ε : Type} {rules : Rules σ ε} {ok : σ → Prop} {fuel : σ → Nat} {price : ε → Nat}
    (paid : Paid rules ok fuel price) {a b : Moment σ ε} (fine : ok a.1) (h : b ∈ next rules a) :
    ok b.1 ∧ fuel b.1 + cost price b.2 < fuel a.1 + cost price a.2 := by
  obtain ⟨s, waiting⟩ := a
  cases waiting with
  | nil => simp [next] at h
  | cons e rest =>
    simp only [next, List.mem_map] at h
    obtain ⟨after, member, rfl⟩ := h
    obtain ⟨kept, spent⟩ := paid s e after fine member
    simp only [cost_append, cost]
    exact ⟨kept, by omega⟩

/-- However the players choose, no more triggers resolve than the realm can pay for. -/
theorem paid_chain_ends {σ ε : Type} {rules : Rules σ ε} {ok : σ → Prop} {fuel : σ → Nat} {price : ε → Nat}
    (paid : Paid rules ok fuel price) {a b : Moment σ ε} {n : Nat} (run : Run rules a n b) (fine : ok a.1) :
    n + (fuel b.1 + cost price b.2) ≤ fuel a.1 + cost price a.2 := by
  induction run with
  | stop => omega
  | go step _ ih =>
    obtain ⟨kept, _⟩ := paid_step paid fine step
    have := ih kept
    omega

/-! ### Chains that nobody can end -/

/-- If every choice from these moments leads to another of them, the chain never ends. -/
theorem trap_never_ends {σ ε : Type} {rules : Rules σ ε} (trap : Moment σ ε → Prop)
    (moves : ∀ a, trap a → next rules a ≠ []) (stays : ∀ a b, trap a → b ∈ next rules a → trap b)
    {a b : Moment σ ε} {n : Nat} (start : trap a) (run : Run rules a n b) : next rules b ≠ [] := by
  induction run with
  | stop a => exact moves a start
  | go step _ ih => exact ih (stays _ _ start step)

theorem trap_goes_on {σ ε : Type} {rules : Rules σ ε} (trap : Moment σ ε → Prop)
    (moves : ∀ a, trap a → next rules a ≠ []) (stays : ∀ a b, trap a → b ∈ next rules a → trap b)
    (n : Nat) : ∀ a, trap a → ∃ b, Run rules a n b := by
  induction n with
  | zero => exact fun a _ => ⟨a, .stop a⟩
  | succ n ih =>
    intro a start
    obtain ⟨b, step⟩ := List.exists_mem_of_ne_nil _ (moves a start)
    obtain ⟨c, run⟩ := ih b (stays a b start step)
    exact ⟨c, .go step run⟩

/-! ### False Idol and Chains of Prometheus

A nearby minion taps, so its opponent draws. That player draws, so their strongest untapped minion taps. -/

structure Minion where
  id : Nat
  owner : Bool
  power : Nat
  nearIdol : Bool
deriving DecidableEq, Repr

inductive Draws where
  | draw (player : Bool)
  | chains (player : Bool)

structure Table where
  untapped : List Minion
  drawn : Bool → Nat

def strongest (untapped : List Minion) (player : Bool) : List Minion :=
  let mine := untapped.filter (·.owner == player)
  mine.filter fun m => mine.all fun other => other.power ≤ m.power

/-- `idols` counts the False Idols that stand together, and `chains` counts the Chains of Prometheus. -/
def drawRules (idols chains : Nat) : Rules Table Draws := fun s e =>
  match e with
  | .draw player =>
    [({ s with drawn := fun p => if p == player then s.drawn p + 1 else s.drawn p },
      List.replicate chains (.chains player))]
  | .chains player =>
    match strongest s.untapped player with
    | [] => [(s, [])]
    | choices => choices.map fun m =>
      ({ s with untapped := s.untapped.erase m },
        List.replicate (if m.nearIdol then idols else 0) (.draw !player))

def drawPrice (chains : Nat) : Draws → Nat
  | .draw _ => chains + 1
  | .chains _ => 1

theorem cost_replicate {ε : Type} (price : ε → Nat) (n : Nat) (e : ε) :
    cost price (List.replicate n e) = n * price e := by
  induction n with
  | zero => simp [cost]
  | succ n ih => simp [List.replicate_succ, cost, ih, Nat.succ_mul]; omega

theorem strongest_untapped {untapped : List Minion} {player : Bool} {m : Minion}
    (h : m ∈ strongest untapped player) : m ∈ untapped := by
  simp only [strongest, List.mem_filter] at h
  exact h.1.1

/-- Each tap needs an untapped minion, so the draws run out. -/
theorem draws_are_paid (idols chains : Nat) :
    Paid (drawRules idols chains) (fun _ => True) (fun s => s.untapped.length * (idols * (chains + 1))) (drawPrice chains) := by
  refine fun s e after _ member => ⟨trivial, ?_⟩
  cases e with
  | draw player =>
    simp only [drawRules, List.mem_singleton] at member
    subst member
    simp only [cost_replicate, drawPrice]
    omega
  | chains player =>
    simp only [drawRules] at member
    split at member
    · simp only [List.mem_singleton] at member
      subst member
      simp [cost, drawPrice]
    · simp only [List.mem_map] at member
      obtain ⟨m, choice, rfl⟩ := member
      have inside := strongest_untapped choice
      have shorter : (s.untapped.erase m).length + 1 = s.untapped.length := by
        have := List.length_erase_of_mem inside
        have := List.length_pos_of_mem inside
        omega
      simp only [cost_replicate, drawPrice, ← shorter, Nat.add_mul, Nat.one_mul]
      have : (if m.nearIdol then idols else 0) * (chains + 1) ≤ idols * (chains + 1) :=
        Nat.mul_le_mul_right _ (by split <;> omega)
      omega

/-! ### Queen of Midland

"After an opponent draws a card, if they have more cards than you, you may draw a card." -/

structure Hands where
  size : Bool → Nat

def behind (h : Hands) (player : Bool) : Nat := h.size (!player) - h.size player

def gap (h : Hands) : Nat := behind h true + behind h false

/-- A trigger is the player who may draw. `queens` counts the Queens that each player controls. -/
def queenRules (queens : Bool → Nat) : Rules Hands Bool := fun h player =>
  if behind h player = 0 then [(h, [])]
  else [(h, []), (⟨fun p => if p == player then h.size p + 1 else h.size p⟩, List.replicate (queens !player) (!player))]

/-- A Queen only catches up, so her draw never gives the other Queens more to answer than the gap that it closes. -/
theorem queens_are_paid (queens : Bool → Nat) :
    Paid (queenRules queens) (fun _ => True) (fun h => gap h * (queens true + queens false)) (fun _ => 1) := by
  refine fun h player after _ member => ⟨trivial, ?_⟩
  simp only [queenRules] at member
  split at member
  · simp only [List.mem_singleton] at member
    subst member
    simp [cost]
  · rename_i lags
    simp only [List.mem_cons, List.mem_singleton, List.not_mem_nil, or_false] at member
    rcases member with rfl | rfl
    · simp [cost]
    · have closes : gap ⟨fun p => if p == player then h.size p + 1 else h.size p⟩ + 1 = gap h := by
        cases player <;> simp [gap, behind] at * <;> omega
      simp only [cost_replicate, ← closes, Nat.add_mul, Nat.one_mul]
      cases player <;> simp <;> omega

/-! ### Rowdy Boys beside a Mask of Mayhem

The Mask makes them attack whenever they can, and they untap after striking Undead. -/

structure Undead where
  life : Nat
  /-- What one strike of the Boys does to it: nothing while Frost Mage's ice protects it. -/
  taken : Nat
deriving DecidableEq, Repr

def strike : List Undead → Nat → List Undead
  | [], _ => []
  | u :: rest, 0 => { u with life := u.life - u.taken } :: rest
  | u :: rest, target + 1 => u :: strike rest target

def survivors (undead : List Undead) (target : Nat) : List Undead :=
  (strike undead target).filter (·.life != 0)

/-- The only trigger is the next attack. -/
def attackRules : Rules (List Undead) Unit := fun undead _ =>
  (List.range undead.length).map fun target =>
    (survivors undead target, if (survivors undead target).isEmpty then [] else [()])

def total (undead : List Undead) : Nat := cost (·.life + 1) undead

theorem filter_costs_less (undead : List Undead) : total (undead.filter (·.life != 0)) ≤ total undead := by
  unfold total
  induction undead with
  | nil => simp [cost]
  | cons u rest ih =>
    simp only [List.filter_cons, cost]
    split <;> (try simp only [cost]) <;> omega

theorem strike_keeps (undead : List Undead) (target : Nat) {u : Undead} (h : u ∈ strike undead target) :
    ∃ before ∈ undead, before.taken = u.taken := by
  induction undead generalizing target with
  | nil => simp [strike] at h
  | cons first rest ih =>
    cases target with
    | zero =>
      rcases List.mem_cons.mp h with rfl | inside
      · exact ⟨first, by simp, rfl⟩
      · exact ⟨u, by simp [inside], rfl⟩
    | succ target =>
      rcases List.mem_cons.mp h with rfl | inside
      · exact ⟨u, by simp, rfl⟩
      · obtain ⟨before, member, same⟩ := ih target inside
        exact ⟨before, by simp [member], same⟩

/-- Boys that hurt every Undead run out of them. -/
theorem attacks_are_paid :
    Paid attackRules (fun undead => ∀ u ∈ undead, 0 < u.taken) total (fun _ => 1) := by
  intro undead e after hurt member
  simp only [attackRules, List.mem_map, List.mem_range] at member
  obtain ⟨target, inside, rfl⟩ := member
  constructor
  · intro u survives
    obtain ⟨before, member, same⟩ := strike_keeps undead target (List.mem_filter.mp survives).1
    exact same ▸ hurt before member
  have less : total (survivors undead target) < total undead := by
    clear e
    unfold survivors
    induction undead generalizing target with
    | nil => simp at inside
    | cons u rest ih =>
      cases target with
      | zero =>
        have := filter_costs_less rest
        have := hurt u (by simp)
        unfold total at *
        simp only [strike, List.filter_cons, cost]
        split
        · rename_i alive
          simp only [bne_iff_ne, ne_eq] at alive
          simp only [cost]
          omega
        · omega
      | succ target =>
        have := ih (fun v member => hurt v (List.mem_cons_of_mem _ member)) target (by simpa using inside)
        unfold total at *
        simp only [strike, List.filter_cons, cost]
        split <;> (try simp only [cost]) <;> omega
  have one : cost (fun _ : Unit => 1) (if (survivors undead target).isEmpty then [] else [()]) ≤ 1 := by
    split <;> simp [cost]
  dsimp only
  omega

theorem unhurt_survives {undead : List Undead} {u : Undead} (h : u ∈ undead) (unhurt : u.taken = 0)
    (alive : u.life ≠ 0) (target : Nat) : u ∈ survivors undead target := by
  refine List.mem_filter.mpr ⟨?_, by simpa using alive⟩
  induction undead generalizing target with
  | nil => simp at h
  | cons first rest ih =>
    cases target with
    | zero =>
      rcases List.mem_cons.mp h with rfl | inside
      · obtain ⟨life, taken⟩ := u
        subst unhurt
        simp [strike]
      · simp [strike, inside]
    | succ target =>
      rcases List.mem_cons.mp h with rfl | inside
      · simp [strike]
      · simp [strike, ih inside target]

/-- One Undead that the Boys can't hurt is enough: they have to attack for ever, and the turn can't end. -/
theorem an_unhurt_undead_keeps_them_fighting {undead : List Undead} {u : Undead} (h : u ∈ undead)
    (unhurt : u.taken = 0) (alive : u.life ≠ 0) {b : Moment (List Undead) Unit} {n : Nat}
    (run : Run attackRules (undead, [()]) n b) : next attackRules b ≠ [] := by
  refine trap_never_ends (fun a => u ∈ a.1 ∧ a.2 = [()]) ?_ ?_ ⟨h, rfl⟩ run
  · rintro ⟨undead, waiting⟩ ⟨member, rfl⟩
    have : undead ≠ [] := List.ne_nil_of_mem member
    simpa [next, attackRules, List.range_eq_nil] using this
  · rintro ⟨undead, waiting⟩ b ⟨member, rfl⟩ step
    simp only [next, attackRules, List.map_map, List.mem_map, Function.comp] at step
    obtain ⟨target, _, rfl⟩ := step
    have stays := unhurt_survives member unhurt alive target
    have some : (survivors undead target).isEmpty = false := by
      cases same : survivors undead target with
      | nil => simp [same] at stays
      | cons => rfl
    exact ⟨stays, by simp [some]⟩

/-! ### Sold-out Cemetery

"Whenever Undead enter this site, push another Undead here away one step." -/

structure Ground where
  cemetery : Nat → Bool
  /-- Where a push from this square can go. -/
  steps : Nat → List Nat

/-- Where each Undead is. -/
abbrev Places := List (Nat × Nat)

def moveTo (places : Places) (id sq : Nat) : Places :=
  places.map fun p => if p.1 == id then (id, sq) else p

def pushes (ground : Ground) (places : Places) (sq entrant : Nat) : List (Nat × Nat) :=
  (places.filter fun p => p.2 == sq && p.1 != entrant).bind fun p => (ground.steps sq).map fun to => (p.1, to)

/-- A trigger is a Cemetery's square and the Undead that entered. -/
def pushRules (ground : Ground) : Rules Places (Nat × Nat) := fun places (sq, entrant) =>
  match pushes ground places sq entrant with
  | [] => [(places, [])]
  | choices => choices.map fun (id, to) =>
    (moveTo places id to, if ground.cemetery to then [(to, id)] else [])

theorem mem_pushes {ground : Ground} {places : Places} {sq entrant id to : Nat} :
    (id, to) ∈ pushes ground places sq entrant ↔
      (id, sq) ∈ places ∧ id ≠ entrant ∧ to ∈ ground.steps sq := by
  simp only [pushes, List.mem_bind, List.mem_filter, List.mem_map, Bool.and_eq_true, beq_iff_eq,
    bne_iff_ne, ne_eq, Prod.mk.injEq, Prod.exists]
  constructor
  · rintro ⟨a, b, ⟨inside, rfl, other⟩, t, step, rfl, rfl⟩
    exact ⟨inside, other, step⟩
  · rintro ⟨inside, other, step⟩
    exact ⟨id, sq, ⟨inside, rfl, other⟩, to, step, rfl, rfl⟩

/-- A push to a square without a Cemetery ends the chain. -/
theorem a_way_out_ends (ground : Ground) (places : Places) (sq entrant id to : Nat)
    (other : (id, sq) ∈ places) (not_it : id ≠ entrant) (step : to ∈ ground.steps sq)
    (free : ground.cemetery to = false) :
    (moveTo places id to, []) ∈ next (pushRules ground) (places, [(sq, entrant)]) := by
  have choice : (id, to) ∈ pushes ground places sq entrant := mem_pushes.mpr ⟨other, not_it, step⟩
  simp only [next, pushRules, List.append_nil, List.mem_map]
  refine ⟨(moveTo places id to, []), ?_, rfl⟩
  split
  · rename_i none
    simp [none] at choice
  · exact List.mem_map.mpr ⟨(id, to), choice, by simp [free]⟩

theorem mem_moveTo {places : Places} {id to : Nat} {p : Nat × Nat} :
    p ∈ moveTo places id to ↔ (p ∈ places ∧ p.1 ≠ id) ∨ (p = (id, to) ∧ ∃ q ∈ places, q.1 = id) := by
  simp only [moveTo, List.mem_map, beq_iff_eq]
  constructor
  · rintro ⟨q, inside, rfl⟩
    split
    · rename_i same
      exact .inr ⟨rfl, q, inside, same⟩
    · rename_i other
      exact .inl ⟨inside, other⟩
  · rintro (⟨inside, other⟩ | ⟨rfl, q, inside, same⟩)
    · exact ⟨p, inside, by simp [other]⟩
    · exact ⟨q, inside, by simp [same]⟩

/-- Somebody is on every Cemetery, and somebody else is where the last Undead entered. -/
def Full (ground : Ground) (a : Moment Places (Nat × Nat)) : Prop :=
  ∃ sq entrant other, a.2 = [(sq, entrant)] ∧ ground.cemetery sq = true ∧
    (entrant, sq) ∈ a.1 ∧ (other, sq) ∈ a.1 ∧ other ≠ entrant ∧
    (∀ p ∈ a.1, ∀ q ∈ a.1, p.1 = q.1 → p.2 = q.2) ∧
    ∀ c, ground.cemetery c = true → ∃ id, (id, c) ∈ a.1

/-- Cemeteries that lead only to one another, with one more Undead than there are Cemeteries, never stop. -/
theorem full_cemeteries_never_end (ground : Ground)
    (walled : ∀ sq, ground.cemetery sq = true → ground.steps sq ≠ [] ∧
      ∀ to ∈ ground.steps sq, ground.cemetery to = true ∧ to ≠ sq)
    {a b : Moment Places (Nat × Nat)} {n : Nat} (full : Full ground a)
    (run : Run (pushRules ground) a n b) : next (pushRules ground) b ≠ [] := by
  refine trap_never_ends (Full ground) ?_ ?_ full run
  · rintro ⟨places, waiting⟩ ⟨sq, entrant, other, rfl, _⟩
    simp only [next, pushRules, ne_eq, List.map_eq_nil]
    split <;> simp_all
  · rintro ⟨places, waiting⟩ b ⟨sq, entrant, other, rfl, here, inside, beside, differ, single, filled⟩ member
    obtain ⟨step, leads⟩ := walled sq here
    simp only [next, pushRules, List.append_nil, List.mem_map] at member
    obtain ⟨after, choice, rfl⟩ := member
    split at choice
    · rename_i none
      obtain ⟨to, reach⟩ := List.exists_mem_of_ne_nil _ step
      have : (other, to) ∈ pushes ground places sq entrant := mem_pushes.mpr ⟨beside, differ, reach⟩
      simp [none] at this
    · simp only [List.mem_map, Prod.exists] at choice
      obtain ⟨id, to, pushed, rfl⟩ := choice
      obtain ⟨was, not_it, reach⟩ := mem_pushes.mp pushed
      obtain ⟨there, apart⟩ := leads to reach
      -- Whoever holds another square isn't the one that was pushed from here.
      have stays : ∀ q c, (q, c) ∈ places → c ≠ sq → (q, c) ∈ moveTo places id to := by
        intro q c at_c elsewhere
        refine mem_moveTo.mpr (.inl ⟨at_c, ?_⟩)
        rintro rfl
        exact elsewhere (single _ at_c _ was rfl)
      obtain ⟨host, at_to⟩ := filled to there
      refine ⟨to, id, host, by simp [there], there, ?_, stays host to at_to apart, ?_, ?_, ?_⟩
      · exact mem_moveTo.mpr (.inr ⟨rfl, _, was, rfl⟩)
      · rintro rfl
        exact apart (single _ at_to _ was rfl)
      · intro p hp q hq same
        rcases mem_moveTo.mp hp with ⟨p_in, p_other⟩ | ⟨rfl, _⟩ <;>
          rcases mem_moveTo.mp hq with ⟨q_in, q_other⟩ | ⟨rfl, _⟩
        · exact single p p_in q q_in same
        · exact absurd same p_other
        · exact absurd same.symm q_other
        · rfl
      · intro c grave
        by_cases at_sq : c = sq
        · subst at_sq
          exact ⟨entrant, mem_moveTo.mpr (.inl ⟨inside, fun h => not_it h.symm⟩)⟩
        · obtain ⟨q, at_c⟩ := filled c grave
          exact ⟨q, stays q c at_c at_sq⟩

end Sorcery.Loops
