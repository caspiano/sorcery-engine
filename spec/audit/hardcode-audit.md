# Where card identity affects the engine

Reviewed 27 December 2026. See the [rules investigation](../card-rule-decomposition.md) before combining two effects that happen to share a verb.

**Compiler decisions keyed by the source printing fell from 22 to six** in the [reviewed inventory](identities.tsv). The six are four guarded permissions and two deck rules. Another eight entries describe membership in explicitly named groups, token roles and an earlier edition. Those stayed. This gives **30 to 14 assignments across 28 to 13 printings** in that inventory. The shipped gameplay tables are unchanged. Runtime specialization is still common.

## What counts

A source check answers “does this card execute a rule because it has this name?” A reference answers “which object does this rule mention?” A registration associates an authored rule with its printing. A generated numeric match routes a printing to an implementation. These counts overlap and must stay separate.

| Check | Before | Current | How to interpret it |
| --- | ---: | ---: | --- |
| Named property assignments in the compiler | 8 | 0 | [Continuous properties](../../codegen/catalog.rs) use bound operands and the initial Flooded instruction. Bedrock reuses its existing permission. |
| Mill and end-of-turn dispatch | 6 | 0 | [Printed triggers](../../codegen/effects.rs) select by kind and instruction. Declaration identity remains in [evidence review](../../codegen/review.rs). |
| Spellbook copy allowances dispatched by source name | 2 | 0 | The printed allowance has to refer to the printing itself, including its plural. Counting as another name in play does not grant its deck limit. See the [Moonsong Talagelum FAQ](https://sorcerytcg.com/faqs). |
| Guarded permissions and avatar deck rules | 6 | 6 | [The binder](../../codegen/printed_rules.rs) checks kind, original identity and text. These guards are a compatibility decision. They are candidates for a separate review of copying and alternate printings. |
| Membership and version lookups | 8 | 8 | Three Bears, one Alpha override, three card roles and a court guest. Polar Bears belongs to two groups. The catalogue has no Bear subtype. |
| Manually repeated registration calls | 1,081 | 0 | [Registration](../../codegen/dsl/cards.rs) now starts at the printing. Removing a registration call does not delete an executor. |

The two deck guards handle Duplicator and Pathfinder. The four permissions are Bedrock, Bluecap Knockers, De Vermis Mysteriis and River of Flame. The [custom report](../../codegen/rule.rs) counts those four **plus Druid**, for five owners and eight occurrences. Druid's four occurrences share the companion mechanism. The custom report excludes ordinary policies and single-use native operations.

[Artifact activations](../../codegen/catalog.rs) had a separate problem. Execution followed the activation line, but one projection path also checked the source name and entire text. Both now use the bound activation. The sixteen `artifact_activations: named` registrations retain the original printing for source validation. Tests rename and combine Bull Whip, Silver Bullet, Holy Water and Ferryman’s Coin instructions and reject competing activations.

## What the rename experiment establishes

[The test](../../codegen/name_audit.rs) appends a suffix **after** physical corrections and compatibility records have been applied. It holds the printed words fixed and compares bound slots, cast, target, Genesis, Deathrite and end hooks. The suffix preserves short references such as “Mix”. A debug representation detects slot changes. Generated files, application output and the serialized analysis are compared separately.

The intermediate migration had 60 affected printings. **Seven remain** in this probe. Six are guarded as above. The last is Malakhim, whose untap instruction references its own name. The deck allowance and edition checks run outside this probe. The initial revision evaluated some identity checks after binding, so the probe results cannot measure the change since that revision.

The [47 interim target overrides](targets.tsv) all survive renaming unchanged now. Thirty-eight have a more specific declared selector, and nine use a sequence. The [compiler](../../codegen/effects.rs) now emits the declared selector directly. Sequence programs supply their own selector. The [target test](../../codegen/name_audit.rs) changes the rule on the same printing and checks imported inputs separately. Do not add 47 to the 16 removed source assignments. They measure different points in development.

Other identity data still serves a purpose.

- [Nineteen physical corrections](../../codegen/declarations.rs) supply catalogue information such as token status. [Named targets](../../codegen/dsl/families/named_objects.rs) include 19 explicit target entries. They let rules refer to a different printing. For self-references use `this::NAME`.
- [Fifty-two origin assertions](../../codegen/dsl/families/references.rs) reject drift in the attribution of a printed clause. The [four reviewed draws](../../codegen/dsl/families/draw_and_damage.rs) also check wording.
- The cleanup removed compatibility tables referencing 412 distinct printing symbols and 368 historical ordering entries. [Sequence serialization](../../src/catalog/spell_sequences.rs) uses stable replay labels. The internal program indices can change when tables are reordered.

## Runtime and analysis

A Rust syntax scan of 208 handwritten production files under `src` found no active dispatch on a literal printed title, literal dense card number or handwritten `named::` constant. The scan removed generated tables, five out-of-line test files and test-only items, then reviewed name lookups, card construction, string matches, number comparisons and generated role access. It cannot detect arbitrary indirect encodings.

There were 19 calls to generated permission methods and four reads of three generated constants for Rubble, Treasure and the collection boulder. Public name lookup, player-entered names and comparisons with a named operand are legitimate uses. Two name-indexed Deathrite registration paths in [minions](../../src/hooks/minions/mod.rs) and [permanents](../../src/hooks/permanents/mod.rs) currently have empty registration lists.

**A different question is how much code serves just one printing.** The [generated variant survey](variants.tsv) groups numeric arms in [rule_permissions.rs](../../src/generated/rule_permissions.rs) by method and outer enum variant. It covers 146 optional enum lookups, 803 assignments and 777 distinct printings. It excludes constants, boolean methods, function pointers and other unclassified returns. A generic operation with only one current customer is a candidate for inspection. This measurement says nothing about whether another rule can replace it.

| Generated method | Assignments | Variants | Used by one printing |
| --- | ---: | ---: | ---: |
| `targeted` | 39 | 30 | 26 |
| `magic_rule` | 29 | 24 | 21 |
| `immediate_magic_rule` | 19 | 19 | 19 |
| Three spell methods | 87 | 73 | 66 |
| All surveyed methods, including those three | 803 | 691 | 636 |

The authoring inventory has 1,104 registrations across 200 tags, with 43 tags used once. The 1,610 active clauses use 217 binding names. Of those, 56 occur on just one printing. Consumer strings are more specific still, often naming individual evidence anchors. Neither metric counts unique algorithms.

## Findings with observable consequences

1. **Book of Blessings used the coarse target.** Clearing Gigantism’s old target summary preserved its legal offer and +6 power but removed the Book trigger. [Cast reactions](../../src/unit_magic.rs) now read the [effective selector](../../src/catalog/magic.rs). [Regression tests](../../tests/book_of_blessings.rs) check Gigantism and Ward before damage from Lash. The [53-spell sweep](book.tsv) predates the change. Separate [choice timing questions](../card-rule-decomposition.md#choosing-one-ally) remain.
2. **A suspended choice lost its price.** The [tap and Ward prompt](../../src/catalog/site_triggers.rs) now carries the declared cost from the opening offer through payment. The two-mana regression checks affordability and payment. One-mana replay frames retain their existing encoding.
3. **A shot defaulted to three damage.** The [sacrifice projectile](../../src/catalog/unit_projectiles.rs) now requires a typed damage operand before mutating state. The registered Bone Spear rule supplies three.

## Recheck

~~~sh
cargo test --locked --example codegen audit_printing_names -- --nocapture
cargo test --locked --example codegen cast_targets_follow_the_action
cargo test --locked --example codegen reused_artifact_activations
cargo test --locked --example codegen spellbook_copy_limit
cargo test --locked --test book_of_blessings
cargo run --locked --example codegen -- --audit-custom
cargo run --locked --example codegen -- --audit-bindings
cargo run --locked --example codegen -- --inventory > /tmp/card-inventory.json
cargo run --locked --example codegen -- --check
~~~

The TSVs are review snapshots. Recount the assignments after editing dispatch or adding printings. Count each pair of method and variant once, and each printing once within a pair. Check which code consumes the result before deciding whether an identity can be removed.
