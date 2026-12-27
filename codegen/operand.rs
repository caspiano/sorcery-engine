//! Typed intermediate operands. Rendering is the only place that spells Rust expressions.
#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    ChosenUnit,
    SelfUnit,
    SelfWithoutNearbyEnemies,
    AllAllyMinions,
    AllEnemyUnits,
    OtherAdjacentUnits,
    OtherUnitsHere,
    AbovegroundMinions,
    NearbyAllies(bool),
    Faeries,
    Mortals,
    Beasts,
}
impl Subject {
    fn render(self) -> String {
        use Subject::*;
        match self {
            NearbyAllies(nearby) => format!("AllAlliesInProximity {{ nearby: {nearby} }}"),
            Faeries | Mortals | Beasts => {
                let tribe = match self {
                    Faeries => "FAERIE",
                    Mortals => "MORTAL",
                    _ => "BEAST",
                };
                format!("MinionsNearSiteOfType(crate::generated_cards::{tribe}_MINION_TYPE)")
            }
            _ => format!("{self:?}"),
        }
    }
}
#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Underground,
    Underwater,
}
#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duration {
    EndOfTurn,
    Permanent,
}
#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draw {
    SpellPerAdjacentSiteCopy,
    SpellPerVoidMinion,
    SitesWhenBehind(u8),
}
#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipient {
    Controller,
    Opponent,
    Dynamic,
}
// One closed vocabulary connects imported hook names, the emitted Keywords
// constants and the spelling used in the public analysis ledger.
macro_rules! grants {
    ($($name:ident => ($input:literal, $output:literal)),+ $(,)?) => {
        #[derive(serde::Deserialize, Clone, Copy, PartialEq, Eq)]
        pub enum GrantedKeyword {
            $(#[serde(rename = $output)] $name,)+
        }
        impl GrantedKeyword {
            pub(crate) fn imported(name: &str) -> Option<Self> {
                match name { $($input => Some(Self::$name),)+ _ => None }
            }
            pub(crate) const fn symbol(self) -> &'static str {
                match self { $(Self::$name => $output,)+ }
            }
        }
    };
}
grants! {
    Airborne => ("airborne", "AIRBORNE"),
    Burrowing => ("burrowing", "BURROWING"),
    Charge => ("charge", "CHARGE"),
    Immobile => ("immobile", "IMMOBILE"),
    Lance => ("lance", "LANCE"),
    Landbound => ("landbound", "LANDBOUND"),
    Lethal => ("lethal", "LETHAL"),
    Spellcaster => ("spellcaster", "SPELLCASTER"),
    Stealth => ("stealth", "STEALTH"),
    StrikeFirst => ("strikeFirst", "STRIKE_FIRST"),
    Submerge => ("submerge", "SUBMERGE"),
    Voidwalk => ("voidwalk", "VOIDWALK"),
    Ward => ("ward", "WARD"),
    Waterbound => ("waterbound", "WATERBOUND"),
}
impl std::fmt::Debug for GrantedKeyword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.symbol().fmt(f)
    }
}

#[derive(serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    Damage(i16),
    Area(i16, Subject),
    Heal(i16),
    GainLife(i16, Recipient),
    LoseLife(i16, Recipient),
    DrawAtlas(u8),
    DrawSpellbook(u8),
    DrawCounted(Draw),
    MillSpellbook(u8),
    DamageSite(i16),
    GainMana(u8),
    DiscardRandom(u8, Recipient),
    SummonToken(String),
    KillUnit,
    BanishUnit,
    BounceUnit,
    TapUnit(Subject),
    UntapUnit(Subject),
    DestroySite,
    FloodSite,
    ModifyPower(i8, Duration),
    GrantKeyword(GrantedKeyword, Duration, Subject),
    RemoveStealth(Subject),
    Dispel,
    DepthSite(Region),
    DepthTarget(Region),
    WrathOfTheSea,
    TheFlood,
    RealmFlood,
    DestroyRandomArtifact,
}
impl Operand {
    fn render(&self) -> String {
        use Operand::*;
        let simple = || format!("{self:?}");
        let who = |recipient: &Recipient| match recipient {
            Recipient::Opponent => "Opponent",
            // Dynamic vendor effects retain their incomplete projection. They never
            // satisfy the controller-only review predicate.
            Recipient::Controller | Recipient::Dynamic => "Controller",
        };
        match self {
            Damage(amount) => {
                format!("DealDamage {{ amount: {amount}, target: OpTarget::ChosenUnit }}")
            }
            Area(amount, target) => format!(
                "DealDamage {{ amount: {amount}, target: OpTarget::{} }}",
                target.render()
            ),
            Heal(amount) => format!("Heal {{ amount: {amount}, target: OpTarget::ChosenUnit }}"),
            GainLife(n, r) => format!("GainLife {{ amount: {n}, who: Who::{} }}", who(r)),
            LoseLife(n, r) => format!("LoseLife {{ amount: {n}, who: Who::{} }}", who(r)),
            DrawAtlas(n) => format!("DrawAtlas {{ count: {n}, who: Who::Controller }}"),
            DrawSpellbook(n) => format!("DrawSpellbook {{ count: {n}, who: Who::Controller }}"),
            DrawCounted(d) => format!("DrawCounted(CountedDraw::{d:?})"),
            MillSpellbook(n) => format!("MillSpellbook {{ count: {n} }}"),
            DamageSite(n) => format!("DamageSite {{ amount: {n}, at: OpLoc::SourceSq }}"),
            GainMana(n) => format!("GainMana {{ amount: {n}, who: Who::Controller }}"),
            DiscardRandom(n, r) => format!("DiscardRandom {{ count: {n}, who: Who::{} }}", who(r)),
            SummonToken(token) => {
                assert!(
                    crate::declarations::NAMED_TARGETS.contains(&("Minion", token.as_str())),
                    "undeclared summon target {token}"
                );
                let symbol = token.replace(' ', "");
                format!(
                    "SummonToken {{ token: crate::cards::named::{symbol}, count: 1, at: OpLoc::SourceSq }}"
                )
            }
            KillUnit | BanishUnit | BounceUnit => {
                format!("{} {{ target: OpTarget::ChosenUnit }}", simple())
            }
            TapUnit(t) => format!("TapUnit {{ target: OpTarget::{} }}", t.render()),
            UntapUnit(t) => format!("UntapUnit {{ target: OpTarget::{} }}", t.render()),
            RemoveStealth(t) => format!("RemoveStealth {{ target: OpTarget::{} }}", t.render()),
            DestroySite | FloodSite => format!("{} {{ at: OpLoc::ChosenSq }}", simple()),
            ModifyPower(d, dur) => format!(
                "ModifyPower {{ delta: {d}, duration: Duration::{dur:?}, target: OpTarget::ChosenUnit }}"
            ),
            GrantKeyword(kw, dur, t) => format!(
                "GrantKeyword {{ kw: Keywords::{}, duration: Duration::{dur:?}, target: OpTarget::{} }}",
                kw.symbol(),
                t.render()
            ),
            DepthSite(r) => format!("DepthSite(Region::{r:?})"),
            DepthTarget(r) => format!("DepthTarget(Region::{r:?})"),
            Dispel | WrathOfTheSea | TheFlood | RealmFlood | DestroyRandomArtifact => simple(),
        }
    }
}
#[derive(serde::Deserialize, Default)]
pub struct Hook {
    pub ops: Vec<Operand>,
    pub incomplete: bool,
}
impl Hook {
    pub fn fixed(rows: &[Operand]) -> Self {
        Self {
            ops: rows.to_vec(),
            incomplete: false,
        }
    }
    pub fn render(&self) -> String {
        let ops = self
            .ops
            .iter()
            .map(|op| format!("EffectOp::{}", op.render()))
            .collect::<Vec<_>>();
        format!("&[{}]", ops.join(", "))
    }
}

#[test]
fn summon_operand_resolves_to_a_named_id() {
    assert_eq!(
        Operand::SummonToken("Foot Soldier".into()).render(),
        "SummonToken { token: crate::cards::named::FootSoldier, count: 1, at: OpLoc::SourceSq }"
    );
}

#[test]
fn imported_keyword_grants_have_one_runtime_and_analysis_spelling() {
    let hook = crate::vendor::extract(Some("ctx.grantKeyword(x, 'strikeFirst')"));
    assert_eq!(
        hook.ops,
        [Operand::GrantKeyword(
            GrantedKeyword::StrikeFirst,
            Duration::EndOfTurn,
            Subject::ChosenUnit
        )]
    );
    assert!(hook.render().contains("Keywords::STRIKE_FIRST"));
    assert_eq!(
        format!("{:?}", GrantedKeyword::StrikeFirst),
        "\"STRIKE_FIRST\""
    );
    assert!(GrantedKeyword::imported("strikefirst").is_none());
}
