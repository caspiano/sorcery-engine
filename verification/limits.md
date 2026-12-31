# Verification limits

The [model reference](models.md#outside-the-models) lists assumptions specific
to each comparison. The following limits apply to the [property tests](../tests/properties/main.rs).

## Card combinations

The [interaction tests](../tests/properties/interactions.rs) build eight
positions for every row of the [layer report](fixtures/layer-order.txt). They vary
which player controls the second card, which card enters first and whose
turn it is. Each position runs through all 16 properties. A card's presence
does not guarantee that its ability triggers. The [layer review](fixtures/layer-review.txt)
records which interactions have a specific ruling or regression.

The report covers dependencies the card compiler can describe. Other card
combinations and longer sequences still depend on generated games and
[regression boards](../tests/properties/main.rs). A passing sample cannot
establish that every possible game is correct.

## Random effects

The [seat comparison](../tests/properties/mirror.rs) checks mirrored results
and randomness consumed during settlement. When players can choose an
outcome, it tries every alternative in the current decision and checks the
next set of choices. It does not enumerate an entire tree of later rolls.

## What each check relies on

The split follows Ramos and Soria's Lean model of the Pokémon card game
([arXiv 2607.08692](https://arxiv.org/abs/2607.08692)).

| Result | Checked by | Still assumed |
| --- | --- | --- |
| A theorem about a Lean model | Lean's kernel, with its standard axioms | The model describes the rule correctly |
| The engine agrees with a model on a board | Running both and comparing | Lean's compiler, and that other boards behave the same |
| Two orders, seats or routes give the same game | Random games | Nothing says that the shared result is correct |
| A card does what its text says | [Tests for each card](../tests/card_text_audit.rs) and a review of every text | The catalogue has the current text |

Damage patterns that are printed only in the art can't be compared with the
catalogue.
