use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const AREA_SILENCE: &[Definition<AreaSilence>] =
    &[cards::AcidRain!(area_silence)];
