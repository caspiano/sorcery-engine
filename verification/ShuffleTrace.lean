import Sorcery.Shuffle
open Sorcery.Shuffle

def main : IO Unit := do
  for seed in [0, 1, 17, 42, 0x80000000, 0xffffffff, 0x92d4860b] do
    let mut current : UInt32 := seed
    for n in List.range 17 ++ [30, 60, 90, 101] do
      let (choices, next) := indices current (n - 1)
      let cards := permute choices (List.range n).reverse
      IO.println s!"{current} {cards.reverse} {next}"
      current := next
