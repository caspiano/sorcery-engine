use super::*;

printings! { Aura;
    /// Mortals here are disabled and each give +1 power to all Faeries here. Dispel if there are no Faeries here.
    AMidsummerNightsDream {
        aura_field => AuraFieldRule::MidsummerFaerieMortal;
    },
    /// Each affected site provides one additional mana.
    Abundance {
        mana => Income::AffectedSite(1);
    },
    /// Silence affected sites and artifacts there.
    AcidRain {
        area_silence => AreaSilence::Affected {
            sites: true,
            artifacts: true,
        };
    },
    /// Affected non-Ordinary sites are flooded. They are water sites, only provide Water threshold, and lose all other abilities.
    ///
    /// Genesis → Submerge all minions and artifacts atop affected sites.
    AtlanteanFate {
        water_aura => WaterAuraRule::AtlanteanFate;
    },
    /// Affected sites and units atop them can't be attacked or intercepted.
    ///
    /// At the start of your turn, dispel Blizzard.
    Blizzard {
        aura_behaviors => AuraBehaviorSpec::CombatShield;
    },
    /// Conjure atop an Elite or Unique site.
    ///
    /// At the start of your turn, destroy this site, minions atop it, and Castle's Ablaze.
    CastlesAblaze {
        single_site_placements => SingleSitePlacement::EliteOrUniqueSite;
        start_destroy_auras => StartDestroyAura::SurfaceMinionsAndSites;
    },
    /// You may summon earth minions to affected sites.
    ///
    /// Allied earth minions occupying affected sites have +1 power.
    Crusade {
        aura_summon: paragraph => AuraFieldRule::AlliedEarthBuff;
        aura_field: paragraph => AuraFieldRule::AlliedEarthBuff;
    },
    /// Artifacts here can't be dropped and each deals 1 damage to its bearer at the end of each turn.
    CursedIron {
        intrinsic [AurasPreventDrop];
        site_aura_static => SiteAuraStaticRuleSpec::PreventArtifactDropAndDamageBearer { damage: 1 };
    },
    /// Affected sites aren't water sites, and provide no water threshold.
    Drought {
        water_aura => WaterAuraRule::Drought;
    },
    /// You may cast Evil minions to affected sites.
    ///
    /// Evil allies occupying affected sites have +1 power.
    Eclipse {
        aura_summon: paragraph => AuraFieldRule::AlliedEvilBuff;
        aura_field: paragraph => AuraFieldRule::AlliedEvilBuff;
    },
    /// Minions occupying affected sites lose Airborne and are Immobile. Lasts 3 of your turns.
    EntangleTerrain {
        aura_behaviors => AuraBehaviorSpec::EntangleTerrain;
    },
    /// You may summon Spirits to affected sites. When you summon a Spirit here, give it Charge, and return Evil Presence to its owner's hand.
    EvilPresence {
        terrain_rule => SummonSpiritWithChargeAndReturn;
    },
    /// Lasts 3 of your turns. When the star falls, you may summon a minion from your hand atop an affected site. It strikes each other unit where it lands.
    FallingStar {
        aura_behaviors => AuraBehaviorSpec::SummonThenStrikeOnExpiry;
    },
    /// Affected sites are flooded. They're water sites.
    Flood {
        water_aura => WaterAuraRule::Flood;
    },
    /// Conjure atop an Ordinary or Exceptional site.
    ///
    /// At the start of your turn, destroy this site, and minions atop it, and Hamlet's Ablaze.
    HamletsAblaze {
        single_site_placements => SingleSitePlacement::OrdinaryOrExceptionalSite;
        start_destroy_auras => StartDestroyAura::SurfaceMinionsAndSites;
    },
    /// Minions here have "Tap → Gain (1)."
    Homecoming {
        terrain_rule => TapForMana(1);
    },
    /// At the end of your turn, summon a
    /// Foot Soldier token to each affected enemy site with no units. Lasts 3 of your turns.
    Invasion {
        aura_behaviors => AuraBehaviorSpec::SummonFootSoldiers;
    },
    /// You may summon fire minions to affected sites.
    ///
    /// Allied fire minions occupying affected sites have +1 power.
    Jihad {
        aura_summon: paragraph => AuraFieldRule::AlliedFireBuff;
        aura_field: paragraph => AuraFieldRule::AlliedFireBuff;
    },
    /// Whenever a minion enters an affected water site, submerge it and return Mariner's Curse to its owner's hand.
    MarinersCurse {
        terrain_rule => SubmergeOnWaterEntryAndReturn;
    },
    /// Whenever an affected site takes damage, banish a minion from your cemetery to prevent it. If you can't, dispel this.
    MortalSoil {
        terrain_rule => BanishDeadMinionToPreventSiteDamage;
    },
    /// Whenever a Spirit or Undead minion occupies affected land sites, burrow it.
    RestInPeace {
        terrain_rule => BurrowSpiritOrUndeadOnLand;
    },
    /// Conjure Salt the Earth to a single site, destroying it.
    ///
    /// Sites can't be played here.
    SaltTheEarth {
        single_site_placements => SingleSitePlacement::AnySite;
        terrain_rule => DestroyAndBlockSitePlay;
    },
    /// Affected sites and units atop them can't be attacked or intercepted.
    ///
    /// At the start of your turn, dispel Sandstorm.
    Sandstorm {
        aura_behaviors => AuraBehaviorSpec::CombatShield;
    },
    /// Minions occupying affected sites are silenced.
    Silence {
        layers => SilenceArea;
    },
    /// Conjure Sow the Earth to a single void square, playing your top site there.
    ///
    /// This site provides double mana and threshold.
    SowTheEarth {
        single_site_placements => SingleSitePlacement::EmptyVoid;
        terrain_rule => PlayAtlasTopAndDoubleIncome;
    },
    /// Avatars here can't leave, heal, or be defended.
    SphereOfAnimosity {
        site_aura_static => SiteAuraStaticRuleSpec::RestrictAvatars;
    },
    /// You may summon minions to affected sites.
    SummoningSphere {
        aura_summon => AuraFieldRule::SummonAnyMinion;
    },
    /// Whenever you cast a Beast or Faerie to an affected site, draw a spell. Dispel if an affected site is successfully attacked.
    SylvanSplendor {
        cast_response.clauses(&["CastReaction/0", "Trigger/0"]) => CastResponse::BeastOrFaerieOnAffectedSite {
            spells: 1,
            dispel_on_attack: true,
        };
    },
    /// At the end of your turn, the weakest minion occupying affected sites dies. If tied, choose one. Dispel if none die.
    TheBlackPlague {
        site_aura_end_triggers.at(SiteAuraEndTiming::ControllerTurn) => SiteAuraEndEffect::KillWeakest;
    },
    /// At the start of your turn, destroy affected sites and flood the resulting Rubble. Submerge everything atop them and dispel The Great Drowning of Men.
    TheGreatDrowningOfMen {
        start_destroy_auras => StartDestroyAura::DestroyFloodSubmerge;
    },
    /// At the end of your turn, the strongest minion occupying affected sites dies. If tied, choose one. Dispel if none die.
    TheGreatFamine {
        site_aura_end_triggers.at(SiteAuraEndTiming::ControllerTurn) => SiteAuraEndEffect::KillStrongest;
    },
    /// At the end of your turn, deal 3 damage to a random unit atop affected sites, then you may move Thunderstorm one step.
    ///
    /// Lasts 3 of your turns.
    Thunderstorm {
        aura_behaviors => AuraBehaviorSpec::DamageRandomThenMayStep { damage: 3 };
    },
    /// Conjure atop the border of a site you control.
    ///
    /// Minions with Airborne or 2 or less power can't traverse Wall of Air.
    WallOfAir {
        wall => WallRuleSpec::BlockAir;
    },
    /// Conjure atop the border of an allied site.
    ///
    /// Whenever an enemy traverses this wall
    /// on the ground, it takes 2 damage.
    WallOfBrambles {
        wall => WallRuleSpec::Thorns;
    },
    /// Conjure atop the border of a site you control.
    ///
    /// Whenever a unit passes through Wall of Fire, it takes 3 damage.
    WallOfFire {
        wall => WallRuleSpec::Burn;
    },
    /// Conjure atop the border of a site you control.
    ///
    /// Units can't traverse Wall of Ice on the ground.
    WallOfIce {
        wall => WallRuleSpec::BlockGround;
    },
    /// Conjure Wildfire atop a single site nearby.
    ///
    /// At the end of each turn, each unit here takes 3 damage, then move Wildfire to an adjacent location it hasn't visited before. If none remain, dispel Wildfire.
    Wildfire {
        site_aura_end_triggers.at(SiteAuraEndTiming::EveryTurn) => SiteAuraEndEffect::Spread { damage: 3 };
        single_site_placements => SingleSitePlacement::NearbySite;
    },
    /// At the start of your turn, destroy affected sites and everything here, including Year of the Blaze.
    YearOfTheBlaze {
        start_destroy_auras => StartDestroyAura::AllAndArtifacts;
    },
    /// Conjure to a single site. At the start of your turn, deal damage to each unit at affected sites, then destroy everything in this square: 5 at its site, 3 at each orthogonally adjacent site, and 1 at each diagonally adjacent site.
    RiteOfEruption {
        printed => PrintedRule::EruptAtTurnStart;
        single_site_placements => SingleSitePlacement::AnySite;
    },
    /// Minions and artifacts atop affected sites are disabled.
    ManMadeIceAge {
        site_aura_static => SiteAuraStaticRuleSpec::DisableSurfacePermanents;
    },
    /// At the end of each turn, minions on the surface burn. Those here take 20 damage, those elsewhere take 1. Then the sun moves one step westward, or it is dispelled.
    NoneSurviveTheSun {
        site_aura_end_triggers.at(SiteAuraEndTiming::EveryTurn) => SiteAuraEndEffect::Sun { here: 20, elsewhere: 1 };
    },
}
