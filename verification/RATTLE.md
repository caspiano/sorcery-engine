# A small Rattle experiment

Status — proposed experiment. The shipped implementation uses Rust and Lean.
No Rattle proof has been run.

## Question

Can we prove the exact output of a bounded, compiled control calculation against
an independently written contract? The [Lean model](Sorcery/PowerControl.lean)
already specifies the ordering and proves uniqueness. The current comparison
with Rust exercises 54 inputs. A Rattle proof would cover the new implementation
over its specified input domain. It would leave the rest of the Rust engine
outside that proof.

## First milestone

1. Pin a compiler revision and use an isolated x86-64 Linux runner with AVX2.
   Review [build requirements](https://github.com/anthropics/rattle/blob/main/rattle/README.md)
   and [known limitations](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md).
2. Start with two seats, base power one, zero to two active allied bonuses per
   seat and no Piper or one effective Piper. Use value types only. Exclude game
   state, randomness, serialization, allocation, silence and source ordering.
3. Specify power using the prior controller. Require control to change only
   when that power is at most one and a controlling source exists. Prove exact
   output, absence of arithmetic overflow and totality for all valid inputs.
4. Check the executable against [the same 54 rows](power-control.txt) as Rust.
   Swap the seat labels and check symmetry. Mutate the implementation to read
   the final controller during the power calculation. The proof must fail.
5. Record proof time, checking time, trusted assumptions and any unsupported
   features. Cross-language test agreement does not prove that Lean and Rattle
   encode equivalent specifications.

If this works, try the bounded trigger queue before considering a larger port.
The main cost is specifying suspension, nested choices, identity, visibility,
and cancellation across interacting effects. A proof that a transition matches
a contract cannot decide whether that contract reflects the published ruling.
