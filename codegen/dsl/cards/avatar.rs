use super::*;

printings! { Avatar;
    Animist [Continuous, Ability] {
        avatar_cast_mode: avatar(TEXT).clauses(&[("Static/0", book::Animist::LINE_2)]) => AvatarCastMode::HandMagicAsSpirit { power_per_cost: 1 };
    },
    Archimago [Continuous, Ability] {
        avatar_cast_mode: avatar(TEXT).clauses(&[("Activated/1", book::Archimago::LINE_2)]) => AvatarCastMode::BanishCemeteryMagicCopyOne { offerings: 3 };
    },
    AvatarOfAir [Continuous, Ability] {
        avatar_action: avatar(TEXT).clauses(&[("Activated/0", book::AvatarOfAir::LINE_2)]) => AvatarAction::FlyFromAirSite {
            once_per_turn: true,
            diagonal: true,
        };
    },
    AvatarOfEarth [GrantsPower] {
        layers: avatar(LINE_2) => Terrain(NearbyEarthSites);
    },
    AvatarOfFire [Ability] {
        unit_activated: avatar(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::FireSitesAreFireballsThisTurn };
    },
    AvatarOfWater [Continuous, Ability] {
        water_flood: avatar(TEXT) => WaterFloodRule { diagonal_reach: false, teleport: true, tap_non_submerged: false };
    },
    Battlemage [Continuous] {
        attack_kill: avatar(TEXT).clauses(&[("Strike/0", book::Battlemage::LINE_2)]) => AttackKill::DrawSpells { count: 1, optional: true };
    },
    Bladedancer [Continuous] {
        borrowing: avatar(LINE_2) => StepAfterFirstAttack { may_attack: true };
    },
    Corruptor [Registered] {
        layers: avatar(LINE_2) => ConvertAlliedTypes;
    },
    Deathspeaker [Continuous, Ability] {
        deathspeaker_avatars: avatar(TEXT) => "true";
    },
    Dragonlord [Continuous, Ability, OnEntry, CostModifier] {
        borrowing: avatar(LINE_2) => SetAsideDragon {
            unique: true,
            mana: 3,
            threshold: true,
            until: ThisTurn,
        };
    },
    Druid [Ability, OnEntry] {
        companion_rule: avatar(TEXT).clauses(&[
            ("Activated/1", book::Druid::LINE_2),
            (
                "Static/0",
                "Nearby allied sites have \"Whenever an enemy enters here, it takes 1 damage.\"",
            ),
            ("Activated/2", book::Animist::LINE_1),
            ("Activated/0", book::Druid::LINE_1),
        ]) => CompanionRule::SummonThenFlip {
            first_turn_site_action: Companion::Tawny,
            tap: Companion::Bruin,
            enemy_entry_damage: 1,
        };
    },
    Duplicator [Registered] {
        avatar => named(book::Duplicator::NAME)
        .when("can only contain matching pairs of Uniques")
        .permission("requires_unique_pairs");
        opening_hand: avatar(TEXT).clauses(&[(
            "Setup/0",
            "and you start with only two spells and two sites in hand.",
        )]) => OpeningRule::Hand {
            sites: 2,
            spells: 2,
            sites_in_spellbook: false,
        };
    },
    Elementalist [Provides(&[Air, Earth, Fire, Water])],
    Enchantress [Continuous, OnSpellCast] {
        animation_rule: avatar(TEXT).clauses(&[("SpellCast/0", book::Enchantress::LINE_2)]) => AnimationRule::OnCastMayAnimateAuraUntilNextStart { same_region: true };
    },
    Flamecaller [Continuous, Ability] {
        unit_activated: avatar(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::TapBanishDeadFireMinionsShootProjectile };
    },
    Geomancer [Continuous, Ability] {
        atlas_play: avatar(TEXT).clauses(&[
            ("Activated/1", book::Geomancer::LINE_2),
            (
                "Genesis/0",
                "If you played an earth site, fill a void adjacent to you with Rubble.",
            ),
        ]) => AtlasPlay::ReplaceRubble {
            fill_void_after_earth: 1,
        };
    },
    Harbinger [Continuous, CostModifier],
    Imposter [Continuous, Ability, OnEntry, OnSpellCast, CostModifier, GrantsPower] {
        borrowing: avatar(LINE_2) => BanishAvatar {
            mana: 3,
            until: Mask,
        };
    },
    Interrogator [Continuous] {
        battle_rule: avatar(LINE_2) => DrawOnAvatarStrikeUnlessPaid { life: 3 };
    },
    Ironclad [Registered] {
        prevent: avatar(LINE_2) => Unit(Reduce(2));
    },
    Magician [Registered] {
        opening_hand: avatar(TEXT).clauses(&[("Static/0", book::Magician::LINE_1)]) => OpeningRule::Hand {
            sites: 0,
            spells: 7,
            sites_in_spellbook: true,
        };
    },
    Necromancer [Ability] {
        avatar_activation: avatar(TEXT).clauses(&[("Activated/0", book::Necromancer::LINE_2)]) => AvatarActivation::SummonHere {
            token: crate::catalog::OutputCard::Skeleton,
            mana: 1,
            once: true,
        };
    },
    Pathfinder [Continuous, Ability] {
        avatar => named(book::Pathfinder::NAME)
        .when("atlas can’t contain duplicates")
        .permission("requires_unique_atlas");
        opening_hand: avatar(TEXT).clauses(&[("Setup/0", "Draw no sites during setup.")]) => OpeningRule::Hand {
            sites: 0,
            spells: 3,
            sites_in_spellbook: false,
        };
        atlas_play: avatar(TEXT).clauses(&[("Activated/0", book::Pathfinder::LINE_2)]) => AtlasPlay::TopAdjacentOnly { move_there: true };
    },
    Persecutor [Continuous, Ability] {
        avatar_activation: avatar(TEXT).clauses(&[("Activated/0", book::Persecutor::LINE_2)]) => AvatarActivation::StepTowardClosestEvil {
            may_brand_enemy: true,
        };
    },
    RealmEater [Ability] {
        borrowing: avatar(TEXT) => DestroyStruckSite {
            immobilize: true,
            digest: 1,
        };
    },
    Savior [Ability] {
        avatar_activation: avatar(TEXT).clauses(&[("Activated/0", book::Savior::LINE_2)]) => AvatarActivation::WardNewMinion { mana: 1 };
    },
    Seer [Continuous] {
        start_turn_policy => (
            "Avatar",
            TurnText::line(
                book::Seer::LINE_2,
            ),
            StartTurnPolicySpec::PeekTopSiteOrSpellMayBottom,
        );
    },
    Sorcerer [Ability] {
        avatar_activation: avatar(TEXT).clauses(&[("Activated/0", book::Sorcerer::LINE_2)]) => AvatarActivation::TapDraw { spells: 1 };
    },
    Sparkmage [Continuous, Ability] {
        avatar_action: avatar(TEXT).clauses(&[("Activated/0", book::Sparkmage::LINE_2)]) => AvatarAction::TapRandomDamageByAirCast {
            exclude_self: true,
            diagonal: true,
        };
    },
    Spellslinger [Registered] {
        opening_hand: avatar(TEXT).clauses(&[("Setup/0", book::Spellslinger::LINE_1)]) => OpeningRule::Hand {
            sites: 3,
            spells: 4,
            sites_in_spellbook: false,
        };
    },
    Templar [OnSpellCast, CostModifier] {
        permanent_static: avatar(LINE_2) => PermanentStaticRuleSpec::DiscountFirstKnight { discount: 1 };
    },
    Waveshaper [Continuous, Ability] {
        water_flood: avatar(TEXT) => WaterFloodRule { diagonal_reach: true, teleport: false, tap_non_submerged: true };
    },
    Witch [Continuous, Ability] {
        relic_event: avatar(TEXT).clauses(&[("Activated/0", book::Witch::LINE_2)]) => RelicEvent::TapCurseAvatar {
            tax: 1,
            loss: 2,
            penalty: 3,
        };
    },
    FrostMage [Ability] {
        unit_activated: avatar(LINE_2) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::EncaseNearbyMinionInIce { mana_cost: 2, air_threshold: 2, water_threshold: 2 } };
    },
    Lavamancer [Continuous, Ability] {
        rift_action: avatar(TEXT).clauses(&[("Activate/0", book::Lavamancer::LINE_2)]) => RiftAction::SplitAndDamageNearRubble {
            earth: 2,
            fire: 2,
            mana: 3,
            damage: 1,
        };
    },
    Seeker [GrantsKeywords] {
        map_bonus: avatar(TEXT).clauses(&[(
            "Static/0",
            "Tap → Play or draw a site. Differently-marked Treasure Maps count as having different names when building your Spellbook, and each gives the bearer Movement +1.",
        )]) => MapBonus::MarkedDocuments {
            distinct: true,
            movement: 1,
        };
    },
}
