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
