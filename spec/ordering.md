# Ordering and interruptions

## Interrupts and returns

Applicable provisions include [QUEUE](authorities.md#queue), [TRAP](authorities.md#trap).

A [window](../src/ecs/interrupt.rs) identifies the next child waiting for input. The
rule module keeps the effect cursor. The Frames caller records the chooser and
action domain. The [dispatcher](../src/engine.rs) validates a reply before advancing
the caller. A refused input leaves the decision live. A successful input can open
another window, enter settlement or return to the next declared trigger.

A pending Stitch or DamagePart choice, pursuit route or movement shot
occupies the same response window that the caller checks before continuing.
Chaoswish must wait for every cemetery selection before creating the next
copy offer. A skipped shot may lead into a pursuit choice for the other
seat. If the pursuer kills the mover, no shot remains to answer.
See [Chaoswish](../tests/chaoswish.rs) and the
[interrupt regression](../src/ecs/interrupt.rs).

For example, an end trigger can start an attack. Combat collects defense, then holds
its own place while the death wave orders kill triggers. The outer turn waits until
combat returns. A terminal outcome clears outstanding prompts and prevents later
gameplay. The [combat scenario](../tests/warp_spasm.rs) exercises both kill orders
on independently cloned branches.

### Trigger declarations and returns

The [draw queue](../src/resolution/draw.rs) groups simultaneous triggers by
controller. The non-active player declares first ([QUEUE](authorities.md#queue)).
The non-active player's triggers resolve first. Resolve all triggers and any Chains
ties before drawing the next card. The drawer’s count includes earlier draws even
when Iron Maiden entered later.

The [start-trigger queue](../src/turn/start.rs) can bind a target alongside the
order declaration. Tooth Faeries rechecks the same target when its trigger resolves.
A [random teleport](../src/random.rs) can open a choice during resolution, then
return through arrival hooks and Deathrites before the queue proceeds.

Maelström declares the connected-water cohort before committing its pulls, then
returns through crossing damage, arrivals and stops. Black Obelisk contributes an
independent granted trigger for its site. Purgatory and Bleeding Skull bind their
source and dying minion before the death wave orders their life loss, and
Bladderblimp counts nearby sites during its Deathrite.

## How casts and footprints interact

Applicable provisions include [PAY](authorities.md#pay), [CAST](authorities.md#cast), [MAP](authorities.md#map), [TRAVEL](authorities.md#travel).

### Origin and payment

The [cast declaration](../src/casting/permanent.rs) carries the chosen origin for
oversized casters. Regular spells use it for the cost quote, target checks, and
effect context. Minion quotes also account for active destination discounts, nearby
Camelot, and Dragonlord’s Lair’s threshold waiver. Temporary grants bind either a
live site occurrence or Caelestis’s declared location. The cast consumes matching
grants before reactions.

Free casting uses the same declarations and reactions as paid casts. Payment records
each elemental cast on its caster until the next turn. Philosopher’s Stone reads
that history and discounts the total quote, including X and casting surcharges. De
Vermis Mysteriis sets an optional base before those modifiers and preserves the same
declaration and placement checks. Cradle of Etherrum introduces a private spellbook
source with a registered Dragon placement and discount.

The [site caster](../src/casting/site_spellcaster.rs) quotes regional River of Flame
casts from hand and plundered cemetery occurrences. The prepared spell holds the
site occurrence, declared region and original owner across its reactions. Fireball,
Poison Nova, Warp Spasm and Release the Hounds use their shared continuations from
that origin.

Elder Ruins captures the offering’s Deathrite and nearby death effects before
removing it. The [Collection activation](../src/collection.rs) holds the physical
offering in escrow while the shared death wave orders and resolves those effects.
The cast uses the resulting board, affinities and costs.

### Aura animation

The [form handler](../src/ecs/forms.rs) keeps the validated, paid spell while
Enchantress chooses an aura. A refusal leaves that choice live. Declining resumes
the spell. Accepting adds a unit to the existing occurrence without issuing another
ID or firing Genesis. The casting player sets the expiry boundary. The aura keeps
its controller. Expiry detaches cargo and removes the unit. Death and Dispel remove
both components and transfer the physical card once.

### Reply priority during a cast

[Reaction selection](../src/ecs/interrupt.rs) supplies the chooser, offers,
reply route and replay window. After board and spell choices, check Second
Wind, cast reactions, Chaoswish and combat in that order. A suspended cast
without a chooser yields to the next active prompt. An animation reply may
belong to either a form or an Enchantress reaction. Its action type alone
cannot authorize a reply to a waiting parent.

The synthetic overlap in `animation_cannot_bypass_a_nested_spell_choice`
checks rejection without mutation and restoration of the parent's ordered
offers. It exercises dispatcher priority independently of whether a particular
pair of cards can produce that overlap during ordinary play.

The [cast reaction handler](../src/casting/reactions.rs) holds paid Magic, including
Dodge Roll, while the non-active player declares triggers first
([QUEUE](authorities.md#queue)). Enchantress binds an aura during declaration. The
non-active player resolves first. Sturmgeist movement and its subsequent strike can
open child windows. After the reactions, the cast checks the original caster before
continuing or discarding the paid card. A nested paid cast holds its own choices
while its parent waits to resume.

### What a cast reaction remembers

Thumb Screws counts casts by the declared Avatar occurrence and resolves through the
same reaction order. Sylvan Splendor retains a paid matching minion through the
declared draw and any draw children. Mobbed Court binds its site occurrence in the
same declaration queue and keeps it through site movement. Book of Blessings binds
an allied minion from the declared Magic choices.

Panorama Manticore reads the caster’s turn history at the end-turn trigger. Orb of
Ba’al Berith derives a separate artifact caster for a Magic copy. The original
spell’s controller chooses the targets while the paid original waits on the
Storyline.

Dodge Roll and Valor share combat-spell quotes and source removal. Valor's defense
cursor waits for cast reactions before proceeding to strike allocation. An attack
retains the paid Dodge Roll while its cast trigger resolves, then offers the evasion
step. If Vaults of Zul interrupts that step and its draw ends the game, cancellation
finalizes the spell without resuming the attack.

### Copies, transformations and private selections

Archimago freezes three cemetery selections before spending or moving them. A Magic
copy uses the regular declaration, caster and cost paths. Effect continuations
distinguish a copy from a paid physical card when they finish. Replication creates
an artifact occurrence with the source’s printed characteristics and a public token
marker. The copy runs the same entry effects as a cast artifact. Shared removal
consumes the marker and sends the copy out of the game.

Copied minions and auras carry per-occurrence token identity through entry, control
and animation.

Animist declares a hand Magic as a Spirit through the minion cast. The resolved unit
keeps the physical card and its declared power. A Selfsame Simulacrum that chooses
the Spirit follows its own cemetery route. Mimic’s artifact transformation keeps the
realm object’s ID and entry age, consumes the old physical artifact, and uses the
transformation rule before entry effects.

Chaoswish binds a caster, samples using the shared random resolver, and waits for
the cast and its child decisions before the next-player offer. Filtered spellbook
searches use private offers, reveal the chosen card, and resume the parent cast or
entry. Deck-look effects expose an owner-only pool and apply the chosen position
changes without drawing or searching.

### Damage replacement and prevention

[Scripted damage and strikes](../src/damage/scripted.rs) share redirection and
prevention. The caller holds the paid spell, cast reaction, or movement through
settlement. Targeted and area damage programs wait for prevention and Deathrites
before transferring the paid card. Area damage keeps its individual location
contributions through recipient replacement.

When multiple redirectors can take a hit, their controller chooses the printing or
grant that acts. Each replacement effect can apply once per contribution. The final
route carries any death-draw permission into settlement.

The resulting hits group by recipient before prevention. The shared group keeps each
seat’s reductions and immunities per contribution, and offers any ordering that
changes which defense is spent. Strike prevention binds a returning helmet by its
artifact occurrence.

Strike healing uses each source’s positive contribution after redirection and
prevention. Source-aware immunity reads the effective characteristics of the dealing
unit and distinguishable strike provenance. The Ring of Morrigan reads positive
damage on its declared target before granting life. [Enduring
Faith](../src/catalog/enduring_faith.rs) adds a temporary redirector to the live
unit. Its expiry uses the casting player’s turn boundary.

Lightning Bolt and Adtonitum send a random recipient to the shared damage handler.
Murder of Crows, Doomsday Device and Rolling Boulder send the whole damage group.

### Simultaneous entry and arrival damage

Raise Dead, Boneyard and Golden Dawn declare each Mimic alternative before the batch
changes the realm. The entry batch reserves each selected artifact so only one Mimic
can transform it. Ordinary placements then enter together and resolve their entry
effects.

A single placement also enters the shared declaration queue when its Genesis and
site triggers compete. The entry batch captures this eligibility once. Paid site
Genesis retains its remaining declarations through the token’s placement and entry.

Druid’s granted arrival damage uses shared damage resolution in the
[summon queue](../src/summon.rs) and in the cursors for ordinary walks,
grouped pushes, selected teleports and combat
evasion. Swap, Displace, Avatar of Water and random teleport use the resumable
site-arrival cursor. The caller returns after redirection, prevention and
settlement. Briar Patch’s printed damage uses the same site damage continuation.

Humming Hummocks keeps a temporary protection grant tied to a site occurrence. The
layer read checks an allied unit’s current locations against the site’s live radius.
Target collection and damage resolution read that protection when applying supported
non-unit effects.

### Crossings, cargo and depth

[Geometry](../src/ecs/geometry.rs) owns the occupied locations. Relocation
translates carried artifacts and the aura with their unit. A carried unit shares a
location with its carrier, and its full footprint must pass entry and crossing
checks for it to follow a step or teleport. Blink, Displace and Swap rotate
artifacts and carried units around the selected footprint portion, preserving their
relative positions.

The movement tail holds the paid effect or remaining ordinary movement through
choices and settlement. Blink includes rider arrivals in the same stop queue as the
bearer. Wall of Fire and Wall of Brambles keep a queue of committed crossing hits.
Players declare the order of simultaneous walls before any damage. Each wall
resolves before movement runs its arrival callbacks or proceeds to the next step.

A forced depth change checks every rider portion in the destination region.
Same-site depth arrivals can open Unland Eel’s drag and Adtonitum’s stop effect. A
terrain replacement checks whether each occupied portion can survive at its own
depth. Earthquake commits the whole site permutation before moving eligible
occupants underground.

Direct equip chooses an occupied location. When that portion changes region, its
cargo follows. [Cage of Sidrak](../src/catalog/cage.rs) keeps a prisoner link to the
artifact. The link drives relocation and disables, and independent teleportation or
removal releases the prisoner. [Swap](../src/catalog/swap.rs) exchanges validated
locations and carrier slots in one relocation batch.

### Changing footprints and connected edges

The Rack grows a dynamic Avatar shape through melee, ranged and scripted strikes.
Its continuation finishes callbacks at the newly occupied portion before applying
the occupancy life loss. Shared geometry applies translation and pivot rotation to
its occupied portions and carried artifacts.

If connected edges close and no full placement fits, the Avatar’s controller chooses
a largest connected remnant and a legal placement. When connected edges close,
settlement offers the nearest tied placements before scanning for deaths.
[Scenarios](../tests/geometry.rs) exercise these decisions on all three engine
routes.

A projectile chooses one occupied origin. Fireball passes the first impact location
into the same area-damage program used by the Nova spells.

### Traps and site effects

A revealed Trap waits on the damage, projectile or movement continuation its effect
uses. A Sentinel damage group retains the original facing until it commits. A
Desert’s shared damage return restores the remaining Site Genesis declarations.
Trapper’s Rest uses the same effect router for face-up Traps and retains its
site-play follow-up until the chosen Trap settles.

Volcanic Eruption keeps the unused directions in the projectile frame. Avalanche
retains its next crossing through Deathrites and declared draws. Bouldermaw and the
artifact’s push ability share the same regional roll. Terraform retains the paid
spell and remaining column while each replacement’s site-entry effects run.

### End triggers and expiry

The [end-turn queue](../src/turn/aura.rs) holds Thunderstorm’s remaining step
through random selection, damage prevention and death settlement. Invasion holds its next counter through its
recruits’ arrivals. Falling Star holds its third counter through the hand summon,
entry and simultaneous strikes. The public counters are per aura occurrence, and the
catalog generator reads the duration from the printed clause. Expiry uses the shared
aura lifecycle.

The end-trigger queue runs generated untap instructions for Belfry, Silver
Valkyries, Malakhim and Sir Gaheris. Belfry and Silver Valkyries bind allies by
shared region and proximity at resolution. The self-untap instructions bind their
source. All four apply the same restrictions as an ordinary untap.

## Effect ordering

Applicable provisions include [STATIC](authorities.md#static), [OWN](authorities.md#own), [QUEUE](authorities.md#queue).

The [Codex examples](../tests/ongoing_layers.rs) specify the supported ordering. Read a settled unit through `View::effective_unit`. For a single value, the existing `GameState` queries use the same evaluator.

| Stage | Read and write boundary |
| --- | --- |
| Identity | Printed characteristics supply the base. Preserve the original card and owner through control changes. An entry copy exposes its chosen form and keeps its physical card for departure. Corruptor adds subtypes using the controller before control grants. The effective unit view exposes the resulting mask. An animated aura shares its occurrence ID with its temporary unit. Its mana cost supplies both base stats. |
| Ability removal | Apply Tabula Rasa and order competing Sisters of Silence by passive timestamp. Preserve independent silence. Terrain and Root Spider restrict actions. Disable clears marks. Ordinary silence retains marks and external grants. Watchtower checks enemy control after grants settle and removes the current Stealth mark. |
| Control | Restore the underlying controllers before evaluating grants. Apply Mesmerism to a King before reading its controller. Competing Kings use passive timestamps. Land Deed follows the equipped bearer. |
| Ability grants and affinity | Apply active equipment and external grants. Bound Spirit checks adjacent allied Spellcasters after the grants, including its own Eerie Coral. Site affinity uses ordered water effects. Sky Baron removes Airborne after grants. Movement offers, validation and defense use the same range for Wings of Invention. |
| Power | Shrink sets both base values to zero. Apply equipment, nearby sources, temporary and permanent adjustments and Witch penalties. Clamp before doubling for each Warp Spasm. Split power uses the rounded-down average. |
| Delayed conditions | Plate of the Whale uses final power. Piper checks power after Bannerman. Restore pre-Piper control before reevaluating so the prior result cannot change the next bonus. Sequential Piper entries use occurrence order. Boneyard assigns passive timestamps before Genesis. Each King reads its current controller when its control effect applies. |
| Expiry and settlement | End-turn healing and temporary expiry precede the death scan. Shrink expires at the casting player's next start before untap. Separate player bits preserve overlapping durations. |

[Golden Dawn](../src/resolution/entry_order.rs) keeps placement, passive timestamps
and Genesis order separate. Its [entry batch](../src/summon.rs) checks Charge after
all pending arrivals.

[Kill credit](../src/ecs/credit.rs) lasts for one death scan. Only newly marked
minions award a kill, and the credited unit keeps that history through later
equipment changes.
