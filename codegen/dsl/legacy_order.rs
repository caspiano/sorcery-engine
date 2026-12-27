//! Frozen output order for tables that historically used a different order
//! from the catalogue. In particular, sequence indices are replay IDs.
//! This is compatibility data only. New declarations append automatically.

macro_rules! order {
    (artifact) => { &[
        "Lance", "IronManTalus", "FlamingSword", "GrimGuisarme", "WickerManikin", "JustARock",
        "_13TreasuresOfBritain", "Hemogolem", "TombstoneWardens",
    ] };
    (aura_behaviors) => { &["Blizzard", "Sandstorm", "EntangleTerrain", "FallingStar", "Invasion", "Thunderstorm"] };
    (aura_field) => { &[
        "Crusade", "Jihad", "Eclipse", "AMidsummerNightsDream",
    ] };
    (aura_summon) => { &[
        "Crusade", "Jihad", "Eclipse", "SummoningSphere",
    ] };
    (collection_genesis) => { &[
        "MoltenMaar", "ForlornKeep", "ForsakenCrypt", "PeculiarPort", "TroubledTown",
    ] };
    (combat) => { &[
        "AlbespinePikemen", "DustDevil", "EscyllionCyclops", "IntrepidHero", "Boudicca",
        "LordOfFear", "GranaryRats", "LordOfUnland", "Crawler", "CrawlingCongregation",
        "Flagellant",
    ] };
    (conditional_keywords) => { &["Nanurluk", "TheWhiteDeath"] };
    (deck_look) => { &[
        "Observatory", "Crossroads", "KelpCavern",
    ] };
    (end_turn_policy) => { &[
        "ConquerorWorm", "GneissgnathGnomes", "PanoramaManticore", "TorshammarTrinket", "WarpSpasm",
    ] };
    (entry_copy) => { &[
        "SelfsameSimulacrum", "Mimic", "EvilTwin",
    ] };
    (equipment_ranged_range) => { &[
        "FailNotBow", "TruesightCrossbow", "PeacemakerArbalest",
    ] };
    (genesis_simple) => { &[
        "AridDesert", "AccursedDesert", "HummingHummocks",
    ] };
    (genesis_zone) => { &[
        "FrontierSettlers", "CauldronCrones", "EmberleafDryad", "ReedCordMeasurer",
    ] };
    (hook_deathrite) => { &[
        "Bitten", "CandlemasMonks", "ClayGolem", "CrownPrince", "MartyrsOfTomorrow",
        "SacredScarabs", "SacredStag", "SirLamorak", "SirMordred", "SirTomThumb", "Hemogoblin",
    ] };
    (immediate_magic) => { &[
        "Consecrate", "CriticalStrike", "Desecrate", "FeignDeath", "FireHarpoons", "GiftOfTheRaven",
        "GroundSlam", "HowlFromBeyond", "Infiltrate", "IntoTheAbyss", "KissOfJudas",
        "Necronomiconcert", "Onslaught", "SearingTruth", "ShieldWall", "SpinAttack", "Telekinesis",
        "TrialByWater", "TwistOfFate",
    ] };
    (income) => { &[
        "CaerleonUponUsk", "TheColourOutOfSpace", "Avalon", "CityOfPlenty", "MyrrhsTrophyRoom",
    ] };
    (instructions) => { &["BlackCat", "KytheraMechanism"] };
    (minion_condition) => { &[
        "EnragedFamiliar", "AvengingAngel", "HollowOne", "KeeningBanshee", "CastleHaunt",
        "FelbogFrogMen", "BarrowWight", "BoneJumble", "FowlBones", "ZombieBruiser",
    ] };
    (minion_entry) => { &[
        "TusslinTrolls", "SlimyMutants", "Sinterfee", "YoungMasterDamion", "WinterNymph",
        "TvinnaxBerserker", "StygianArchers", "Screamer", "ShamelessSquire", "SistersOfAvalon",
        "Slobbermaw", "TaxCollector", "TownPriest",
    ] };
    (minion_passive) => { &[
        "DalceanPhalanx", "EastWestDragon", "BlackKnight", "GossamerGhost", "GrandOldBoar",
        "SirMorien", "SaracenRaiders", "SaracenScout", "WeatheredTrunks", "WhiteKnight",
        "TideNaiads", "PhantasmalShade", "RowdyBoys", "Sawbones", "SirIronside", "Wolpertinger",
        "OutbackStrider", "SedgeCrabs", "SirPelleas", "TheDoomOfDilmun", "RoamingMonster",
        "ZeppelinOfZealots", "StoneGazeGorgons", "SirLancelot", "StompingMammoth", "MossTroll",
        "PhaseAssassin", "VaristusTheEvictor", "WayfaringPilgrim", "IgnisRex",
    ] };
    (minion_trigger) => { &[
        "SirGareth", "XeraphineKonrul", "TheGreenKnight", "TvinnaxBerserker", "ArchangelGabriel",
        "ArchangelMichael", "ArchangelRaphael", "CarrionBeetles", "Dreadwing", "MiracleWorkers",
        "RedmaneHyena", "VileImp",
    ] };
    (movement) => { &["OldSaltAnchorman", "DriftwoodMarrows", "UnlandEel", "Adtonitum"] };
    (permanent_static) => { &[
        "ArcadeOfBones", "Bailey", "ColdIronRod", "Crucifix", "Scarecrow", "PanpipesOfPnom",
        "Templar",
    ] };
    (printed) => { &[
        "RiteOfEruption", "ThinIce", "DefilerSpire", "IAmColossus",
    ] };
    (redirections) => { &[
        "Bruin", "GoatForAzazel", "SirGawain", "RoyalBodyguard",
    ] };
    (rule_permissions) => { &[
        "Bedrock", "BluecapKnockers", "DeVermisMysteriis", "RiverOfFlame",
    ] };
    (sequence) => { &[
        "Backstab", "CorpseExplosion", "DozmaryPool", "FlankingManeuver", "GraspingGround",
        "HarpyonUrge", "ImperialRoad", "Joust", "Knighthood", "LeapAttack", "LedAstray", "Lure",
        "Scatter", "ShatterStrike", "TacticalMove", "TradeEncampment", "WhirlingBlades",
    ] };
    (single_site_placements) => { &[
        "CastlesAblaze", "HamletsAblaze", "RiteOfEruption", "SaltTheEarth", "SowTheEarth",
        "Wildfire",
    ] };
    (site_activation) => { &[
        "AnnualFair", "Vesuvius", "TempleOfMoloch", "TheManorAtDaperyllHill", "BabaYagasHut",
    ] };
    (site_aura_end_triggers) => { &[
        "TheBlackPlague", "TheGreatFamine", "NoneSurviveTheSun", "Wildfire",
    ] };
    (site_aura_static) => { &[
        "ManMadeIceAge", "CursedIron", "SphereOfAnimosity", "StandingStones", "DomeOfOsiros",
    ] };
    (site_board) => { &[
        "SmokestacksOfGnaak", "FieldsOfPhyxis", "Floodplain", "VindictiveNation", "CursedLand",
        "BoulevardOfBones",
    ] };
    (site_modifier) => { &[
        "CityOfGlass", "CityOfSouls", "CityOfTraitors", "PristineParadise", "Rubble", "WeddingHall",
        "Hellmouth", "Iceberg", "RootsOfYggdrasil", "DarkAlley", "OldMortimersDen",
    ] };
    (site_modifier_genesis) => { &[
        "Bog", "GhostTown", "DarkTower", "GothicTower", "LoneTower", "Beacon", "TadpolePool",
        "BabblingBrook", "SilentHills", "Leadworks", "Quagmire", "SmolderingHollow", "SporeSpouts",
        "OrpheusCrossing",
    ] };
    (site_placements) => { &[
        "Mirage", "Cornerstone", "EdgeOfTheWorld", "HeirloomLost", "MirrorRealm", "RiftValley",
    ] };
    (site_static) => { &[
        "RiverOfBlood", "Scoria", "Tundra", "ConsecratedGround", "SeaOfAsh", "DonnybrookInn",
        "TournamentGrounds",
    ] };
    (site_trigger) => { &[
        "InnsmouthDock", "RiverRapids", "WutheringHeights", "AstralAlcazar", "MismanagedMortuary",
        "WormelowTump", "DreadThicket", "EndlessFence", "GreatWall", "ImpenetrableCopse",
        "KorCrematory", "MountainPass", "MountUssarSanctuary", "WateryGrave", "Permafrost",
        "PilgrimsShrine", "SecretTunnel", "UpdraftRidge", "Mudflow", "FaeCity", "ShrikeOrchard",
        "SoldOutCemetery", "TrollBridge",
    ] };
    (start_destroy_auras) => { &[
        "CastlesAblaze", "HamletsAblaze", "YearOfTheBlaze", "TheGreatDrowningOfMen",
    ] };
    (start_turn_policy) => { &[
        "CraveGolem", "GuileSirens", "SeelieCourt", "Seer", "Treasure", "UnseelieCourt",
        "ToothFaeries", "WeddingHall",
    ] };
    (turn_choice) => { &[
        "MoverOfMountains", "HibernalLegion", "LocustsOfIllyria", "Regurgitator", "Runeling",
    ] };
    (unit_activated) => { &[
        "AbaddonSuccubus", "AriaWraith", "FrozenHorror", "GloamToads", "AvatarOfFire", "FrostMage",
        "Flamecaller", "DracoCorvus", "CoyNixie", "BullDemonsOfAdum", "MaidenMotherCrone",
        "VrilRevenant", "QueenGuinevere", "WillingTribute", "Spearmarshal", "BookBurners",
        "Clairvoyant", "YokaiKappas", "NimbusJinn", "StiffPitchWitch", "SouthpawDyrodor",
        "SirTristan", "ThunderingGiant", "VesperSwarm",
    ] };
    (unit_genesis) => { &[
        "ArchangelSamael", "BaneOfAventis", "CemeteryRats", "Crucifix", "DeathDealer",
        "DeepSeaMermaids", "Flayer", "FullTiltGoliaths", "MasterNecromancer", "Nightwatchmen",
        "NoviceNecromancer", "Scarecrow", "ShrineOfTheDragonlord", "SirMorien",
        "SlumberingGiantess", "StaticServant", "WraetannisTitan",
    ] };
    (unit_rule_abilities) => { &[
        "AncientDragon", "Vikings", "MidlandArmy", "DraconianBonekite", "FieldLaborers",
        "DiluvianKraken", "DoctorDemetrius", "CrankyOverseer", "Golgor", "SwealandLongship",
    ] };
    (unit_transports) => { &[
        "HaastEagle", "Hyperparasite", "PhantomSteed", "ZephyranneAirship", "Stagecoach",
    ] };
    (wall) => { &[
        "WallOfAir", "WallOfIce", "WallOfBrambles", "WallOfFire",
    ] };
    ($other:ident) => { &[] };
}
pub(crate) use order;

pub(crate) const fn rank(order: &[&str], symbol: &str) -> usize {
    let mut i = 0;
    while i < order.len() {
        if order[i].len() == symbol.len() {
            let mut j = 0;
            while j < symbol.len() && order[i].as_bytes()[j] == symbol.as_bytes()[j] {
                j += 1;
            }
            if j == symbol.len() {
                return i;
            }
        }
        i += 1;
    }
    usize::MAX
}

pub(crate) const fn insert<T>(values: &mut [T], ranks: &mut [usize], mut i: usize, rank: usize) {
    ranks[i] = rank;
    while i > 0 && ranks[i - 1] > rank {
        values.swap(i - 1, i);
        ranks.swap(i - 1, i);
        i -= 1;
    }
}

#[test]
fn new_declarations_follow_legacy_entries_and_keep_their_relative_order() {
    let rows = ["NewSpell", "KytheraMechanism", "NewSite", "BlackCat", "BlackCat"];
    let mut indices = [0, 1, 2, 3, 4];
    let mut ranks = [0; 5];
    for i in 0..rows.len() {
        let key = rank(order!(instructions), rows[i]);
        insert(&mut indices, &mut ranks, i, key);
    }
    assert_eq!(indices, [3, 4, 1, 0, 2]);
}
