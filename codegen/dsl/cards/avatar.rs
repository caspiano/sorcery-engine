use super::*;

printings! { Avatar;
    /// Tap → Play or draw a site.
    ///
    /// You may cast magics in your hand as Spirits with power equal to their cost.
    Animist {
        avatar_cast_mode.clauses(&["Static/0"]) => AvatarCastMode::HandMagicAsSpirit { power_per_cost: 1 };
    },
    /// Tap → Play or draw a site.
    ///
    /// Banish three magic spells in your cemetery → Cast a copy of one of them.
    Archimago {
        avatar_cast_mode.clauses(&["Activated/1"]) => AvatarCastMode::BanishCemeteryMagicCopyOne { offerings: 3 };
    },
    /// Tap → Play or draw a site.
    ///
    /// Once on your turn, if you occupy an Air site, you may fly a unit atop it to a nearby site.
    AvatarOfAir {
        avatar_action.clauses(&["Activated/0"]) => AvatarAction::FlyFromAirSite {
            once_per_turn: true,
            diagonal: true,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// You have +1 power for each nearby earth site.
    AvatarOfEarth {
        layers: closing => Terrain(NearbyEarthSites);
    },
    /// Tap → Play or draw a site.
    ///
    /// Tap → This turn, fire sites in your hand are also Fireballs.
    AvatarOfFire {
        unit_activated: closing => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::FireSitesAreFireballsThisTurn };
    },
    /// Tap → Play or draw a site.
    ///
    /// Tap → Flood a site adjacent to your body of water until you do so again. You may teleport there.
    AvatarOfWater {
        water_flood => WaterFloodRule { diagonal_reach: false, teleport: true, tap_non_submerged: false };
    },
    /// Tap → Play or draw a site.
    ///
    /// Whenever Battlemage attacks and kills an enemy, you may draw a spell.
    Battlemage {
        attack_kill.clauses(&["Strike/0"]) => AttackKill::DrawSpells { count: 1, optional: true };
    },
    /// Tap → Play or draw a site.
    ///
    /// After her first attack each turn, Bladedancer may take a step. When she does, she may attack a unit there.
    Bladedancer {
        borrowing: closing => StepAfterFirstAttack { may_attack: true };
    },
    /// Tap → Play or draw a site.
    ///
    /// Your Beasts are Monsters, your Mortals are Undead, and your Angels are Demons.
    Corruptor {
        layers: closing => ConvertAlliedTypes;
    },
    /// Tap → Play or draw a site.
    ///
    /// You may banish a dead minion each turn to cast a copy of it, and for (0) if you’re on Death’s Door. The copy enters the realm, uses its Genesis, then is banished.
    Deathspeaker {
        deathspeaker_avatars => true;
    },
    /// Tap → Play or draw a site.
    ///
    /// Before setup, set aside a Unique Dragon. Once on your turn, if you meet its threshold, you may pay (3) to gain its abilities this turn.
    Dragonlord {
        borrowing: closing => SetAsideDragon {
            unique: true,
            mana: 3,
            threshold: true,
            until: ThisTurn,
        };
    },
    /// Tap → Play or draw a site. If this is your first turn, summon Tawny here.
    ///
    /// Tap → Summon Bruin here. Flip this card.
    Druid {
        companion_rule.clauses(&["Activated/1", "Static/0", "Activated/2", "Activated/0"]) => CompanionRule::SummonThenFlip {
            first_turn_site_action: Companion::Tawny,
            tap: Companion::Bruin,
            enemy_entry_damage: 1,
        };
    },
    /// Your spellbook and atlas can only contain matching pairs of Uniques and you start with only two spells and two sites in hand.
    ///
    /// Tap → Play or draw a site.
    Duplicator {
        avatar: named => DeckRule::MatchingUniquePairs;
        opening_hand.clauses(&["Setup/0"]) => OpeningRule::Hand {
            sites: 2,
            spells: 2,
            sites_in_spellbook: false,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// You have an additional (E)(F)(W)(A).
    Elementalist {
        intrinsic [Provides(&[Air, Earth, Fire, Water])];
        from_text;
    },
    /// Tap → Play or draw a site.
    ///
    /// Whenever you cast a spell, you may animate target aura until your next turn. It’s an aura minion with power equal to its cost.
    Enchantress {
        animation_rule.clauses(&["SpellCast/0"]) => AnimationRule::OnCastMayAnimateAuraUntilNextStart { same_region: true };
    },
    /// Tap → Play or draw a site.
    ///
    /// Tap, Banish all your dead fire minions → Shoot a projectile. It deals damage equal to to the sum of their (F).
    Flamecaller {
        unit_activated: closing => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::TapBanishDeadFireMinionsShootProjectile };
    },
    /// Tap → Play or draw a site. If you played an earth site, fill a void adjacent to you with Rubble.
    ///
    /// Tap → Replace an adjacent Rubble with the topmost site of your atlas.
    Geomancer {
        atlas_play.clauses(&["Activated/1", "Genesis/0"]) => AtlasPlay::ReplaceRubble {
            fill_void_after_earth: 1,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// On setup, determine three random squares. Once on your turn, you can cast a minion to one of them and for (1) less.
    Harbinger = from_text,
    /// Tap → Play or draw a site.
    ///
    /// (3) → Banish an Avatar from your collection to mask yourself. Gain their abilities until damaged or until you put on a new mask.
    Imposter {
        borrowing: closing => BanishAvatar {
            mana: 3,
            until: Mask,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// Whenever an ally strikes an enemy Avatar, draw a spell unless they pay 3 life.
    Interrogator {
        battle_rule: closing => DrawOnAvatarStrikeUnlessPaid { life: 3 };
    },
    /// Tap → Play or draw a site.
    ///
    /// Takes 2 less damage.
    Ironclad {
        prevent: closing => Unit(Reduce(2));
    },
    /// You have no atlas, but your spellbook may contain sites, and you start with seven cards.
    ///
    /// Tap → Play a site.
    Magician {
        opening_hand.clauses(&["Static/0"]) => OpeningRule::Hand {
            sites: 0,
            spells: 7,
            sites_in_spellbook: true,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// Once on your turn, you may pay (1) to summon a Skeleton token here.
    Necromancer {
        avatar_activation.clauses(&["Activated/0"]) => AvatarActivation::SummonHere {
            token: crate::catalog::OutputCard::Skeleton,
            mana: 1,
            once: true,
        };
    },
    /// Your atlas can’t contain duplicates. Draw no sites during setup.
    ///
    /// Tap → If able, play the topmost site of your atlas to an adjacent location and move there.
    Pathfinder {
        avatar: named => DeckRule::UniqueAtlas;
        opening_hand.clauses(&["Setup/0"]) => OpeningRule::Hand {
            sites: 0,
            spells: 3,
            sites_in_spellbook: false,
        };
        atlas_play.clauses(&["Activated/0"]) => AtlasPlay::TopAdjacentOnly { move_there: true };
    },
    /// Tap → Play or draw a site.
    ///
    /// Once on your turn, Persecutor may step toward the closest Evil, or brand an enemy so your cards treat them as Evil this turn.
    Persecutor {
        avatar_activation.clauses(&["Activated/0"]) => AvatarActivation::StepTowardClosestEvil {
            may_brand_enemy: true,
        };
    },
    /// Tap → Play, draw, or digest a site.
    ///
    /// Destroys sites it successfully attacks, then becomes immobile until it digests.
    RealmEater {
        borrowing => DestroyStruckSite {
            immobilize: true,
            digest: 1,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// (1) → Ward a minion that was summoned this turn.
    Savior {
        avatar_activation.clauses(&["Activated/0"]) => AvatarActivation::WardNewMinion { mana: 1 };
    },
    /// Tap → Play or draw a site.
    ///
    /// At the start of your turn, look at your topmost site or spell. You may put it on the bottom of its deck.
    Seer {
        start_turn_policy: turn(closing) => StartTurnPolicySpec::PeekTopSiteOrSpellMayBottom;
    },
    /// Tap → Play or draw a site.
    ///
    /// Tap → Draw a spell.
    Sorcerer {
        avatar_activation.clauses(&["Activated/0"]) => AvatarActivation::TapDraw { spells: 1 };
    },
    /// Tap → Play or draw a site.
    ///
    /// Tap → Target nearby location. Deal damage to another random unit there equal to the sum of (A) on spells you've cast this turn.
    Sparkmage {
        avatar_action.clauses(&["Activated/0"]) => AvatarAction::TapRandomDamageByAirCast {
            exclude_self: true,
            diagonal: true,
        };
    },
    /// Start the game with 4 spells in hand.
    ///
    /// Tap → Play or draw a site.
    Spellslinger {
        opening_hand.clauses(&["Setup/0"]) => OpeningRule::Hand {
            sites: 3,
            spells: 4,
            sites_in_spellbook: false,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// The first Knight, Sir, or Dame you cast each turn costs (1) less.
    Templar {
        permanent_static: closing => PermanentStaticRuleSpec::DiscountFirstKnight { discount: 1 };
    },
    /// Tap → Play or draw a site.
    ///
    /// Tap → Flood a site near your body of water until you do so again. Tap minions without submerge there. They don't untap the next time they would.
    Waveshaper {
        water_flood => WaterFloodRule { diagonal_reach: true, teleport: false, tap_non_submerged: true };
    },
    /// Tap → Play or draw a site.
    ///
    /// Tap → Curse target Avatar, choose one: Their spells cost (1) more to cast on their next turn, they lose 2 life, or they have -3 power until your next turn.
    Witch {
        relic_event.clauses(&["Activated/0"]) => RelicEvent::TapCurseAvatar {
            tax: 1,
            loss: 2,
            penalty: 3,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// (A)(A)(W)(W), (2), Once on your turn → Encase target nearby minion in ice. It is disabled and takes no damage until your next turn.
    FrostMage {
        unit_activated: closing => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::EncaseNearbyMinionInIce { mana_cost: 2, air_threshold: 2, water_threshold: 2 } };
    },
    /// Tap → Play or draw a site.
    ///
    /// (E)(E)(F)(F), (3) → Pull apart a partial row or column, filling the resulting void with Rubble that deals 1 damage to minions near it.
    Lavamancer {
        rift_action.clauses(&["Activate/0"]) => RiftAction::SplitAndDamageNearRubble {
            earth: 2,
            fire: 2,
            mana: 3,
            damage: 1,
        };
    },
    /// Tap → Play or draw a site.
    ///
    /// Differently-marked Treasure Maps count as having different names when building your Spellbook, and each gives the bearer Movement +1.
    Seeker {
        map_bonus.clauses(&["Static/0"]) => MapBonus::MarkedDocuments {
            distinct: true,
            movement: 1,
        };
    },
}
