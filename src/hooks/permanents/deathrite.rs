use crate::effects::EffectCtx;
use crate::state::GameState;

pub(super) const HOOKS: &[(&str, fn(&mut GameState, &EffectCtx))] = &[];
