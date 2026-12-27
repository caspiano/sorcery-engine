# Sorcery engine

An unofficial, deterministic Rust rules engine for **Sorcery: Contested Realm**.
Give it two decks, a format, a seed and a starting player. It validates the
lists, deals the opening hands and presents the decisions that drive the game.
Your players or bots choose what to do. The engine resolves the consequences
and determines who acts next.

[Integrator guide](docs/integration.md) · [Runnable examples](examples/) · [Rules and coverage](spec/README.md) · [Card DSL](codegen/README.md)

## What can you build?

- **A deck builder** can check an imported list in one call. The engine
  understands why 60 Grey Wolves are legal in a Spellbook, why Magician can
  put sites there and why Seeker cares where a Treasure Map is marked.
- **A game server** can run a match one decision at a time. The engine handles
  movement across the realm, combat, damage prevention and redirection,
  triggered effects and interruptions. A player can commit to a blind Atlas
  draw before seeing where the site can go. The host never needs to send the
  opponent's hand or the order of either deck.
- **A bot or analysis tool** can branch from a position, compare two plays,
  or run both seats under different policies. With the same build, ordered
  decks, seed, starting seat, format and decisions, you can reproduce a match
  and inspect the action that changed its outcome.

## Choose an API

| You have | Start with | You get |
| --- | --- | --- |
| Card names and quantities | [`deck::validate_entries`](docs/integration.md#deck-registration) | Structured violations without expanding stacks |
| Two decks and remote players | [`session::Session`](docs/integration.md#hosting-a-match) | Viewer-specific decisions and checked replies |
| A trusted local game | [`GameConfig::deal`](docs/integration.md#trusted-play) | A `GameState` with `pending_decisions`, `actions` and `apply` |
| A pair of automated policies | [`simulation::Simulation`](docs/integration.md#policy-simulations) | A result, stop reason and optional transition callbacks |
| A card database or rules explorer | [`cards::card_by_name` and `reveal`](docs/integration.md#inspect-a-reveal-rule) | Typed queries for supported card abilities |
| A compiler report | [`analysis::Analysis`](docs/integration.md#semantic-queries) | Rule dependencies and change impact with the `analysis` feature |
| A saved match or a disputed play | [`Replay::restore` and telemetry](docs/integration.md#recovery-and-diagnostics) | Private recovery or a detailed record of resolution |

The crate includes **1,186 catalogue identities** and runs locally with no
external game service. Coverage varies by interaction. For hosted play,
check the [projection limits](docs/integration.md#handling-incomplete-choices)
and test your supported card pool before exposing it to players.

## Inspect a card rule

Some abilities are available as structured data. A deck tool can ask what
Lilith does at the end of a turn without parsing card text or running a game.
She reveals the opponent’s top spell, summons a minion at her location and
sends an unmatched card to the bottom.

```rust
use sorcery_engine::{cards::card_by_name, reveal::*};

let lilith = card_by_name("Lilith").unwrap();
let rule = reveal_top(Opponent).minions(SummonHere).rest(Bottom);
assert_eq!(lilith.end_reveal(), Some(rule));
```

## Try a match

With stable Rust supporting edition 2024, run these from the engine checkout.

```sh
cargo run --locked --example opening
cargo run --locked --example delayed_reply
```

[Opening](examples/opening.rs) prints how many choices the first player has
after both players keep. [Delayed reply](examples/delayed_reply.rs) shows a
server rejecting an outdated reply and accepting the refreshed choice.

## Use the engine in your Rust project

```sh
cargo add --git https://github.com/caspiano/sorcery-engine.git sorcery-engine
```

The [integrator guide](docs/integration.md) walks through the first deal,
the request and reply protocol, replay, simulation and card rules.
Run `cargo doc --locked --all-features --no-deps --open` for the API reference.

## Rules sources and acknowledgements

Erik’s Curiosa publishes the [rulebook](https://sorcerytcg.com/get-started/player),
[card FAQs](https://sorcerytcg.com/cards) and [Codex](https://sorcerytcg.com/codex)
that guide the engine’s rulings.

Thanks to [Kairos Archive](https://kairosarchive.net/) for preserving printing
history and errata, and to [Kurio](https://kurio.cards/) for indexing official
sources by card. When sources differ, we follow Erik’s Curiosa, then Kairos
Archive, then Kurio. The [source notes](spec/authorities.md) explain how we
resolve discrepancies. The [ruling register](spec/rulings.json) links reviewed
decisions to regression tests.

## Project status

`sorcery-engine` is an early public release (`0.1.0`). APIs, replay formats and
generated card IDs may change between versions. See the
[verification guide](verification/README.md) and [release checks](RELEASE.md)
for how builds are validated.

Original software is licensed under [MPL-2.0](LICENSE); see [NOTICE](NOTICE)
for third-party material and licensing terms. This is an unofficial fan project
with no affiliation with or endorsement by Erik's Curiosa Limited.
