import Std

/-!
What happens when minions enter together: their Genesis abilities and the sites
that react to them are all triggered at once. RB26.10 p. 31, Triggered
Abilities: each player orders their own, and the non-active player's resolve
first. Everything a trigger causes finishes before the next one starts.
-/
namespace Sorcery.EntryWindow

structure Entrant where
  id : Nat
  player : Nat
  /-- `some none` is a Genesis that kills nobody. -/
  genesis : Option (Option Nat)
  /-- Who controls the reacting site it entered, if there is one. -/
  site : Option Nat
  deriving Repr, DecidableEq

inductive Trigger
  | genesis (id : Nat) (kills : Option Nat)
  | site (id : Nat)
  deriving Repr, DecidableEq

def Trigger.entrant : Trigger → Nat
  | .genesis id _ | .site id => id

inductive Event
  | genesis (id : Nat)
  | site (id : Nat)
  | death (id : Nat)
  deriving Repr, DecidableEq

def triggers (entrants : List Entrant) (player : Nat) : List Trigger :=
  entrants.bind fun e =>
    (match e.genesis with
      | some kills => if e.player = player then [.genesis e.id kills] else []
      | none => [])
    ++ (if e.site = some player then [.site e.id] else [])

def insertions (a : α) : List α → List (List α)
  | [] => [[a]]
  | b :: rest => (a :: b :: rest) :: (insertions a rest).map (b :: ·)

def orders : List α → List (List α)
  | [] => [[]]
  | a :: rest => (orders rest).bind (insertions a)

/-- Resolve in order. A trigger whose minion has left does nothing. -/
def resolve : List Nat → List Trigger → List Event
  | _, [] => []
  | present, t :: rest =>
    if t.entrant ∈ present then
      match t with
      | .site id => .site id :: resolve present rest
      | .genesis id none => .genesis id :: resolve present rest
      | .genesis id (some victim) =>
        if victim ∈ present then .genesis id :: .death victim :: resolve (present.filter (· ≠ victim)) rest
        else .genesis id :: resolve present rest
    else resolve present rest

def outcomes (active : Nat) (entrants : List Entrant) : List (List Event) :=
  (orders (triggers entrants (1 - active))).bind fun first =>
    (orders (triggers entrants active)).map fun second =>
      resolve (entrants.map (·.id)) (first ++ second)

theorem insertions_perm {a : α} {l r : List α} (h : r ∈ insertions a l) : r.Perm (a :: l) := by
  induction l generalizing r with
  | nil => simp only [insertions, List.mem_singleton] at h; rw [h]
  | cons b rest ih =>
    rcases List.mem_cons.mp h with rfl | h
    · exact .refl _
    · obtain ⟨tail, mem, rfl⟩ := List.mem_map.mp h
      exact ((ih mem).cons b).trans (.swap a b rest)

/-- Every declaration uses each trigger exactly once. -/
theorem orders_perm {l r : List α} (h : r ∈ orders l) : r.Perm l := by
  induction l generalizing r with
  | nil => simp only [orders, List.mem_singleton] at h; rw [h]
  | cons a rest ih =>
    obtain ⟨tail, mem, put⟩ := List.mem_bind.mp h
    exact (insertions_perm put).trans ((ih mem).cons a)

/-- What was triggered is fixed on entry. Nothing fires that was not. -/
theorem only_triggers_fire {present : List Nat} {ts : List Trigger} {id : Nat}
    (h : Event.site id ∈ resolve present ts) : Trigger.site id ∈ ts := by
  induction ts generalizing present with
  | nil => simp [resolve] at h
  | cons t rest ih =>
    simp only [resolve] at h
    split at h
    · split at h
      · rcases List.mem_cons.mp h with same | h
        · cases same; exact List.mem_cons_self _ _
        · exact List.mem_cons_of_mem _ (ih h)
      · rcases List.mem_cons.mp h with same | h
        · cases same
        · exact List.mem_cons_of_mem _ (ih h)
      · split at h
        · rcases List.mem_cons.mp h with same | h
          · cases same
          · rcases List.mem_cons.mp h with same | h
            · cases same
            · exact List.mem_cons_of_mem _ (ih h)
        · rcases List.mem_cons.mp h with same | h
          · cases same
          · exact List.mem_cons_of_mem _ (ih h)
    · exact List.mem_cons_of_mem _ (ih h)

/-- A minion that has left the realm sets off nothing more. -/
theorem the_dead_do_nothing {present : List Nat} {ts : List Trigger} {id : Nat}
    (gone : id ∉ present) :
    Event.site id ∉ resolve present ts ∧ Event.genesis id ∉ resolve present ts := by
  induction ts generalizing present with
  | nil => simp [resolve]
  | cons t rest ih =>
    simp only [resolve]
    split
    · rename_i here
      split
      · have ne : id ≠ _ := fun same => gone (same ▸ here)
        have := ih gone
        simp_all [Trigger.entrant]
      · have ne : id ≠ _ := fun same => gone (same ▸ here)
        have := ih gone
        simp_all [Trigger.entrant]
      · have ne : id ≠ _ := fun same => gone (same ▸ here)
        split
        · rename_i victim _
          have := ih (present := present.filter (· ≠ victim)) (by simp [gone])
          simp_all [Trigger.entrant]
        · have := ih gone
          simp_all [Trigger.entrant]
    · exact ih gone

#print axioms orders_perm
#print axioms only_triggers_fire
#print axioms the_dead_do_nothing

end Sorcery.EntryWindow
