#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TerrainRule {
SubmergeOnWaterEntryAndReturn,
SummonSpiritWithChargeAndReturn,
BanishDeadMinionToPreventSiteDamage,
BurrowSpiritOrUndeadOnLand,
DestroyAndBlockSitePlay,
PlayAtlasTopAndDoubleIncome,
SilenceMortalsAsBeasts,
SpellDrawLimit(u8),
TapForMana(u8),
GrantVoidTraversal,
ShieldBeastsFromEnemyTargets,
}
