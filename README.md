# Sorcery engine

`sorcery-engine` is an unofficial, deterministic Rust rules engine for
**Sorcery: Contested Realm**. Supply two decks, a format, a seed and a
starting seat. The engine validates each deck, deals the opening hands and
issues the decisions that drive the match. Players or bots submit replies.
The engine resolves each effect and decides who acts next.

[Integrator guide](docs/integration.md) · [Action reference](docs/actions.md) · [WASM & TypeScript](docs/wasm.md) · [Runnable examples](examples/) · [Rules and coverage](spec/README.md) · [Card DSL](codegen/README.md)

## What you can build

- **Deck builder:** Validate an imported deck in one call. The engine enforces
  Spellbook copy limits, Magician Atlas rules, and Seeker pre-game marks on
  Treasure Map.
- **Game server:** Run a match one decision at a time. The engine resolves
  movement across the Realm, combat, damage prevention, damage redirection,
  triggered abilities and interruptions. A player can commit to a blind Atlas
  draw before the Site placement is visible. The host never sends the
  opponent's hand or either deck order.
- **Bot or analysis tool:** Branch from any state, compare two plays, or run
  both seats under different policies. With the same build, ordered decks,
  seed, starting seat, format and replies, you can reproduce a match and find
  the reply that changed its outcome.

### Non-goals

`sorcery-engine` is only a rules engine, not a playable game. You must supply
your own UI, network transport, authentication, matchmaking, card art and bot
policies.

## Choose an API

| You have | Start with | You get |
| --- | --- | --- |
| Card names and quantities | [`deck::validate_entries`](docs/integration.md#deck-registration) | Structured violations without expanded stacks |
| Two decks and remote players | [`session::Session`](docs/integration.md#hosting-a-match) | Viewer-specific decisions, checked replies and [redacted event logs](docs/integration.md#event-log) |
| A trusted local match | [`GameConfig::deal`](docs/integration.md#trusted-play) | A `GameState` with `pending_decisions`, `actions` and `apply` |
| Two automated policies | [`simulation::Simulation`](docs/integration.md#policy-simulations) | A result, stop reason and optional transition callbacks |
| A card database or rules explorer | [`cards::card_by_name` and `reveal`](docs/integration.md#inspect-a-reveal-rule) | Typed queries for supported card abilities |
| A compiler report | [`analysis::Analysis`](docs/integration.md#semantic-queries) | Rule dependencies and change impact with the `analysis` feature |
| A saved match or disputed play | [`Replay::restore` and telemetry](docs/integration.md#recovery-and-diagnostics) | Private recovery or a full record of resolution |

The crate includes **1,186 catalogue identities** and runs locally with no
external service. Coverage varies by interaction. For hosted play, read the
[projection limits](docs/integration.md#handling-incomplete-choices) and test
your supported card pool before you expose it to players.

## Core match loop

`Session` owns the authoritative `GameState`. It projects each decision for
one viewer, rejects stale or illegal replies and records a viewer-redacted
event log per revision.

```rust
use sorcery_engine::session::*;

let deck = DeckSpec {
    avatar: card_by_name("Magician").unwrap(),
    spellbook: vec![card_by_name("Grey Wolves").unwrap(); 60],
    atlas: vec![],
    collection: vec![],
};
let mut session = Session::new(GameConfig {
    references: [None; 2],
    decks: [deck.clone(), deck],
    first_player: 0,
    seed: 17,
    format: GameFormat::Constructed,
}).unwrap();

let p0 = Player::try_from(0).unwrap();
let req = session.decision(p0).unwrap();
let keep = req.observation().visible_choices.iter().position(|a| *a == Action::KeepHand).unwrap();
session.submit(p0, &req, Choice::Visible(keep)).unwrap();
let _events = session.last_events(Viewer::spectator());
```

## Inspect a card rule

Some abilities are available as structured data. A deck tool can query what
Lilith does at the end of a turn without a text parser or a live match.
Lilith reveals the opponent's top Spellbook card, summons a Minion at her
location and puts an unmatched card on the bottom.

```rust
use sorcery_engine::{cards::card_by_name, reveal::*};

let lilith = card_by_name("Lilith").unwrap();
let rule = reveal_top(Opponent).minions(SummonHere).rest(Bottom);
assert_eq!(lilith.end_reveal(), Some(rule));
```

## Try a match

Use stable Rust that supports edition 2024. Run these commands from the
repository root:

```sh
cargo run --locked --example opening
cargo run --locked --example stale_decision
```

[Opening](examples/opening.rs) prints the number of choices for the first seat
after both seats keep. [Stale decision](examples/stale_decision.rs) shows a
server that rejects a stale reply and accepts the refreshed choice.

The [game example](examples/game/) uses Bun and the WASM bindings to run
matches in the browser, replay decisions and compare deck revisions.

## Use the engine in your Rust project

Run this command to add the crate:

```sh
cargo add --git https://github.com/caspiano/sorcery-engine.git sorcery-engine
```

The [integrator guide](docs/integration.md) covers deck registration, the
request and reply protocol, event logs, replay, simulation and card rules.
Run `cargo doc --locked --all-features --no-deps --open` to read the API
reference.

## Architecture and verification

- **Compiled card DSL:** [codegen/](codegen/README.md) compiles declarative
  card rules into static Rust tables and typed queries (`reveal`, `analysis`).
  The runtime uses no script interpreter.
- **Deterministic state and replay:** Matches are reproducible from ordered
  decks, seed, starting seat, format and replies. Enable `ecs-replay` for
  serialized decisions, event logs and recovery snapshots.
- **Bitboard Realm and ongoing layers:** Terrain masks, multi-region movement
  (Surface, Underground, Underwater, Void) and Codex ongoing-effect layers run
  natively in Rust.
- **Formal Lean 4 checks:** [verification/](verification/README.md) checks
  opening rules, power/control layers and sequential pushes against Lean 4
  models.

## Rule provenance

Erik's Curiosa publishes the [rulebook](https://sorcerytcg.com/get-started/player),
[card FAQs](https://sorcerytcg.com/cards), [Codex](https://sorcerytcg.com/codex)
and errata. [Kairos Archive](https://kairosarchive.net/) preserves printing
history and errata. [Kurio](https://kurio.cards/) indexes official sources by
card. When sources differ, we follow Erik's Curiosa first, then Kairos
Archive, then Kurio. The [source notes](spec/authorities.md) separate
published rules from engine interpretations.

To trace a ruling, search the [ruling register](spec/rulings.json) by card
name. For example, `transform_control` explains why a transformed Minion keeps
its controller. Its Gilman House example gives the ability (`Activated`,
ordinal `0`) and the regression test. The same card, hook and ordinal in the
[clause index](spec/clauses.tsv) point to the implementation.

If you enable the `catalogue` feature, use `ruling_ids` to look up decisions
in `cards::catalogue().rulings()`. These links cover reviewed examples only.
General rules still apply to cards with no linked examples.

### Update a ruling

1. Check the affected printing and errata against the publisher's latest
   guidance. If official sources conflict, flag the question for review before
   you change gameplay.
2. Update the decision in the register and keep its existing key where
   possible. Record the official source URL, the exact section and the review
   date (`YYYY-MM-DD`).
3. If behaviour changes, update the implementation and regression test. Link
   each example as `[card, hook, ordinal, scenario]`. Make sure that the
   scenario appears in the clause index and the [test register](spec/cases.tsv).
4. Run `python3 verification/evidence.py` to check the links. Add `--run` to
   run the Rust suite and verify the registered scenarios.

The catalogue embeds the register at build time. Rebuild after an update.
If your client uses the JSON export, regenerate it with
`cargo run --locked --features catalogue --example catalogue > catalogue.json`.

## Project status

`sorcery-engine` is an early public release (`0.1.0`). APIs, replay formats
and generated card IDs can change between versions. Read the
[verification guide](verification/README.md) and [release checks](RELEASE.md)
to see how builds are validated.

Original software is licensed under [MPL-2.0](LICENSE). Read [NOTICE](NOTICE)
for third-party material and licence terms. This is an unofficial fan project
with no affiliation with or endorsement by Erik's Curiosa Limited.
