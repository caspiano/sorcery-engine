use crate::catalog::OutputCard;
use super::*;

scoped! {
    ATLAS_SPELL: AtlasSpell => atlas_spell;
    ATLAS_REPLACEMENT: AtlasReplacement => atlas_replacement;
    ENTRY_SPELL: EntrySpell => entry_spell;
    RELOCATION: RelocationSpell => relocation;
    ARTIFACT_COPY: ArtifactCopy => artifact_copy;
    AREA_DAMAGE: AreaDamage => area_damage;
    SPELL_PLAN: SpellPlan => spell_plan;
    SPELL_SEQUENCE: SpellSequence => spell_sequence;
}
