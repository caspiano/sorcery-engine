import Sorcery

/-!
Minions entering together through Boneyard (one for each player, on the active
player's site) and Border Militia (up to three for the caster, on their own
sites). Player 0 is active. A line gives the spell, the entrants as controller,
Genesis (`-` none, `.` harmless, or the entrant it kills) and `S` for a site
that reacts, then every order of events that the players could cause.
-/
namespace Sorcery.EntryWindow

def Event.code : Event → String
  | .genesis id => s!"G{id}" | .site id => s!"S{id}" | .death id => s!"D{id}"

def Entrant.code (e : Entrant) : String :=
  let genesis := match e.genesis with
    | none => "-" | some none => "." | some (some id) => toString id
  s!"{e.player}{genesis}{if e.site.isSome then "S" else "-"}"

def line (card : String) (entrants : List Entrant) : String :=
  let results := (outcomes 0 entrants).map fun events => String.join (events.map Event.code)
  s!"{card}\t{" ".intercalate (entrants.map Entrant.code)}\t{"|".intercalate results.eraseDups}"

def site (reacts : Bool) : Option Nat := if reacts then some 0 else none

end Sorcery.EntryWindow

open Sorcery.EntryWindow in
def main : IO Unit := do
  let both := [false, true]
  for reacts in both do
    for player in [0, 1] do
      for genesis in [none, some none, some (some 0)] do
        IO.println (line "Boneyard" [⟨0, player, genesis, site reacts⟩])
    for a in [none, some none, some (some 0), some (some 1)] do
      for b in [none, some none, some (some 0), some (some 1)] do
        IO.println (line "Boneyard" [⟨0, 0, a, site reacts⟩, ⟨1, 1, b, site reacts⟩])
  -- Foot Soldiers share a name, so all or none of them have a Genesis.
  for x in both do
    IO.println (line "Border Militia" [⟨0, 0, none, site x⟩])
    IO.println (line "Border Militia" [⟨0, 0, some none, site x⟩])
    IO.println (line "Border Militia" [⟨0, 0, some (some 0), site x⟩])
    for y in both do
      IO.println (line "Border Militia" [⟨0, 0, none, site x⟩, ⟨1, 0, none, site y⟩])
      for a in [none, some 0, some 1] do
        for b in [none, some 0, some 1] do
          IO.println (line "Border Militia" [⟨0, 0, some a, site x⟩, ⟨1, 0, some b, site y⟩])
      for z in both do
        IO.println (line "Border Militia" [⟨0, 0, none, site x⟩, ⟨1, 0, none, site y⟩, ⟨2, 0, none, site z⟩])
        if !(x && y && z) then
          for a in [none, some 1, some 2] do
            for b in [none, some 0] do
              IO.println (line "Border Militia"
                [⟨0, 0, some a, site x⟩, ⟨1, 0, some b, site y⟩, ⟨2, 0, some none, site z⟩])
