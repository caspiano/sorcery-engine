//! Shared interruption boundary for turn and death callers. The rule modules
//! retain the effect cursor. The calling frame owns the reply domain and may
//! only continue once the entire chain of child choices has returned.
use crate::state::{GameState, Phase, PlayerId};

pub(crate) enum Interrupt {
    Revelation,
    Stitch,
    Pursuit,
    Shot,
    RouteDeclaration,
    Loading,
    CastDeclaration,
}

// Borrow the active prompt once per query. Suspended frames stay in their
// owning modules and never need to be cloned to route a response.
pub(crate) enum RealmChoice<'a> {
    Flood(&'a crate::sites::flood::FloodChoice),
    Affinity(crate::sites::play::AffinityChoice),
    River(&'a crate::sites::river_genesis::Look),
    Trap(&'a crate::traps::reactivation::Reactivation),
    Terraform(&'a crate::catalog::terraform::Terraform),
    BuriedMagic(u16),
    Archimago(&'a crate::catalog::archimago::Archimago),
    Minion(&'a crate::catalog::minion_entry::Prompt),
    Stealth(&'a crate::summon::stealth_genesis::Prompt),
    Site(&'a crate::ecs::site_genesis::SiteGenesis),
    Overflow(&'a crate::sites::play::OverflowChoice),
    SummonSites(&'a crate::summon::SummonSitesChoice),
}

impl GameState {
    // Suspended site effects without a chooser must not block the active child.
    pub(crate) fn realm_choice(&self) -> Option<(RealmChoice<'_>, PlayerId)> {
        use RealmChoice::*;
        if let Some(choice) = &self.flood_choice {
            return Some((Flood(choice), choice.controller));
        }
        if let Some(choice) = self.site_affinity_choice {
            return Some((Affinity(choice), choice.player));
        }
        if let Some(look) = self.river_look.as_deref() {
            return Some((River(look), look.player()));
        }
        if let Some(trap) = self.trap_reactivation.as_deref() && let Some(player) = trap.chooser() {
            return Some((Trap(trap), player));
        }
        if let Some(copy) = self.terraform.as_deref() && let Some(player) = copy.chooser() {
            return Some((Terraform(copy), player));
        }
        if let Some((player, caster)) = crate::casting::permanent::buried_magic::choice(self) {
            return Some((BuriedMagic(caster), player));
        }
        if let Some(copy) = self.archimago.as_deref() {
            return Some((Archimago(copy), copy.chooser()));
        }
        if let Some(prompt) = self.minion_entry.prompt.as_deref() {
            return Some((Minion(prompt), prompt.chooser()));
        }
        if let Some(prompt) = self.stealth_genesis.as_deref() {
            return Some((Stealth(prompt), prompt.chooser()));
        }
        if let Some(site) = self.site_genesis.as_deref() && let Some(player) = site.chooser() {
            return Some((Site(site), player));
        }
        if let Some(choice) = self.overflow_choice.as_deref() {
            return Some((Overflow(choice), choice.player()));
        }
        let choice = self.summon_sites.as_deref()?;
        Some((SummonSites(choice), choice.player()))
    }

    // A movement or cast can leave an older choice suspended. Use the same
    // order for seat selection, legal actions and response dispatch.
    pub(crate) fn interrupt(&self) -> Option<(Interrupt, PlayerId)> {
        use Interrupt::*;
        if let Some(p) = crate::revelation::player(self) { return Some((Revelation, p)); }
        if let Some(p) = crate::catalog::stitch::player(self) { return Some((Stitch, p)); }
        if let Some(p) = crate::movement::pursuit::player(self) { return Some((Pursuit, p)); }
        if let Some(p) = crate::movement::shot::player(self) { return Some((Shot, p)); }
        if let Some(route) = &self.route_declaration { return Some((RouteDeclaration, route.player)); }
        if let Some(load) = &self.loading { return Some((Loading, load.player)); }
        // A copied spell can leave its parent's prompt in place during declaration.
        crate::casting::costs::chooser(self).map(|p| (CastDeclaration, p))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(tag = "variant")
)]
pub(crate) enum Window {
    Stitch,
    Pursuit,
    Shot,
    RouteDeclaration,
    Loading,
    CastDeclaration,
    Draw,
    Search,
    ProgramDamage,
    DamageRedirect,
    ScriptedStrike,
    ScriptedDamage,
    Random,
    Flood,
    Affinity,
    SiteGenesis,
    GenesisStealth,
    MinionEntry,
    TrapReactivation,
    RiverLook,
    Terraform,
    BuriedMagic,
    Archimago,
    Chaoswish,
    Revelation,
    Overflow,
    SummonSites,
    Collection,
    VaultOrder,
    DeclaredDraw,
    Pact,
    PassiveEntry,
    WallCrossing,
    SiteAttack,
    Form,
    Projectile,
    Blink,
    Warp,
    ArtifactAllocation,
    Recipient,
    EnduringFaith,
    Replication,
    Detonation,
    Displace,
    CagePlacement,
    DepthResponse,
    Maelstrom,
    Earthquake,
    Rack,
    SwapFacing,
    EntryCopy,
    AuraExpiry,
    Transform,
    SecondWind,
    CastReaction,
    Combat,
    // Preserve the existing flat replay tags for catalog choices.
    #[cfg_attr(feature = "serde", serde(untagged))]
    Catalog(CatalogRoute),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(tag = "variant"))]
pub(crate) enum CatalogRoute {
    Cemetery,
    CollectionAccess,
    DamageAllocation,
    ZoneChoices,
    ForcedTravel,
    SpecialAction,
    SiteTrigger,
    MinionTurnChoices,
    GenesisZones,
    MinionTriggers,
    PermanentActions,
    IdentityControl,
    MinionDrags,
    BorrowedAbilities,
    AreaEffects,
    MinionFlights,
    SpellSequences,
}

/// Ordered child decisions shared by seat selection, enumeration and response routing.
pub(crate) enum EffectChoice<'a> {
    Draw(&'a crate::resolution::draw::DrawFlow),
    Search(&'a super::program::SearchDecision),
    Script(&'a crate::damage::scripted::ScriptedDamage),
    Redirect(&'a crate::damage::redirect::Redirect),
    Damage(&'a super::program::DamageDecision),
    Random(crate::random::Pending<'a>),
}

impl GameState {
    pub(crate) fn effect_choice(&self) -> Option<EffectChoice<'_>> {
        use EffectChoice::*;
        if let Some(flow) = crate::resolution::draw::pending(self) { return Some(Draw(flow)); }
        if let Some(search) = &self.pending_search { return Some(Search(search)); }
        if let Some(strike) = &self.scripted_damage { return Some(Script(strike)); }
        if let Some(redirect) = &self.damage_redirect { return Some(Redirect(redirect)); }
        if let Some(damage) = &self.program_damage { return Some(Damage(damage)); }
        crate::random::pending(self).map(Random)
    }
}

impl EffectChoice<'_> {
    pub(crate) fn window(&self) -> Window {
        match self {
            Self::Draw(_) => Window::Draw,
            Self::Search(_) => Window::Search,
            Self::Script(s) if s.is_strike() => Window::ScriptedStrike,
            Self::Script(_) => Window::ScriptedDamage,
            Self::Redirect(_) => Window::DamageRedirect,
            Self::Damage(_) => Window::ProgramDamage,
            Self::Random(_) => Window::Random,
        }
    }
}

/// A cast can suspend a wish or battle. Only frames waiting for input compete.
pub(crate) enum Reaction<'a> {
    Wind(&'a crate::unit_magic::SecondWind),
    Cast(&'a crate::casting::reactions::CastReactions),
    Wish(&'a crate::catalog::chaoswish::Chaoswish),
    Combat,
}

impl Reaction<'_> {
    pub(crate) fn window(self) -> Window {
        match self {
            Self::Wind(_) => Window::SecondWind,
            Self::Cast(_) => Window::CastReaction,
            Self::Wish(_) => Window::Chaoswish,
            Self::Combat => Window::Combat,
        }
    }
}

impl GameState {
    pub(crate) fn reaction(&self) -> Option<(Reaction<'_>, PlayerId)> {
        if let Some(wind) = &self.second_wind && let Some(seat) = wind.chooser() {
            return Some((Reaction::Wind(wind), seat));
        }
        if let Some(cast) = &self.cast_reactions && let Some(seat) = cast.chooser() {
            return Some((Reaction::Cast(cast), seat));
        }
        if let Some(wish) = &self.chaoswish && let Some(seat) = wish.chooser() {
            return Some((Reaction::Wish(wish), seat));
        }
        self.battle.as_ref().map(|battle| (Reaction::Combat, battle.player()))
    }
}

impl Window {
    pub fn pending(state: &GameState) -> Option<Self> {
        if state.phase == Phase::Over {
            return None;
        }
        if let Some((interrupt, _)) = state.interrupt() {
            return Some(match interrupt {
                Interrupt::Revelation => Self::Revelation,
                Interrupt::CastDeclaration => Self::CastDeclaration,
                Interrupt::Stitch => Self::Stitch,
                Interrupt::Pursuit => Self::Pursuit,
                Interrupt::Shot => Self::Shot,
                Interrupt::RouteDeclaration => Self::RouteDeclaration,
                Interrupt::Loading => Self::Loading,
            });
        }
        if let Some(choice) = state.effect_choice() {
            return Some(choice.window());
        }
        if let Some((choice, _)) = state.realm_choice() {
            use RealmChoice::*;
            return Some(match choice {
                Flood(_) => Self::Flood,
                Affinity(_) => Self::Affinity,
                River(_) => Self::RiverLook,
                Trap(_) => Self::TrapReactivation,
                Terraform(_) => Self::Terraform,
                BuriedMagic(_) => Self::BuriedMagic,
                Archimago(_) => Self::Archimago,
                Minion(_) => Self::MinionEntry,
                Stealth(_) => Self::GenesisStealth,
                Site(_) => Self::SiteGenesis,
                Overflow(_) => Self::Overflow,
                SummonSites(_) => Self::SummonSites,
            });
        }
        if let Some(decision) = state.catalog_decision() {
            return Some(Self::Catalog(decision.route));
        }
        if let Some(decision) = state.entry_decision() {
            use crate::ecs::access::EntryRoute;
            return Some(match decision.route {
                EntryRoute::AuraExpiry => Self::AuraExpiry,
                EntryRoute::Copy => Self::EntryCopy,
                EntryRoute::Collection => Self::Collection,
            });
        }
        if state.vault_order.is_some() {
            return Some(Self::VaultOrder);
        }
        if state.declared_draw.is_some() {
            return Some(Self::DeclaredDraw);
        }
        if state.pact.is_some() {
            return Some(Self::Pact);
        }
        if let Some(decision) = state.board_decision() {
            return Some(decision.route.window());
        }
        if let Some(choice) = state.resolution_decision() {
            return Some(choice.route);
        }
        state.reaction().map(|(reaction, _)| reaction.window())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::expand_actions_with;
    use crate::cards::card_by_name;
    use crate::effects::summon_token_at;
    use crate::engine::{Action, DeckSpec, apply_action_with, create_game_with_first};
    use crate::grid::{Loc, Region};
    use crate::state::Site;
    use crate::StaticScriptRegistry;

    #[test]
    fn a_path_shot_yields_to_the_pursuers_route_after_the_step() {
        let card = |name| card_by_name(name).unwrap();
        let decks = std::array::from_fn(|_| DeckSpec {
            avatar: card("Sorcerer"), spellbook: vec![], atlas: vec![], collection: vec![],
        });
        let registry = StaticScriptRegistry::build();
        let mut state = create_game_with_first(decks, 1, 0);
        state.phase = Phase::Main;
        state.turn = 3;
        for (sq, slot) in state.sites.iter_mut().enumerate() {
            let name = if matches!(sq, 6 | 7 | 11 | 12) { "Stream" } else { "Fertile Earth" };
            *slot = Some(Site::played(card(name), 0, sq as u8));
        }
        let shark = summon_token_at(&mut state, "Giant Shark", 1, 6, Region::Surface).unwrap();
        let unit_id = summon_token_at(&mut state, "Skirmishers of Mu", 0, 13, Region::Surface).unwrap();
        let index = state.unit_index(unit_id).unwrap();
        state.units[index].entered_turn = 1;
        let dest = Loc { sq: 12, region: Region::Surface };
        let step = Action::MoveUnit { unit_id, dest };
        let pass = Action::PathShot { direction: None };
        let act = |s: &mut GameState, seat, action| {
            apply_action_with::<false, _>(s, seat, action, &registry, &mut vec![])
        };
        act(&mut state, 0, step).unwrap();
        assert_eq!(Window::pending(&state), Some(Window::Shot));
        assert_eq!(state.action_seat(), 0);
        act(&mut state, 0, pass).unwrap();
        assert_eq!(Window::pending(&state), Some(Window::Pursuit));
        assert_eq!(state.action_seat(), 1);
        let offers = expand_actions_with(&state, 1, &registry);
        assert_eq!(offers.len(), 2);
        assert!(act(&mut state, 0, pass).is_err());
        assert_eq!(expand_actions_with(&state, 1, &registry), offers);
        for route in offers {
            let mut branch = state.clone();
            act(&mut branch, 1, route).unwrap();
            assert_eq!(branch.units[branch.unit_index(shark).unwrap()].sq, 12);
            assert!(branch.unit_index(unit_id).is_none());
            assert_eq!(Window::pending(&branch), None);
            assert!(!branch.has_pending_response());
        }
    }
}
