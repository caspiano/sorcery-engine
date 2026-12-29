use crate::dsl::cards;
use super::*;

#[derive(Clone, Copy)]
enum Terrain { Land, Water }
use Terrain::{Land, Water};

const fn opponent_buries(terrain: Terrain, draw: u8) -> PermanentRule {
    PermanentRule::OpponentBuries { water: matches!(terrain, Water), draw }
}

cards::register! {
    pub(crate) RULES: (&str, &str, PermanentRule) => permanent_rule;
}
