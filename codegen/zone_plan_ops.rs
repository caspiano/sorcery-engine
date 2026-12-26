#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZonePlan {
    CollectionForm { form: OutputCard, water: u8 },
    MortalToEvilFromHand,
    BindUntilSpellcaster { on_entry: bool },
    DrawDistinctEvilMinions { top: u8, up_to: u8 },
    LinkContiguousSites { water: bool },
    RevealAndBanish { caster_chooses_if_evil: bool },
    BanishNamedSpellFromOpponentZones,
    DestroyChosenAlliedSitesAndContents,
    ThenDraw(ZoneAction),
    LinkTwoSites,
    MayTransformFromTop { look: u8 },
    DisableThenMayTransformAtStart { form: OutputCard },
    MatchSacrificesByType,
}

/// The first action resolves completely before the caster chooses a draw pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneAction {
    PullIntoWater,
    RecycleUniques,
}
