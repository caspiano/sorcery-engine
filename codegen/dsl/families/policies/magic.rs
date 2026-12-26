use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const ATLAS_SPELL: &[Definition<AtlasSpell>] = &[
    cards::Overflow!(atlas_spell),
    cards::Landmass!(atlas_spell),
];

pub(crate) const ATLAS_REPLACEMENT: &[Definition<AtlasReplacement>] = &[cards::Terraform!(atlas_replacement)];

pub(crate) const ENTRY_SPELL: &[Definition<EntrySpell>] = &[
    cards::GoldenDawn!(entry_spell),
    cards::BorderMilitia!(entry_spell),
];

pub(crate) const RELOCATION: &[Definition<RelocationSpell>] = &[
    cards::Blink!(relocation),
    cards::CallOfTheSea!(relocation),
    cards::Swap!(relocation),
    cards::Displace!(relocation),
    cards::Windblast!(relocation),
    cards::Whirlwind!(relocation),
    cards::WaveOfEviction!(relocation),
];

pub(crate) const ARTIFACT_COPY: &[Definition<ArtifactCopy>] =
    &[
        cards::Replication!(artifact_copy),
    ];

pub(crate) const AREA_DAMAGE: &[Definition<AreaDamage>] = &[
    cards::HolyNova!(area_damage),
    cards::MinorExplosion!(area_damage),
    cards::PoisonNova!(area_damage),
];

pub(crate) const SPELL_PLAN: &[Definition<SpellPlan>] = &[
    cards::Detonate!(spell_plan),
    cards::EnduringFaith!(spell_plan),
    cards::MurderOfCrows!(spell_plan),
    cards::Overpower!(spell_plan),
    cards::SecondWind!(spell_plan),
    cards::Smite!(spell_plan),
    cards::TrialByFire!(spell_plan),
    cards::Vanishment!(spell_plan),
];

pub(crate) const SPELL_SEQUENCE: &[Definition<SpellSequence>] = &[
    cards::Chaoswish!(spell_sequence),
    cards::Earthquake!(spell_sequence),
    cards::PactWithTheDevil!(spell_sequence),
    cards::TheFlood!(spell_sequence),
];
