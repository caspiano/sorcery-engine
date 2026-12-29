use crate::catalog::OutputCard;
use super::*;

scoped! {
    OPENING_HAND: OpeningRule => opening_hand;
    AVATAR_ACTIVATION: AvatarActivation => avatar_activation;
    AVATAR_CAST_MODE: AvatarCastMode => avatar_cast_mode;
    COMPANION_RULE: CompanionRule => companion_rule;
    ATLAS_PLAY: AtlasPlay => atlas_play;
    RIFT_ACTION: RiftAction => rift_action;
    MAP_BONUS: MapBonus => map_bonus;
    AVATAR_ACTION: AvatarAction => avatar_action;
}
