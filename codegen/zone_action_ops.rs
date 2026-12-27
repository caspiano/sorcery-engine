/// The first action resolves completely before the caster chooses a draw pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneAction {
    PullIntoWater,
    RecycleUniques,
}
