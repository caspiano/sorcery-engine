import Sorcery.DeathWave

namespace Sorcery.DeathFlow

open Sorcery.DeathWave (Player)

structure State where
  waves : List DeathWave.State := []
  scanPending : Bool := false
  continuation : Option Nat := none

def push (s : State) (wave : DeathWave.State) : State :=
  { s with waves := DeathWave.completeForced wave :: s.waves }

/-- A completed scan can reveal a child wave. -/
def completeScan (s : State) (child : Option DeathWave.State) : State :=
  let ready := { s with scanPending := false }
  match child with
  | none => ready
  | some wave => push ready wave

def chooser (s : State) (active : Player) : Option Player :=
  s.waves.head?.bind fun wave => DeathWave.chooser wave active

def offered (s : State) (active player : Player) : List Nat :=
  (s.waves.head?.map fun wave => DeathWave.offered wave active player).getD []

def respond (s : State) (active player : Player) (id : Nat) : Option State :=
  match s.waves with
  | [] => none
  | wave :: rest => (DeathWave.respond wave active player id).map fun next =>
    { s with waves := DeathWave.completeForced next :: rest }

def resume (s : State) : Option (Nat × State) :=
  if s.scanPending || !s.waves.isEmpty then none
  else s.continuation.map fun id => (id, { s with continuation := none })

inductive Step where
  | wait
  | fire (id : Nat) (next : State)
  | drained (next : State)

/-- Only the top wave can resolve. A pending scan must finish first. -/
def step (s : State) (active : Player) : Step :=
  if s.scanPending then .wait else
  match s.waves with
  | [] => .wait
  | wave :: rest =>
    if (DeathWave.chooser wave active).isSome then .wait
    else match DeathWave.nextTrigger wave active with
      | some (_, id, next) => .fire id { s with waves := next :: rest }
      | none => .drained { s with waves := rest }

theorem nested_chooser (s : State) (wave : DeathWave.State) (active : Player) :
    chooser (push s wave) active = DeathWave.chooser (DeathWave.completeForced wave) active := rfl

theorem pending_scan_blocks (s : State) (active : Player) (h : s.scanPending = true) :
    step s active = .wait ∧ resume s = none := by
  simp [step, resume, h]

theorem wave_blocks_resume (s : State) (wave : DeathWave.State) :
    resume (push s wave) = none := by
  simp [resume, push]

theorem resume_consumed (s t : State) (id : Nat) (h : resume s = some (id, t)) :
    resume t = none := by
  simp only [resume] at *
  split at h
  · contradiction
  · cases hc : s.continuation <;> simp_all
    obtain ⟨_, rfl⟩ := h
    simp

theorem nested_prompt_blocks_parent (s : State) (wave : DeathWave.State)
    (active player : Player)
    (h : DeathWave.chooser (DeathWave.completeForced wave) active = some player) :
    step (push s wave) active = .wait := by
  simp [step, push, h]

theorem resume_ready (s : State) (id : Nat) (scan : s.scanPending = false)
    (drained : s.waves = []) (installed : s.continuation = some id) :
    resume s = some (id, { s with continuation := none }) := by
  simp [resume, scan, drained, installed]

#print axioms nested_prompt_blocks_parent
#print axioms resume_ready
#print axioms nested_chooser
#print axioms pending_scan_blocks
#print axioms wave_blocks_resume
#print axioms resume_consumed

end Sorcery.DeathFlow
