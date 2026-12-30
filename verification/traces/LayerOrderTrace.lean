import Sorcery.LayerOrder

/-! Read `codegen --layer-rules` and report effects whose inputs can change
after they apply. See README.md for the columns. -/

open Sorcery.LayerOrder

private def parseInput (s : String) : Except String Input :=
  match s.splitOn ":" with
  | [role, resource, need, readAt] => .ok { role, resource, need, readAt }
  | _ => .error s!"invalid input {s}"

private def parseRule (line : String) : Except String Rule := do
  match line.splitOn "\t" with
  | [id, kind, layer, duration, role, change, resource, inputs] =>
    let inputs ← ((inputs.splitOn ",").filter (· != "")).mapM parseInput
    return { id, kind, layer, duration, role, change, resource, inputs }
  | _ => throw s!"invalid rule {line}"

private partial def readRules (input : IO.FS.Stream) (rules : Array Rule) : IO (Array Rule) := do
  let line ← input.getLine
  if line.isEmpty then return rules
  readRules input (rules.push (← IO.ofExcept (parseRule (line.dropRightWhile (· == '\n')))))

/-- Positions stated outright in the Codex. A mismatch means the export or
    the model has drifted, so no finding can be trusted. -/
private def published : List (String × String × Nat) := [
  ("Land Deed#Static/0", "SiteControl", 8),
  ("King of the Realm#Static/1", "Control", 8),
  ("Returned King#Static/1", "Control", 8),
  ("Bound Spirit#Static/0", "Disabled", 11),
  ("Pied Piper of Hameln#Static/0", "Control", 13),
  ("Plate of the Whale#Static/0", "SelfMovement", 13)]

/-- Shortest chain of effects by which `target`'s inputs depend on `value`. -/
private partial def chain (live : List Rule) (target : Rule) (value : String) : Option (List String) :=
  go [(value, [])] [value]
where
  go : List (String × List String) → List String → Option (List String)
    | [], _ => none
    | (value, path) :: rest, seen =>
      if target.reads.contains value then some path.reverse
      else
        let next := (live.filter (·.reads.contains value)).foldl (init := []) fun next r =>
          if seen.contains r.writes || next.any (·.1 == r.writes) then next
          else next ++ [(r.writes, r.id :: path)]
        go (rest ++ next) (seen ++ next.map (·.1))

private def place (slot : Nat) : String :=
  if slot % 2 == 0 then s!"{slot / 2}" else s!"{slot / 2}+"

def main : IO UInt32 := do
  let rules := (← readRules (← IO.getStdin) #[]).toList
  let layered := rules.filter fun r => r.layer != "Replacement" && !r.permission
  for (id, writes, slot) in published do
    let some r := layered.find? (fun r => r.id == id && r.writes == writes)
      | IO.eprintln s!"missing published example {id}"; return 1
    if r.slot != slot then
      IO.eprintln s!"{id} applies at {place r.slot}, the Codex says {place slot}"; return 1
  let live := layered.filter (·.live)
  let mut rows : List String := []
  for r in live do
    for w in layered.filter (·.ongoing) do
      if disturbs w r && r.slot < w.slot then
        -- The Bannerman example settles power granted by allegiance.
        let status := if r.slot == 12 && w.writes == "Control" then "published" else "review"
        -- A one-shot read its conditions when it resolved and never rereads them.
        let loop := match (if w.live then chain live w r.writes else none) with
          | none => "none"
          | some [] => "direct"
          | some path => "via " ++ ", ".intercalate path
        let row := s!"{status}\t{w.id}\t{w.writes}\t{place w.slot}\t{r.id}\t{r.writes}\t{place r.slot}\t{loop}"
        unless rows.contains row do rows := row :: rows
  for row in rows.toArray.qsort (· < ·) do IO.println row
  return 0
