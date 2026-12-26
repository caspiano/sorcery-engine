use super::*;

printings! { Aura;
    AMidsummerNightsDream [Registered] {
        aura_field: aura(TEXT) => "MidsummerFaerieMortal";
    },
    Abundance [Registered] {
        mana: aura(TEXT) => Income::AffectedSite(1);
    },
    AcidRain [Registered] {
        area_silence: aura(TEXT).clauses(&[("Static/0", book::AcidRain::TEXT)]) => AreaSilence::Affected {
            sites: true,
            artifacts: true,
        };
    },
    AtlanteanFate [] {
        water_aura: aura(TEXT) => "AtlanteanFate";
    },
    Blizzard [] {
        aura_behaviors: aura(TEXT) => AuraBehaviorSpec::CombatShield;
    },
    CastlesAblaze [] {
        single_site_placements: aura(TEXT) => "EliteOrUniqueSite";
        start_destroy_auras: aura(TEXT) => "SurfaceMinionsAndSites";
    },
    Crusade [Registered] {
        aura_summon: aura(LINE_1) => "AlliedEarthBuff";
        aura_field: aura(LINE_2) => "AlliedEarthBuff";
    },
    CursedIron [AurasPreventDrop] {
        site_aura_static: aura(TEXT) => SiteAuraStaticRuleSpec::PreventArtifactDropAndDamageBearer { damage: 1 };
    },
    Drought [Registered] {
        water_aura: aura(TEXT) => "Drought";
    },
    Eclipse [Registered] {
        aura_summon: aura(LINE_1) => "AlliedEvilBuff";
        aura_field: aura(LINE_2) => "AlliedEvilBuff";
    },
    EntangleTerrain [],
    EvilPresence [Registered] {
        terrain_rule: aura(TEXT) => SummonSpiritWithChargeAndReturn;
    },
    FallingStar [Continuous],
    Flood [] {
        water_aura: aura(TEXT) => "Flood";
    },
    HamletsAblaze [] {
        single_site_placements: aura(TEXT) => "OrdinaryOrExceptionalSite";
        start_destroy_auras: aura(TEXT) => "SurfaceMinionsAndSites";
    },
    Homecoming [Registered] {
        terrain_rule: aura(TEXT) => TapForMana(1);
    },
    Invasion [],
    Jihad [Registered] {
        aura_summon: aura(LINE_1) => "AlliedFireBuff";
        aura_field: aura(LINE_2) => "AlliedFireBuff";
    },
    MarinersCurse [OnEntry] {
        terrain_rule: aura(TEXT) => SubmergeOnWaterEntryAndReturn;
    },
    MortalSoil [Registered] {
        terrain_rule: aura(TEXT) => BanishDeadMinionToPreventSiteDamage;
    },
    RestInPeace [OnEntry] {
        terrain_rule: aura(TEXT) => BurrowSpiritOrUndeadOnLand;
    },
    SaltTheEarth [Program(Genesis, &[DestroySite])] {
        single_site_placements: aura(TEXT) => "AnySite";
        terrain_rule: aura(TEXT) => DestroyAndBlockSitePlay;
    },
    Sandstorm [] {
        aura_behaviors: aura(TEXT) => AuraBehaviorSpec::CombatShield;
    },
    Silence [Registered] {
        layers: aura(TEXT) => SilenceArea;
    },
    SowTheEarth [] {
        single_site_placements: aura(TEXT) => "EmptyVoid";
        terrain_rule: aura(TEXT) => PlayAtlasTopAndDoubleIncome;
    },
    SphereOfAnimosity [Registered] {
        site_aura_static: aura(TEXT) => SiteAuraStaticRuleSpec::RestrictAvatars;
    },
    SummoningSphere [Registered] {
        aura_summon: aura(TEXT) => "SummonAnyMinion";
    },
    SylvanSplendor [Registered] {
        cast_response: aura(TEXT).clauses(&[
            (
                "CastReaction/0",
                "Whenever you cast a Beast or Faerie to an affected site, draw a spell.",
            ),
            (
                "Trigger/0",
                "Dispel if an affected site is successfully attacked.",
            ),
        ]) => CastResponse::BeastOrFaerieOnAffectedSite {
            spells: 1,
            dispel_on_attack: true,
        };
    },
    TheBlackPlague [Continuous] {
        site_aura_end_triggers: aura(TEXT).at(SiteAuraEndTiming::ControllerTurn) => SiteAuraEndEffect::KillWeakest;
    },
    TheGreatDrowningOfMen [] {
        start_destroy_auras: aura(TEXT) => "DestroyFloodSubmerge";
    },
    TheGreatFamine [Continuous] {
        site_aura_end_triggers: aura(TEXT).at(SiteAuraEndTiming::ControllerTurn) => SiteAuraEndEffect::KillStrongest;
    },
    Thunderstorm [Continuous],
    WallOfAir [Continuous] {
        wall: aura(TEXT) => WallRuleSpec::BlockAir;
    },
    WallOfBrambles [Continuous] {
        wall: aura(TEXT) => WallRuleSpec::Thorns;
    },
    WallOfFire [Continuous] {
        wall: aura(TEXT) => WallRuleSpec::Burn;
    },
    WallOfIce [Continuous] {
        wall: aura(TEXT) => WallRuleSpec::BlockGround;
    },
    Wildfire [Continuous] {
        site_aura_end_triggers: aura(TEXT).at(SiteAuraEndTiming::EveryTurn) => SiteAuraEndEffect::Spread { damage: 3 };
        single_site_placements: aura(TEXT) => "NearbySite";
    },
    YearOfTheBlaze [] {
        start_destroy_auras: aura(TEXT) => "AllAndArtifacts";
    },
    RiteOfEruption [Program(Start, &[DestroySite])] {
        printed => aura(ERUPTION_TEXT).permission("erupts_at_turn_start");
        single_site_placements => aura(ERUPTION_TEXT)
        .apply("AnySite");
    },
    ManMadeIceAge [Registered] {
        site_aura_static: aura(TEXT) => SiteAuraStaticRuleSpec::DisableSurfacePermanents;
    },
    NoneSurviveTheSun [Registered] {
        site_aura_end_triggers: aura(TEXT).at(SiteAuraEndTiming::EveryTurn) => SiteAuraEndEffect::Sun { here: 20, elsewhere: 1 };
    },
}
