# Verification limits

## Property test limits

The [seat-swap property](../tests/properties/main.rs) compares settled
positions only when neither side consumed randomness. The strike comparison
excludes Sir Agravaine, Phantasmal Shade and Candlemas Monks because an
attack can involve an extra striker, kill the striker or end the turn.

Random generation can miss interactions that require a specific combination
of cards. The property suite also checks hand-picked boards in
`mended_boards_stay_mended`.

## Player choices during damage

`strike_unit` and `deal_damage_from` can pause for redirection, modifier
order or prevention. Start a hit only when no decision is pending.
Use `state.response_player()` to find the chooser and `state.actions(player)`
to list the replies. Submit each reply with `state.apply(player, action)`.
A second hit cannot replace an unanswered decision.

When a standalone effect finishes immediately, call `engine::finish_action`
after its last instruction to settle deaths and forced turn changes.
The action API already does this after a reply.
