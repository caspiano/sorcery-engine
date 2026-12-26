import Std

namespace Sorcery.RandomTape

structure Draw where
  seedBefore : UInt32
  seedAfter : UInt32
  sample : UInt32
  deriving DecidableEq

inductive Mode where
  | verify
  | supply
  deriving DecidableEq

def read (mode : Mode) (actual : Draw) (tape : List Draw) : Option (Draw × List Draw) :=
  match tape with
  | [] => none
  | expected :: rest =>
    if expected.seedBefore = actual.seedBefore ∧
       expected.seedAfter = actual.seedAfter ∧
       (mode = .verify → expected.sample = actual.sample) then
      some (expected, rest)
    else none

theorem read_consumes_head (mode : Mode) (actual expected : Draw) (rest remaining : List Draw)
    (used : Draw) (h : read mode actual (expected :: rest) = some (used, remaining)) :
    used = expected ∧ remaining = rest := by
  simp only [read] at h
  split at h <;> simp_all

theorem verify_reads_exact_draw (actual : Draw) (tape remaining : List Draw)
    (used : Draw) (h : read .verify actual tape = some (used, remaining)) :
    used = actual := by
  cases tape with
  | nil => simp [read] at h
  | cons expected rest =>
    obtain ⟨rfl, _⟩ := read_consumes_head .verify actual expected rest remaining used h
    simp only [read] at h
    split at h
    · rename_i accepted
      obtain ⟨first, next, sample⟩ := accepted
      have last := sample True.intro
      cases actual
      cases used
      dsimp at first next last
      cases first
      cases next
      cases last
      rfl
    · contradiction

theorem wrong_seed_refused (mode : Mode) (actual expected : Draw) (rest : List Draw)
    (h : expected.seedBefore ≠ actual.seedBefore) :
    read mode actual (expected :: rest) = none := by
  simp [read, h]

theorem exhausted_tape (mode : Mode) (actual : Draw) : read mode actual [] = none := rfl

#print axioms read_consumes_head
#print axioms verify_reads_exact_draw
#print axioms wrong_seed_refused
#print axioms exhausted_tape

end Sorcery.RandomTape
