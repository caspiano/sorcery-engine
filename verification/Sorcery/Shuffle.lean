import Std

namespace Sorcery.Shuffle

/-- Trade a held card for a card in the pile. Zero keeps the held card. -/
def trade (x : α) : Nat → List α → α × List α
  | 0, xs => (x, xs)
  | _ + 1, [] => (x, [])
  | 1, y :: ys => (y, x :: ys)
  | i + 2, y :: ys =>
    let (z, zs) := trade x (i + 1) ys
    (z, y :: zs)

theorem trade_perm (x : α) (i : Nat) (xs : List α) :
    List.Perm ((trade x i xs).1 :: (trade x i xs).2) (x :: xs) := by
  induction xs generalizing i with
  | nil => cases i <;> simp [trade]
  | cons y ys ih =>
    match i with
    | 0 => simp [trade]
    | 1 => exact List.Perm.swap _ _ _
    | n + 2 =>
      exact (List.Perm.swap _ _ _).trans (((ih (n+1)).cons y).trans (List.Perm.swap _ _ _))

def sample (seed : UInt32) : UInt32 :=
  let t := (seed ^^^ (seed >>> 15)) * (1 ||| seed)
  let u := (t + ((t ^^^ (t >>> 7)) * (61 ||| t))) ^^^ t
  u ^^^ (u >>> 14)

/-- Work from the end of the original pile. -/
def permute (choices : List Nat) (xs : List α) : List α :=
  match choices, xs with
  | [], _ => xs
  | _, [] => []
  | i :: more, x :: rest =>
    let (z, zs) := trade x i rest
    z :: permute more zs

theorem preserves (choices : List Nat) (xs : List α) :
    List.Perm (permute choices xs) xs := by
  induction choices generalizing xs with
  | nil => simp [permute]
  | cons i more ih =>
    cases xs with
    | nil => simp [permute]
    | cons x rest =>
      exact ((ih (trade x i rest).2).cons (trade x i rest).1).trans (trade_perm x i rest)

/-- The final sample reseeds the next pile. -/
def indices (seed : UInt32) : Nat → List Nat × UInt32
  | 0 => ([], UInt32.ofNat (sample (seed + 0x6d2b79f5)).toNat.pred)
  | n + 1 =>
    let next := seed + 0x6d2b79f5
    let j := (sample next).toNat * (n + 2) / 4294967296
    let (tail, finalSeed) := indices next n
    ((n + 1 - j) :: tail, finalSeed)

end Sorcery.Shuffle
