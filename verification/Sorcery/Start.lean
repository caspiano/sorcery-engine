import Std

namespace Sorcery.Start

/-- RB26.10 p. 16. Ordinary Avatar, both decks available, no pending triggers.
    Opening here denotes the engine's home-site decision after skipping the draw. -/
inductive Window where
  | opening
  | draw
  | main
  deriving DecidableEq, Repr

inductive Reply where
  | home
  | invalidSite
  | spellbook
  | atlas
  | keep
  | finish
  deriving DecidableEq, Repr

structure Position where
  window : Window
  hand : Nat
  sites : Nat
  spells : Nat
  deriving DecidableEq, Repr

def offered (w : Window) : List Reply :=
  match w with
  | .opening => [.home]
  | .draw => [.spellbook, .atlas]
  | .main => [] -- Main actions are outside this model.

def step (s : Position) (a : Reply) : Option Position :=
  match s.window, a with
  | .opening, .home => some { s with window := .main, hand := s.hand - 1 }
  | .draw, .spellbook => some { s with window := .main, hand := s.hand + 1, spells := s.spells - 1 }
  | .draw, .atlas => some { s with window := .main, hand := s.hand + 1, sites := s.sites - 1 }
  | _, _ => none

theorem offers_exact (s : Position) (a : Reply) :
    (step s a).isSome = true ↔ a ∈ offered s.window := by
  cases s with
  | mk w _ _ _ => cases w <;> cases a <;> simp [step, offered]

theorem no_second_draw (s t : Position) (a b : Reply) (h : step s a = some t) :
    step t b = none := by
  cases s with
  | mk w _ _ _ =>
    cases w <;> cases a <;> simp [step] at h <;> subst t <;> rfl

theorem opening_keeps_decks (s t : Position) (a : Reply)
    (op : s.window = .opening) (h : step s a = some t) :
    t.sites = s.sites ∧ t.spells = s.spells := by
  cases a <;> simp [step, op] at h <;> subst t <;> simp

theorem draw_conserves_cards (s t : Position) (a : Reply)
    (w : s.window = .draw) (sites : 0 < s.sites) (spells : 0 < s.spells)
    (h : step s a = some t) :
    t.sites + t.spells + t.hand = s.sites + s.spells + s.hand := by
  cases a <;> simp [step, w] at h <;> subst t <;> simp <;> omega

end Sorcery.Start
