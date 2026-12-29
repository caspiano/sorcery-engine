import Std

/-!
A whole board under every ongoing effect at once, from the Codex entry
"Ordering Ongoing Effects". No card is named here: each unit carries the typed
rules that the compiler exports for its card. Every square has a site and every
unit stands on it.
-/
namespace Sorcery.Board

inductive Area | realm | nearby | outerRows
  deriving Repr, DecidableEq

/-- Who an effect applies to. No types means any type. -/
structure Selector where
  area : Area
  allied : Bool
  other : Bool
  minions : Bool
  types : List String
  deriving Repr, DecidableEq

inductive Effect
  | silence
  /-- With a limit, only units of at most that power. -/
  | control (limit : Option Int)
  | power (amount : Int)
  deriving Repr, DecidableEq

structure Rule where
  effect : Effect
  who : Selector
  deriving Repr, DecidableEq

structure Card where
  name : String
  avatar : Bool
  attack : Int
  defence : Int
  types : List String
  /-- The types come from an ability, so silence removes them. -/
  typesFromAbility : Bool
  rules : List Rule
  deriving Repr, DecidableEq

/-- `time` is when the unit entered. It also identifies the unit. -/
structure Unit where
  time : Nat
  owner : Bool
  x : Nat
  y : Nat
  card : Card
  deriving Repr, DecidableEq

/-- A spell gave the unit that entered at `unit` to a player. -/
structure Gift where
  time : Nat
  unit : Nat
  player : Bool
  deriving Repr, DecidableEq

/-- Both lists are in order of time, and no time occurs twice. -/
structure Board where
  units : List Unit
  gifts : List Gift

structure View where
  controller : Bool
  silenced : Bool
  attack : Int
  defence : Int
  deriving Repr, DecidableEq

def near (a b : Nat) : Bool := a ≤ b + 1 && b ≤ a + 1

/-- Whether an effect of `source` applies to `target`. -/
def Selector.selects (s : Selector) (types : Unit → List String) (controller : Nat → Bool)
    (source target : Unit) : Bool :=
  !(s.other && source.time == target.time)
    && !(s.minions && target.card.avatar)
    && (!s.allied || controller source.time == controller target.time)
    && (s.types.isEmpty || s.types.any (types target).contains)
    && match s.area with
      | .realm => true
      | .nearby => near source.x target.x && near source.y target.y
      | .outerRows => target.y == 0 || target.y == 3

/-- Layer 3. In order of entry, and a silenced unit silences nobody. -/
def silenced (b : Board) : List Nat :=
  b.units.foldl (init := []) fun gone source =>
    if gone.contains source.time then gone else
      source.card.rules.foldl (init := gone) fun gone rule =>
        if rule.effect != .silence then gone else
          gone ++ (b.units.filter (rule.who.selects (·.card.types) (fun _ => false) source)).map (·.time)

/-- A board after layer 3. -/
structure Quiet extends Board where
  gone : List Nat

def quieten (b : Board) : Quiet := { b with gone := silenced b }

/-- Who still has abilities. -/
def active (b : Quiet) : List Unit := b.units.filter fun u => !b.gone.contains u.time

def types (b : Quiet) (u : Unit) : List String :=
  if u.card.typesFromAbility && b.gone.contains u.time then [] else u.card.types

def Unit.controls (u : Unit) : List Selector :=
  u.card.rules.filterMap fun r => if r.effect = .control none then some r.who else none

inductive Control
  | ability (source : Unit) (who : Selector)
  | gift (unit : Nat) (player : Bool)

/-- Layer 4 in order of time. An ability depends on who controls its source, so
    a gift of the source comes before the ability however late it was. -/
def controls (b : Quiet) : List Control :=
  let sources := (active b).filter (!·.controls.isEmpty)
  let last := (b.units.map (·.time) ++ b.gifts.map (·.time)).foldl max 0
  (List.range (last + 1)).bind fun now =>
    let gifts := b.gifts.filter fun g =>
      match sources.find? (·.time == g.unit) with
      | some source => if source.time < g.time then source.time == now else g.time == now
      | none => g.time == now
    gifts.map (fun g => .gift g.unit g.player)
      ++ (sources.filter (·.time == now)).bind fun u => u.controls.map (.ability u)

/-- The units that player 1 controls. -/
abbrev Side := List Nat

def Side.of (side : Side) (u : Nat) : Bool := side.contains u

def Side.give (side : Side) (units : List Nat) (player : Bool) : Side :=
  let rest := side.filter (!units.contains ·)
  if player then rest ++ units else rest

/-- Apply layer 4 to everyone outside `held`. -/
def takeControl (b : Quiet) (held : List Nat) (start : Side) : Side :=
  (controls b).foldl (init := start) fun side change =>
    let (taken, player) : List Nat × Bool := match change with
      | .gift unit player => ([unit], player)
      | .ability source who => ((b.units.filter (who.selects (types b) side.of source)).map (·.time), side.of source.time)
    side.give (taken.filter (!held.contains ·)) player

/-- Who controls each unit when power is worked out. -/
def beforePower (b : Quiet) : Side :=
  takeControl b [] ((b.units.filter (·.owner)).map (·.time))

/-- Layer 6. Power is never below zero. -/
def stats (b : Quiet) (side : Side) (u : Unit) : Int × Int :=
  let bonus := (active b).foldl (init := (0 : Int)) fun sum source =>
    source.card.rules.foldl (init := sum) fun sum rule =>
      match rule.effect with
      | .power amount => if rule.who.selects (types b) side.of source u then sum + amount else sum
      | _ => sum
  (max 0 (u.card.attack + bonus), max 0 (u.card.defence + bonus))

/-- Split power counts as the average, rounded down. -/
def power (b : Quiet) (side : Side) (u : Unit) : Int := ((stats b side u).1 + (stats b side u).2) / 2

/-- Control that reads power waits until just after layer 6. The second result
    lists the units that it holds. Power keeps the sides from before. -/
def controlByPower (b : Quiet) (before : Side) : Side × List Nat :=
  (active b).foldl (init := (before, [])) fun state source =>
    source.card.rules.foldl (init := state) fun (side, held) rule =>
      match rule.effect with
      | .control (some limit) =>
          let taken := (b.units.filter fun u =>
            rule.who.selects (types b) side.of source u && power b before u ≤ limit).map (·.time)
          (side.give taken (side.of source.time), held ++ taken)
      | _ => (side, held)

/-- Our reading, which no published text confirms: when control by power moves
    the source of another control ability, that ability follows him. Units held
    by power stay, and power is not worked out again. -/
def finalSides (b : Quiet) (before : Side) : Side :=
  let (side, held) := controlByPower b before
  takeControl b held side

def view (b : Board) : List View :=
  let b := quieten b
  let before := beforePower b
  let side := finalSides b before
  b.units.map fun u =>
    let (attack, defence) := stats b before u
    ⟨side.of u.time, b.gone.contains u.time, attack, defence⟩

/-- Without rules, every unit keeps its own power. -/
theorem no_rules_change_no_power (b : Quiet) (side : Side) (plain : ∀ u ∈ b.units, u.card.rules = []) (u : Unit) :
    stats b side u = (max 0 u.card.attack, max 0 u.card.defence) := by
  have none (l : List Unit) (h : ∀ v ∈ l, v.card.rules = []) (f : Unit → Int → Rule → Int) (n : Int) :
      l.foldl (fun sum source => source.card.rules.foldl (f source) sum) n = n := by
    induction l generalizing n with
    | nil => rfl
    | cons v l ih => simp [h v (by simp), ih (fun w hw => h w (by simp [hw]))]
  have quiet : ∀ v ∈ active b, v.card.rules = [] :=
    fun v hv => plain v (List.mem_filter.mp hv).1
  unfold stats
  simp only [none _ quiet, Int.add_zero]

/-! The worked examples in the Codex, with our cards spelled out. -/
section Published

private def everyone : Selector := ⟨.realm, false, false, true, []⟩
private def plain (name : String) (power : Int) (types : List String) (rules : List Rule) : Card :=
  ⟨name, false, power, power, types, false, rules⟩
private def piper := plain "Pied Piper of Hameln" 2 ["Mortal"] [⟨.control (some 1), everyone⟩]
private def king := plain "King of the Realm" 3 ["Mortal"]
  [⟨.power 1, { everyone with other := true, types := ["Mortal"] }⟩, ⟨.control none, { everyone with types := ["Mortal"] }⟩]
private def bannerman := plain "House Arn Bannerman" 2 ["Mortal"] [⟨.power 1, ⟨.nearby, true, true, false, []⟩⟩]
private def soldier := plain "Foot Soldier" 1 ["Mortal"] []
private def armed : Card := { soldier with attack := 3, defence := 3 }
private def skeleton := plain "Skeleton" 1 ["Undead"] []
private def board (cards : List (Bool × Card)) (gifts : List Gift := []) : List (Bool × Int) :=
  (view ⟨cards.enum.map fun (time, owner, card) => ⟨time, owner, 2, 1, card⟩, gifts⟩).map fun v => (v.controller, v.attack)

/-- "The Foot Soldier's power will be 1+2=3, so you keep control." -/
example : board [(false, armed), (true, piper)] = [(false, 3), (true, 2)] := by decide

/-- "You gain control of my Skeleton after layer 6, but it stays at 1 power." -/
example : board [(true, piper), (true, bannerman), (false, skeleton)] = [(true, 3), (true, 2), (true, 1)] := by decide

/-- Mesmerism on a King who was there first takes his subjects too. -/
example : board [(false, king), (true, soldier)] [⟨2, 0, true⟩] = [(true, 3), (true, 2)] := by decide

/-- Two Kings apply in order of entry, so the first one rules. -/
example : board [(false, king), (true, king), (true, soldier)] = [(false, 4), (false, 4), (false, 3)] := by decide

end Published

end Sorcery.Board
