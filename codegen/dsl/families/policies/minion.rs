use super::*;

scoped! {
    ENTRY_HAND_OR_CONTROL: EntryCommand => entry_hand_or_control;
    UNIT_TRAIT: UnitTrait => unit_trait;
    END_SITE_REMOVAL: EndSiteRemoval => end_site_removal;
    TOP_ACCESS: TopAccess => top_access;
    BODY_SHAPE: BodyShape => body_shape;
    SITE_EXCHANGE: SiteExchange => site_exchange;
    ENCOUNTER_GENESIS: EncounterGenesis => encounter_genesis;
    UNIT_ACTION: UnitAction => unit_action;
    END_MOVEMENT: EndMovement => end_movement;
    UNIT_RESPONSE: UnitResponse => unit_response;
    TETHER: Tether => tether;
    WATER_PURSUIT: WaterPursuit => water_pursuit;
    PLUNDER_RULE: PlunderRule => plunder_rule;
    INHERITANCE: Inheritance => inheritance;
    REVEAL_GENESIS: RevealGenesis => reveal_genesis;
    SUMMON_WHEN_SEEN: SightTrigger => summon_when_seen;
    SITE_DEFENCE: SiteDefence => site_defence;
}
