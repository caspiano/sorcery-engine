use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const OPENING_HAND: &[Definition<OpeningRule>] = &[
    cards::Magician!(opening_hand),
    cards::Duplicator!(opening_hand),
    cards::Spellslinger!(opening_hand),
    cards::Pathfinder!(opening_hand),
];

pub(crate) const AVATAR_ACTIVATION: &[Definition<AvatarActivation>] = &[
    cards::Necromancer!(avatar_activation),
    cards::Sorcerer!(avatar_activation),
    cards::Savior!(avatar_activation),
    cards::Persecutor!(avatar_activation),
];

pub(crate) const AVATAR_CAST_MODE: &[Definition<AvatarCastMode>] = &[
    cards::Animist!(avatar_cast_mode),
    cards::Archimago!(avatar_cast_mode),
];

pub(crate) const COMPANION_RULE: &[Definition<CompanionRule>] = &[cards::Druid!(companion_rule)];

pub(crate) const ATLAS_PLAY: &[Definition<AtlasPlay>] = &[
    cards::Pathfinder!(atlas_play),
    cards::Geomancer!(atlas_play),
];

pub(crate) const RIFT_ACTION: &[Definition<RiftAction>] = &[cards::Lavamancer!(rift_action)];

pub(crate) const MAP_BONUS: &[Definition<MapBonus>] = &[cards::Seeker!(map_bonus)];

pub(crate) const AVATAR_ACTION: &[Definition<AvatarAction>] = &[
    cards::AvatarOfAir!(avatar_action),
    cards::Sparkmage!(avatar_action),
];
