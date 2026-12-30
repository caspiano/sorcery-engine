import Sorcery

/-!
Every board with up to three effects from the list below. Player 0 is active and
damages the Avatar of player 1 at square 7. Each line gives the kind of damage,
its amount, the effects as card.owner.place, and every result the rules allow.
-/
open Sorcery.Damage

structure Piece where
  card : String
  owner : Nat
  /-- A square, or the bearer's square when carried. -/
  at_ : Nat
  carried : Bool := false
  deriving BEq, Inhabited

def Piece.name (p : Piece) : String :=
  s!"{p.card}.{p.owner}.{if p.carried then "on" else ""}{p.at_}"

def dist (a b : Nat) : Nat × Nat :=
  let d := fun (x y : Nat) => (x - y) + (y - x)
  (d (a % 5) (b % 5), d (a / 5) (b / 5))

def near (a b : Nat) : Bool := (dist a b).1 ≤ 1 && (dist a b).2 ≤ 1
def adjacent (a b : Nat) : Bool := (dist a b).1 + (dist a b).2 ≤ 1

def dealer := 2
def avatar := 7

/-- Units that can end up with the damage, by square, all on different squares. -/
def takers : List Piece := [⟨"Bruin", 1, 8, false⟩, ⟨"Royal Bodyguard", 0, 6, false⟩,
  ⟨"Royal Bodyguard", 1, 6, false⟩, ⟨"Sir Gawain", 1, 13, false⟩, ⟨"Goat for Azazel", 1, 14, false⟩]

def areas : List Piece :=
  [0, 1].bind fun o => [⟨"Smoldering Hollow", o, 12, false⟩, ⟨"Smoldering Hollow", o, 9, false⟩]

def shared : List Piece :=
  takers ++ areas ++ [⟨"Shield Maidens", 1, 12, false⟩, ⟨"Shield Maidens", 1, 14, false⟩,
    ⟨"Ironclad", 1, 7, false⟩, ⟨"Ward", 1, 8, true⟩, ⟨"Plate of the Whale", 1, 8, true⟩]

def spell : List Piece :=
  shared ++ [0, 1].bind fun o =>
    [⟨"Doomsday Prophet", o, 11, false⟩, ⟨"Doomsday Prophet", o, 9, false⟩, ⟨"Tragedy Worrywart", o, 12, false⟩]

def strike : List Piece :=
  shared ++ ([0, 1].bind fun o =>
    [⟨"Golden Harp", o, 3, false⟩, ⟨"Mask of Mayhem", o, 12, false⟩, ⟨"Panpipes of Pnom", o, 1, false⟩]) ++
  [⟨"Grim Guisarme", 0, 2, true⟩, ⟨"Grim Guisarme", 1, 7, true⟩, ⟨"Grim Guisarme", 1, 8, true⟩,
    ⟨"Ward", 1, 7, true⟩, ⟨"Goswhit Helmet", 1, 7, true⟩, ⟨"Goswhit Helmet", 1, 8, true⟩]

def isTaker (p : Piece) : Bool := takers.contains p

/-- Squares and controllers of every possible recipient on this board. -/
def recipients (board : List Piece) : List (Nat × Nat) :=
  (avatar, 1) :: (board.filter isTaker).map fun p => (p.at_, p.owner)

def source (board : List Piece) (struck : Bool) (id : Nat) (p : Piece) : Source :=
  let all := recipients board
  let within := fun (test : Nat → Nat → Bool) (allied : Bool) =>
    (all.filter fun (sq, owner) => test p.at_ sq && (!allied || owner == p.owner)).map (·.1)
  let everyone := all.map (·.1)
  let make := fun (act : Act) (reach : List Nat) => { id := id, owner := p.owner, act := act, reach := reach : Source }
  match p.card with
  | "Bruin" => make (.take p.at_ false) (within near true |>.filter (· == avatar))
  | "Royal Bodyguard" => make (.take p.at_ true) (within near false |>.filter (· == avatar))
  | "Sir Gawain" => make (.take p.at_ false) (within adjacent true)
  | "Goat for Azazel" => make (.take p.at_ false) (within (fun _ _ => true) true)
  -- Smoldering Hollow FAQ measures proximity at the original hit, before redirection.
  | "Smoldering Hollow" => make (.amount (.raise 1)) (if near p.at_ avatar then everyone else [])
  | "Doomsday Prophet" => make (.amount (.times 2)) (if struck then [] else within near false)
  | "Golden Harp" => make (.amount (.most 2)) (if near p.at_ dealer then everyone else [])
  | "Panpipes of Pnom" => make (.amount (.least 2)) (if near p.at_ dealer then everyone else [])
  | "Mask of Mayhem" => make (.amount (.times 2)) (if near p.at_ avatar then everyone else [])
  | "Grim Guisarme" => make (.amount (.times 2)) (if p.at_ == dealer then everyone else [p.at_])
  | "Shield Maidens" => make (.less 1) (within near true)
  | "Ironclad" => make (.less 2) [avatar]
  | "Tragedy Worrywart" => make .immune (within near false)
  | _ => make .shield [p.at_]

def valid (board : List Piece) : Bool :=
  let sites := board.filter (·.card == "Smoldering Hollow")
  let takersHere := board.filter isTaker
  let distinct := fun (ps : List Piece) => (ps.map (·.at_)).eraseDups.length == ps.length
  distinct sites && distinct takersHere
    && board.all fun p => !p.carried || p.at_ != 8 || board.any (·.card == "Bruin")

def subsets : Nat → List Piece → List (List Piece)
  | 0, _ => [[]]
  | _, [] => [[]]
  | n + 1, p :: rest => (subsets n rest).map (p :: ·) ++ subsets (n + 1) rest

def results (kind : String) (amount : Nat) (board : List Piece) : List String :=
  let sources := (List.range board.length).zip board |>.map fun (id, p) => source board (kind == "strike") id p
  let modifiers := sources.filter (!·.prevents)
  let preventions := sources.filter (·.prevents)
  let shown := (resolve 0 modifiers preventions { unit := avatar, amount := amount }).map fun h =>
    let used := h.spent.map fun id => (board.get! id).name
    " + ".intercalate ((if h.amount == 0 then [] else [s!"{h.amount} to {h.unit}"]) ++ used)
  (shown.map fun s => if s.isEmpty then "nothing" else s).toArray.qsort (· < ·) |>.toList.eraseDups

def main : IO Unit := do
  let out ← IO.getStdout
  for (kind, amounts, pieces) in [("spell", [1, 4], spell), ("strike", [1, 3], strike)] do
    for board in (subsets 3 pieces).filter valid do
      for amount in amounts do
        out.putStrLn <| s!"{kind}\t{amount}\t{", ".intercalate (board.map (·.name))}\t"
          ++ "; ".intercalate (results kind amount board)
