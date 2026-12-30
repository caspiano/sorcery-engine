import Sorcery.Start

open Sorcery.Start

def main : IO Unit := do
  for w in [Window.opening, Window.draw] do
    let s : Position := ⟨w, 6, 9, 9⟩
    for a in [Reply.home, .invalidSite, .spellbook, .atlas, .keep, .finish] do
      let t := step s a
      let next := t.getD s
      IO.println s!"{(offered w).contains a} {t.isSome} {next.hand} {next.sites} {next.spells}"
