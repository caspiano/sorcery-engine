use crate::catalog::book_of_blessings::Deferred;
use crate::cards::CardId;
use crate::ecs::{driver::Driver, geometry};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, DeckChoice, FootprintRotation, check_state_based_with};
use crate::generated_rule_permissions::RelocationSpell;
use crate::grid::{Loc, Region, nearby_mask};
use crate::catalog::cage::Arrivals;
use crate::state::{GameState, Phase, PlayerId};
use crate::unit_magic::FinalZone;
use smallvec::SmallVec;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
#[cfg_attr(feature = "ecs-replay", serde(tag = "variant", content = "fields"))]
enum Stage {
    Teleport,
    AtSite {
        sq: u8,
        #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
        subject: Option<u16>,
    },
    AfterMove { unit_id: u16, from: Loc, to: Loc },
    Draw,
    Finished,
}
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct BlinkState {
    player: PlayerId,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    zone: Option<FinalZone>,
    source: CardId,
    stage: Stage,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Deferred::is_empty"))]
    blessings: Deferred,
}

#[derive(Clone, Debug)]
pub(crate) struct Blink {
    driver: Box<Driver<BlinkState, Action, ()>>,
    arrivals: Option<Box<Arrivals>>,
}

#[cfg(feature = "ecs-replay")]
impl serde::Serialize for Blink {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Snapshot<'a> {
            #[serde(flatten)]
            state: BlinkState,
            frame: &'a Driver<BlinkState, Action, ()>,
            #[serde(skip_serializing_if = "Option::is_none")]
            arrivals: Option<&'a Arrivals>,
        }
        Snapshot {
            state: self.payload(),
            frame: &self.driver,
            arrivals: self.arrivals.as_deref(),
        }
        .serialize(serializer)
    }
}

pub(crate) fn handles(card: CardId) -> bool {
    matches!(card.relocation(), Some(RelocationSpell::TeleportAllyToSurface | RelocationSpell::TeleportAllyThenDraw { .. }))
}

pub(crate) fn start(state: &mut GameState, ctx: EffectCtx, zone: FinalZone, blessings: Deferred) {
    let blink = BlinkState {
        player: ctx.controller,
        zone: Some(zone),
        source: ctx.source_card,
        stage: match ctx.source_card.relocation() {
            Some(RelocationSpell::TeleportAllyToSurface) => ctx.target_sq
                .filter(|&sq| state.sites[usize::from(sq)].is_some())
                .map_or(Stage::Finished, |sq| Stage::AtSite { sq, subject: None }),
            Some(RelocationSpell::TeleportAllyThenDraw { .. }) => Stage::Teleport,
            _ => unreachable!("expected an ally teleport"),
        },
        blessings,
    };
    ask(state, blink);
}

/// A unit's own ability can specify who teleports to the chosen site.
/// It carries no spell card and offers the same legal orientations.
pub(crate) fn teleport_self(state: &mut GameState, unit: crate::state::Unit, sq: u8) {
    ask(state, BlinkState {
        player: unit.controller,
        zone: None,
        source: unit.card,
        stage: Stage::AtSite { sq, subject: Some(unit.id) },
        blessings: Deferred::default(),
    });
}

fn ask(state: &mut GameState, mut blink: BlinkState) {
    let mut choices = SmallVec::<[Action; 4]>::new();
    blink.offer(state, blink.player, |action| choices.push(action));
    if choices.is_empty() {
        if matches!(blink.next_stage(), Stage::Finished) {
            if let Some(zone) = blink.zone { zone.transfer(state); }
            return;
        }
        blink.stage = Stage::Draw;
        blink.offer(state, blink.player, |action| choices.push(action));
    }
    let mut driver = Driver::from_ids(state.frame_ids);
    let root = driver.push(None, blink).expect("available Blink frame ID");
    driver
        .ask_choices(
            root,
            blink.player.try_into().expect("valid Blink owner"),
            choices,
        )
        .expect("available Blink decision");
    state.frame_ids = driver.ids();
    state.blink = Some(Blink {
        driver: Box::new(driver),
        arrivals: None,
    });
}

impl Blink {
    pub(crate) fn finish_canceled(self, state: &mut GameState) {
        if let Some(zone) = self.payload().zone {
            zone.transfer(state);
        }
    }

    fn payload(&self) -> BlinkState {
        *self.driver.root_payload().expect("Blink frame")
    }

    pub(crate) fn decision(&self) -> Option<&crate::ecs::driver::Decision<Action>> {
        self.driver.decision()
    }

    pub(crate) fn source_for(&self, seat: PlayerId, action: Action) -> Option<CardId> {
        self.decision()?.offers(seat.try_into().ok()?).contains(&action).then_some(self.payload().source)
    }

    fn finish(mut self) {
        let root = self.driver.top().expect("teleport frame");
        self.driver.finish(root, ()).expect("accepted teleport decision");
    }

    fn accept(&mut self, player: PlayerId, action: Action) -> Result<(), &'static str> {
        let decision = self.driver.decision().ok_or("illegal Blink choice")?;
        let player = player.try_into().map_err(|_| "illegal Blink choice")?;
        self.driver
            .respond(decision.id(), player, &action)
            .map_err(|_| "illegal Blink choice")?;
        Ok(())
    }

    fn set_stage(&mut self, stage: Stage) {
        let root = self.driver.top().expect("Blink frame");
        self.driver
            .payload_mut(root)
            .expect("ready Blink frame")
            .stage = stage;
    }
}

impl BlinkState {
    fn next_stage(self) -> Stage {
        match self.source.relocation() {
            Some(RelocationSpell::TeleportAllyThenDraw { .. }) => Stage::Draw,
            _ => Stage::Finished,
        }
    }

    fn offer(self, state: &GameState, player: PlayerId, mut add: impl FnMut(Action)) {
        if player != self.player {
            return;
        }
        match self.stage {
            Stage::AtSite { sq, subject } => {
                let dest = Loc { sq, region: Region::Surface };
                for unit in &state.units {
                    if let Some(id) = subject {
                        if id != unit.id { continue; }
                    } else if unit.controller != player
                        || state.unit_protected_from_non_unit(unit)
                        || crate::movement::protected_from_forced_move(state, player, unit)
                    {
                        continue;
                    }
                    for position in geometry::teleport_positions(state, unit, dest) {
                        let unit_id = unit.id;
                        add(match position.rotation {
                            None => Action::Teleport { unit_id, dest: position.anchor },
                            Some(rotation) => Action::TeleportFootprint {
                                unit_id, from: position.from, dest, rotation,
                            },
                        });
                    }
                }
            }
            Stage::Teleport => {
                let Some(RelocationSpell::TeleportAllyThenDraw {diagonal,..}) = self.source.relocation() else {return};
                let reach = if diagonal {nearby_mask} else {crate::grid::adjacent_area};
                let terrain = state.terrain_masks();
                for unit in &state.units {
                    if unit.controller != player
                        || crate::movement::protected_from_forced_move(state, player, unit)
                    {
                        continue;
                    }
                    let region = unit.region;
                    let area = geometry::locations(state, unit)
                        .fold(0, |squares, at| squares | reach(at.sq, terrain.wrap));
                    for sq in 0..crate::grid::NUM_SQUARES as u8 {
                        let dest = Loc { sq, region };
                        if geometry::square_mask(unit.footprint, sq) & area != 0
                            && geometry::legal_placement(state, unit, dest, terrain)
                            && (unit.footprint.is_none()
                                || geometry::translation_retains_regions(unit, dest, terrain))
                        {
                            add(Action::Teleport {
                                unit_id: unit.id,
                                dest,
                            });
                        }
                    }
                    if unit.footprint.is_some() {
                        for from in geometry::locations(state, unit) {
                            for sq in geometry::squares(
                                reach(from.sq, terrain.wrap) & terrain.locations(from.region),
                            ) {
                                let dest = Loc {
                                    sq,
                                    region: from.region,
                                };
                                for rotation in FootprintRotation::ALL {
                                    if geometry::rotated_teleport_anchor(
                                        state, unit, from, dest, rotation, terrain,
                                    )
                                    .is_some()
                                    {
                                        add(Action::TeleportFootprint {
                                            unit_id: unit.id,
                                            from,
                                            dest,
                                            rotation,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Stage::Draw => {
                add(Action::DrawChoice {
                    deck: DeckChoice::Atlas,
                });
                add(Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                });
            }
            Stage::AfterMove { .. } | Stage::Finished => {}
        }
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let blink = state.blink.as_ref().ok_or("no Blink pending")?.payload();
    let mut legal = false;
    blink.offer(state, player, |choice| legal |= choice == action);
    if !legal {
        return Err("illegal Blink choice");
    }
    match action {
        Action::Teleport { unit_id, .. } | Action::TeleportFootprint { unit_id, .. } => {
            let index = state.unit_index(unit_id).ok_or("unit missing")?;
            let unit = state.units[index];
            let from = Loc {
                sq: unit.sq,
                region: unit.region,
            };
            let (dest, rotation) = match action {
                Action::Teleport { dest, .. } => (dest, None),
                Action::TeleportFootprint {
                    from,
                    dest,
                    rotation,
                    ..
                } => (
                    if matches!(blink.stage, Stage::AtSite { .. }) {
                        geometry::teleport_footprint_to(
                            state, &unit, from, dest, Some(rotation), state.terrain_masks(),
                        )
                    } else {
                        geometry::rotated_teleport_anchor(
                            state, &unit, from, dest, rotation, state.terrain_masks(),
                        )
                    }
                    .ok_or("illegal teleport footprint")?,
                    Some(rotation),
                ),
                _ => unreachable!("validated Blink teleport"),
            };
            let pending = state.blink.as_mut().expect("Blink pending");
            pending.accept(player, action)?;
            pending.set_stage(Stage::AfterMove {
                unit_id,
                from,
                to: dest,
            });
            blink.blessings.ward_chosen::<TRACE>(state, player, unit_id, trace);
            let moves = if let Some(rotation) = rotation {
                crate::ecs::relocate::teleport_rotated_unit(state, index, dest, rotation)
                    .unwrap_or_default()
            } else {
                crate::catalog::cage::teleport_unit_with_moves(state, index, dest)
            };
            if !moves.is_empty() {
                state.blink.as_mut().expect("Blink pending").arrivals =
                    Some(Box::new(Arrivals::new(moves)));
            }
            if let Some(flow) = state.death_flow.as_ref() {
                if !flow.has_caller() {
                    crate::resolution::death::suspend_step(state, crate::resolution::death::Continuation::Blink);
                }
            } else {
                resume::<TRACE, R>(state, registry, trace);
            }
        }
        Action::DrawChoice { deck } => {
            state
                .blink
                .as_mut()
                .expect("Blink pending")
                .accept(player, action)?;
            state.blink.take().expect("accepted Blink draw").finish();
            if TRACE {
                let top = match deck {
                    DeckChoice::Atlas => state.players[player as usize].atlas.last(),
                    DeckChoice::Spellbook => state.players[player as usize].spellbook.last(),
                };
                if let Some(&card) = top {
                    trace.push(TraceHit {
                        card,
                        controller: player,
                        hook_kind: HookKind::DeclaredDraw {
                            source: blink.source,
                            site: deck == DeckChoice::Atlas,
                        },
                    });
                }
            }
            let Some(RelocationSpell::TeleportAllyThenDraw {draw,..}) = blink.source.relocation() else {unreachable!("declared teleport")};
            let zone = blink.zone.expect("draw follows a spell");
            crate::resolution::draw::cards::<TRACE>(state, player, deck, usize::from(draw), trace);
            if crate::resolution::draw::pending(state).is_some() {
                if !zone.copied {
                    crate::resolution::draw::defer(state, crate::resolution::draw::FollowUp::MagicZone(zone));
                }
            } else {
                zone.transfer(state);
                if state.phase != Phase::Over {
                    check_state_based_with::<TRACE, R>(state, registry, trace);
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub(crate) fn resume<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if state.phase == Phase::Over {
        cancel(state);
        return;
    }
    if state.blink.is_none() {
        return;
    }
    if let Some(mut arrivals) = state.blink.as_mut().and_then(|blink| blink.arrivals.take()) {
        let paused = arrivals.advance::<TRACE, R>(state, registry, trace);
        if state.phase == Phase::Over {
            cancel(state);
            return;
        }
        state.blink.as_mut().expect("Blink pending").arrivals = Some(arrivals);
        if paused {
            if crate::resolution::death::executing_wave(state)
                || state.death_flow.as_ref().is_some_and(|flow| !flow.has_caller())
            {
                crate::resolution::death::suspend_step(state, crate::resolution::death::Continuation::Blink);
            }
            return;
        }
        if crate::movement::pursuit::ordering_arrivals(state) {
            use crate::movement::pursuit::{Interrupted, interrupt_effect};
            // Blink holds the board while suspended. Hand the entire
            // continuation to the interruptions so they can now act.
            let blink = state.blink.take().expect("pending Blink arrivals");
            interrupt_effect(state, Interrupted::Blink(blink));
            return;
        }
    }
    let blink = state.blink.as_mut().expect("Blink pending");
    if let Stage::AfterMove { unit_id, from, to } = blink.payload().stage {
        blink.set_stage(blink.payload().next_stage());
        if let Some(arrivals) = blink.arrivals.take().filter(|arrivals| arrivals.moves().len() > 1) {
            crate::catalog::vaults::stopped_together::<TRACE>(state, arrivals.moves(), trace);
        } else {
            crate::catalog::vaults::stopped::<TRACE>(state, unit_id, from, to, trace);
        }
        if crate::catalog::vaults::suspend(state, crate::resolution::declared_draw::Continuation::Blink) {
            return;
        }
    }
    let blink = state.blink.as_ref().expect("teleport pending").payload();
    if matches!(blink.stage, Stage::Finished) {
        state.blink.take().expect("accepted teleport").finish();
        if let Some(zone) = blink.zone { zone.transfer(state); }
        check_state_based_with::<TRACE, R>(state, registry, trace);
        return;
    }
    let ids = state.frame_ids;
    let no_atlas = state.has_no_atlas(blink.player);
    let driver = &mut state.blink.as_mut().expect("Blink pending").driver;
    if matches!(blink.stage, Stage::Draw) && driver.decision().is_none() {
        let player = blink.player.try_into().expect("valid Blink owner");
        driver.sync_ids(ids);
        let root = driver.top().expect("Blink frame");
        let mut choices = SmallVec::<[Action; 4]>::new();
        if !no_atlas {
            choices.push(Action::DrawChoice {
                deck: DeckChoice::Atlas,
            });
        }
        choices.push(Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        });
        driver
            .ask_choices(root, player, choices)
            .expect("available Blink draw decision");
        state.frame_ids = driver.ids();
    }
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(blink) = state.blink.take() {
        blink.finish_canceled(state);
    }
}
