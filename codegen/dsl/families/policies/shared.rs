use crate::catalog::OutputCard;
use super::*;

scoped! {
    SITE_CASTER_GRANT: SiteCasterGrant => site_caster_grant;
    DIGGING_GRANT: DiggingGrant => digging_grant;
    COLLECTION_ACCESS: CollectionAccessRule => collection_access;
    SITE_UPKEEP: SiteUpkeep => site_upkeep;
    EQUIPMENT_PERMISSION: EquipmentPermission => equipment_permission;
    EDGE_RULE: EdgeRule => edge_rule;
    CAST_REACTION: CastReaction => cast_reaction;
    SUMMON_MODIFIER: SummonModifier => summon_modifier;
    AMBUSH: Ambush => ambush;
    TRAVEL: Travel => travel;
    COLLECTION_ENTRY: CollectionEntry => collection_entry;
    ON_UNBURROW: Unburrow => on_unburrow;
    COURT_RULE: CourtRule => court_rule;
    CHANGE_CONTROL: ChangeControl => change_control;
    ANIMATION_RULE: AnimationRule => animation_rule;
    RESURRECTION: Resurrection => resurrection;
    MORTALITY: Mortality => mortality;
    ATTACK_KILL: AttackKill => attack_kill;
    BURST: Burst => burst;
    SPECIAL_ACTION: SpecialAction => special_action;
    RANDOM_EVENT: RandomEvent => random_event;
    RELIC_EVENT: RelicEvent => relic_event;
    ENTRY_CHOICE: EntryChoice => entry_choice;
    INTERACTION: Interaction => interaction;
    TURN_EVENT: TurnEvent => turn_event;
    CAST_RESPONSE: CastResponse => cast_response;
}
