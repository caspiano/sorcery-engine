# Telemetry

## Choose the level per workload

- For throughput use `engine::apply_action_with::<false, _>`.
- For hook counts use `engine::apply_action_with::<true, _>` with a reusable
  vector of `effects::TraceHit`. Consume and clear it after each attempt.
  Each hit identifies the card, controller and hook kind. A hook firing alone
  says nothing about damage dealt or whether the card improved the outcome.
- For debugging enable `ecs-replay` and call `ecs::snapshot::attempt` **once**
  in place of the normal action call. It applies the choice and returns JSON.
  Keep refused attempts when diagnosing a policy. They include the reason.

[Run the example](../examples/telemetry.rs) from the project root.

```sh
cargo run --locked --features ecs-replay --example telemetry > opening.jsonl
```

The first line gives the example schema, package version, optional
`SORCERY_REVISION`, ordered deck inputs, seed and first seat. Supply a revision
for a clean, known build. A null revision means unknown. The next three lines
cover both keeps and the first offered action after setup. Each includes
the acting player, choice, both seats' offers before and after, result,
decision boundary, events, randomness, settlements, state and observations.
Clause routes appear when recorded. This example defines its own envelope.
Pin the engine revision when comparing snapshots across runs.

## Analysis and privacy

Treat the file as privileged. It exposes hidden cards and future draws.
For a player-facing policy use `ecs::observation::observe_for_policy` for that
seat. Never send a complete record to either client.

To investigate placement bias, group legal destinations for the same card
and action before the choice. Separate forced placements from choices.
Log bot version, candidate scores and tie breaks in the caller. For comparisons
branch from the same pre-choice state and replay the alternatives under the
same policies. A selected square's observed win rate alone cannot establish
its contribution. Use `attempt_with_tape` for compatible random requests and
`first_difference` to locate replay divergence.
