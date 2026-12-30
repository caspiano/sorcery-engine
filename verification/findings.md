# Open questions and verification limits

## Questions without a published answer

- **Bodach Bogeyman** drops a carried enemy when it changes sides because
  he can only carry enemies. The unresolved question is whether it should
  stay aboard and remain disabled.
- **Pied Piper** takes control of King of the Realm. The engine transfers
  the King's subjects as well. Whether they should follow him is unresolved.

## Property test limits

The [seat-swap property](../tests/properties/main.rs) compares settled
positions only when neither side consumed randomness. The strike comparison
excludes Sir Agravaine, Phantasmal Shade and Candlemas Monks because an
attack can involve an extra striker, kill the striker or end the turn.

Random generation can miss interactions that require a specific combination
of cards. The property suite also checks hand-picked boards in
`mended_boards_stay_mended`.

## Player choices during damage

The synchronous helpers `strike_unit` and `deal_damage_from` have no input
for decisions. Use the action API when players need to choose how to
redirect or prevent damage.
