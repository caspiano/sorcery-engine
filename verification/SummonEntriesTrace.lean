import Sorcery

/-!
Up to three minions entering through Border Militia when no triggers compete,
so that the entry queue runs. Each has a Genesis (`.` harmless, `c` opens a child
choice, `x` ends the game, or the entrant it kills), or none has (`-`) and at most
one enters a reacting site (`S`, `C` with a child choice, `X` ending the game).
Events are `G` Genesis, `S` the site's reaction, `W` a blocked child and `X` the end.
-/
namespace Sorcery.SummonEntries

inductive Act | nothing | child | finish | kill (id : Nat)

structure Board where
  /-- No entry when the minions have no Genesis. -/
  genesis : List Act
  count : Nat
  site : Option (Nat × Act) := none

/-- Answer the machine until it stops. A wrong child is always tried first. -/
def drive (b : Board) : Nat → List Entrant → State → List String
  | 0, _, _ => ["?"]
  | fuel + 1, present, s =>
    let go := fun present input =>
      let (next, called) := step s input
      called.map (fun id => if b.site.any (·.1 == id) then s!"S{id}" else "") ++ drive b fuel present next
    let wait := fun child =>
      match step s (.returned (child + 1)) with
      | (.waitingGenesis .., []) | (.waitingArrival .., []) => "W" :: go present (.returned child)
      | _ => ["unblocked"]
    match s with
    | .cancelled => ["X"]
    | .ready [] => []
    | .ready _ => go present .next
    | .genesis id _ =>
      if id ∉ present then go present (.finishGenesis none)
      else match b.genesis[id]? with
        | none => go present (.finishGenesis none)
        | some .nothing => s!"G{id}" :: go present (.finishGenesis none)
        | some .child => s!"G{id}" :: go present (.finishGenesis (some id))
        | some .finish => s!"G{id}" :: go present .endGame
        | some (.kill victim) => s!"G{id}" :: go (present.filter (· != victim)) (.finishGenesis none)
    | .waitingGenesis _ _ child | .waitingArrival _ child => wait child
    | .arrival id _ =>
      let here := decide (id ∈ present)
      match b.site with
      | some (at_, .child) => if at_ == id then go present (.arrive here (some id)) else go present (.arrive here none)
      | some (at_, .finish) =>
        -- The reaction fires, and the game ends before anything else enters.
        if at_ == id then s!"S{id}" :: drive b fuel present (step (step s (.arrive here none)).1 .endGame).1
        else go present (.arrive here none)
      | _ => go present (.arrive here none)

def Act.code : Act → String
  | .nothing => "." | .child => "c" | .finish => "x" | .kill id => toString id

def Board.line (b : Board) : String :=
  let spec := (List.range b.count).map fun id =>
    match b.genesis[id]? with
    | some act => act.code
    | none => match b.site with
      | some (at_, act) => if at_ == id then (match act with | .child => "C" | .finish => "X" | _ => "S") else "-"
      | none => "-"
  let ids := List.range b.count
  s!"{String.join spec}\t{String.join (drive b 40 ids (.ready ids))}"

def lists (options : List α) : Nat → List (List α)
  | 0 => [[]]
  | n + 1 => options.bind fun a => (lists options n).map (a :: ·)

end Sorcery.SummonEntries

open Sorcery.SummonEntries in
def main : IO Unit := do
  for count in [1, 2, 3] do
    let acts := [Act.nothing, .child, .finish] ++ (List.range count).map .kill
    for genesis in lists acts count do IO.println (Board.line { genesis, count })
    IO.println (Board.line { genesis := [], count })
    for site in List.range count do
      for act in [Act.nothing, .child, .finish] do
        IO.println (Board.line { genesis := [], count, site := some (site, act) })
