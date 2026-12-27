//! Printed text is a candidate source only. Compile predicates once, outside game and browser loops.
use crate::dsl::printed::exact;
use super::{
    Card,
    declarations::{
        Cast, GENESIS_RULES, SITE_DRAIN, SPECIAL_CASTS,
    },
    effects::reviewed_cast,
    operand::{Operand, Region},
};
use std::fmt::Write;

fn push_tag(tags: &mut Vec<&'static str>, tag: &'static str) {
    if !tags.contains(&tag) {
        tags.push(tag);
    }
}

const JOINS: &[(&str, &str, &str, u8)] = &[
    (
        "brand",
        r#"(?i)(?:an? |are |target |nearby |against |^)Evil\b"#,
        "Brand the enemy before applying an Evil condition.",
        5,
    ),
    (
        "rearm",
        r#"(?i)\bTrap \("#,
        "Reactivate an adjacent spent Trap. Check its activation cost.",
        5,
    ),
    (
        "rubble",
        r#"(?i)to an adjacent Rubble"#,
        "Create the Rubble before the placement effect.",
        5,
    ),
    (
        "stride",
        r#"(?i)whenever .*leaves a site"#,
        "Move through a site to trigger the exit effect.",
        4,
    ),
    (
        "grantLethal",
        r#"(?i)ally fights|ally strikes|bearer has ranged"#,
        "Grant Lethal to the striking minion first.",
        4,
    ),
    (
        "amplify",
        r#"(?i)deal[s]? (?:\d+ )?damage to each"#,
        "Line up the damage area with the amplifier. Check duration and source.",
        3,
    ),
    (
        "ping",
        r#"(?i)disabled until hurt|first time they take damage"#,
        "Test a survivable friendly hit to enable this unit.",
        4,
    ),
    (
        "ward",
        r#"(?i)power for each Ward"#,
        "Keep Ward intact for the power bonus.",
        5,
    ),
    (
        "disable",
        r#"(?i)disabled minion"#,
        "Disable a minion before targeting it for removal.",
        5,
    ),
    (
        "caster",
        r#"(?i)unless adjacent to an allied Spellcaster"#,
        "Keep the Spellcaster adjacent to enable the ally.",
        5,
    ),
    (
        "caster",
        r#"(?i)spellcaster.*allies gain"#,
        "Spellcaster qualifies for the temporary buff.",
        4,
    ),
    (
        "monster",
        r#"(?i)allied Monster"#,
        "Use this Monster as the damage source.",
        5,
    ),
    (
        "swimmer",
        r#"(?i)transform an ally with Submerge into .* from your hand"#,
        "Transform an allied minion with Submerge using the card in hand.",
        2,
    ),
    (
        "ping",
        r#"(?i)damage caused by nearby units is increased"#,
        "Check whether the nearby unit is the damage source.",
        2,
    ),
    (
        "damage",
        r#"(?i)wounded minion"#,
        "Leave a wounded survivor for the follow-up.",
        3,
    ),
    (
        "move",
        r#"(?i)(?:passes through|traverses this wall)"#,
        "Route movement across the affected border if legal.",
        4,
    ),
    (
        "move",
        r#"(?i)first minion that enters here"#,
        "Move a minion onto the site before another enters.",
        2,
    ),
    (
        "tapAbility",
        r#"(?i)untap an adjacent ally"#,
        "Untap the user after its first activation. Check once-per-turn limits.",
        5,
    ),
    (
        "lifesteal",
        r#"(?i)ally fights|ally shoots|bearer has ranged"#,
        "Try a second strike against a unit to heal.",
        4,
    ),
    (
        "lethal",
        r#"(?i)ally fights|ally shoots|bearer has ranged"#,
        "Test Lethal on the resulting strike.",
        3,
    ),
    (
        "charge",
        r#"(?i)ally strikes an enemy Avatar"#,
        "Attack the opposing Avatar on entry if reachable.",
        3,
    ),
    (
        "skeleton",
        r#"(?i)sacrifice (?:a skeleton token|an undead)"#,
        "Supply a Skeleton for the sacrifice. Check zone and location.",
        5,
    ),
    (
        "undead",
        r#"(?i)sacrifice an undead"#,
        "Supply the required Undead sacrifice.",
        4,
    ),
    (
        "mill",
        r#"(?i)from your cemetery|banish(?:ing)? a dead minion"#,
        "Discard into the cemetery first. Requires a suitable hit.",
        3,
    ),
    (
        "deathrite",
        r#"(?i)each minion you sacrifice at its summoning location"#,
        "Sacrifice here to trigger Deathrite and reduce the casting cost by 2.",
        4,
    ),
    (
        "mortalOrBear",
        r#"(?i)transform a Mortal or Bear into"#,
        "With two Water threshold, pay the cost difference from hand. Transform a tapped ally to get an untapped body if losing its abilities is worth it.",
        4,
    ),
    (
        "disableMinion",
        r#"(?i)disable effects on minions here are permanent"#,
        "Disable a minion on this site. It stays disabled until it leaves.",
        4,
    ),
    (
        "deathrite",
        r#"(?i)destroy a minion or artifact you own|sacrifice (?:a minion|an ally)"#,
        "Use a friendly death to trigger Deathrite.",
        4,
    ),
    (
        "damage",
        r#"(?i)whenever .*takes damage"#,
        "Check whether the damage can trigger the listener.",
        3,
    ),
    (
        "breakWard",
        r#"(?i)target (?:nearby |adjacent )*(?:unit|minion)"#,
        "Break an opposing Ward before declaring the target.",
        3,
    ),
    (
        "target",
        r#"(?i)if .*targeted by"#,
        "Check the targeted trigger and targeting player.",
        2,
    ),
];
pub fn generate(cards: &[Card]) -> String {
    let mut out =
        String::from("// @generated by sorcery-codegen\nconst JOINS: &[(&str,&str,u8)] = &[\n");
    for (tag, _, reason, weight) in JOINS {
        writeln!(out, "({tag:?},{reason:?},{weight}),").unwrap();
    }
    out.push_str("];\nconst PROFILES: &[Profile] = &[\n");
    let needs = regex::RegexSet::new(JOINS.iter().map(|r| r.1)).unwrap();
    for card in cards {
        let text = card.text.as_str();
        let cast = reviewed_cast(card);
        let unit = card.kind == "Minion";
        let mut tags = vec![];
        if unit {
            tags.push("unit");
        }
        if card.kind == "Magic" {
            tags.push("magic");
        }
        if card.kind == "Aura" {
            tags.push("aura");
        }
        if card.kind == "Artifact" {
            tags.push("artifact");
        }
        if card.kind == "Site" {
            tags.push("site");
        }
        if card.kind == "Avatar" {
            tags.push("avatar");
        }
        match super::effects::printed_trigger(card) {
            Some(Operand::MillSpellbook(_)) => push_tag(&mut tags, "mill"),
            Some(Operand::DamageSite(amount) | Operand::Area(amount, _)) => {
                push_tag(&mut tags, "damage");
                if amount == 1 {
                    push_tag(&mut tags, "ping");
                }
            }
            _ => {}
        }
        if exact(card, SITE_DRAIN).is_some() {
            push_tag(&mut tags, "damage");
            push_tag(&mut tags, "ping");
        }
        if let Some(op) = super::declarations::depth_cast(card).map(|(_, op)| op)
            .or_else(|| super::catalog::core_plans::flood_operand(card))
            .or_else(|| exact(card, SPECIAL_CASTS)) {
            match op {
                Operand::DepthSite(Region::Underwater)
                | Operand::DepthTarget(Region::Underwater)
                | Operand::WrathOfTheSea
                | Operand::TheFlood => push_tag(&mut tags, "drown"),
                Operand::DepthTarget(Region::Underground) => {}
                _ => {}
            }
            if matches!(op, Operand::DepthTarget(_)) {
                push_tag(&mut tags, "target");
            }
        }
        if let Some(op) = exact(card, GENESIS_RULES) {
            match op {
                Operand::DestroyRandomArtifact => push_tag(&mut tags, "artifactRemoval"),
                Operand::RealmFlood => push_tag(&mut tags, "drown"),
                _ => {}
            }
        }
        match cast {
            Some(Cast::Control | Cast::Shrink) => push_tag(&mut tags, "target"),
            Some(Cast::Transform(_)) => {
                push_tag(&mut tags, "target");
                push_tag(&mut tags, "removeUnit");
            }
            Some(Cast::Dispel) => {
                push_tag(&mut tags, "artifactRemoval");
                push_tag(&mut tags, "auraRemoval");
            }
            _ => {}
        }
        if matches!(cast, Some(Cast::Damage(..) | Cast::Aboveground(_)))
            || has!(
                text,
                r#"(?i)\b(?:deals?|inflicts?)\s+[^.!?;]{0,55}\bdamage\b"#
            )
            || has!(text, r#"(?i)\bdeals? [\dX]+(?: |-)damage"#)
        {
            push_tag(&mut tags, "damage");
        }
        if matches!(cast, Some(Cast::Damage(1, ..)))
            || has!(text, r#"(?i)deal[s]? (?:1|one) damage"#)
        {
            push_tag(&mut tags, "ping");
        }
        if matches!(cast, Some(Cast::Damage(..)))
            || has!(
                text,
                r#"(?i)\btarget (?:nearby |adjacent |enemy |allied )*(?:minion|unit|ally|artifact|site)\b"#
            )
        {
            push_tag(&mut tags, "target");
        }
        if has!(
            text,
            r#"(?i)\b(?:shoots?|shooting) (?:a |an |three |x )?.{0,18}projectile"#
        ) {
            tags.push("projectile");
        }
        if has!(
            text,
            r#"(?i)\b(?:disable|disables|are disabled until|is disabled and takes)\b"#
        ) {
            tags.push("disable");
        }
        if has!(
            text,
            r#"(?i)\b(?:drag|pull|push|slide|make it step|moves? target)\b"#
        ) && !has!(text, r#"(?i)pull apart|pull each artifact"#)
        {
            tags.push("move");
        }
        if has!(
            text,
            r#"(?i)\b(?:moves? (?:target|an? |two )?[^.]*site|swap [^.]*sites|rearrange sites|destroy a nearby site)"#
        ) {
            tags.push("moveSite");
        }
        if has!(text, r#"(?i)brand an enemy.*evil"#) {
            tags.push("brand");
        }
        if has!(text, r#"(?i)damage (?:dealt|caused) [^.]*increased"#) {
            tags.push("amplify");
        }
        if has!(text, r#"(?i)reactivate an adjacent Trap"#) {
            tags.push("rearm");
        }
        if has!(text, r#"(?i)filling [^.]*rubble"#) {
            tags.push("rubble");
        }
        if has!(text, r#"(?i)give an allied minion lethal"#) {
            tags.push("grantLethal");
        }
        if has!(
            text,
            r#"(?i)give an ally movement \+|an allied minion takes a step"#
        ) {
            tags.push("stride");
        }
        if has!(
            text,
            r#"(?i)\b(?:tap target|disable target|is disabled and takes|units are immobile|enemies are disabled)\b"#
        ) {
            tags.push("stall");
        }
        if has!(text, r#"(?i)(?:^|\n|, )Ward\b|Ward a nearby"#) {
            tags.push("ward");
        }
        if has!(text, r#"(?i)\bbreak (?:nearby |all )?wards"#) {
            tags.push("breakWard");
        }
        if has!(
            text,
            r#"(?i)prevent (?:that|the|all|\d+) damage|takes? no damage"#
        ) {
            tags.push("prevent");
        }
        if has!(text, r#"(?i)can't be targeted or damaged by magic"#) {
            tags.push("magicShield");
        }
        if has!(text, r#"(?i)\b(?:silence target|silence all)"#) {
            tags.push("silence");
        }
        if has!(text, r#"(?i)\bdestroy [^.\n]*artifact"#)
            && !has!(text, r#"(?i)you own|you control"#)
        {
            push_tag(&mut tags, "artifactRemoval");
        }
        if has!(text, r#"(?i)\b(?:destroy|dispel) [^.\n]*aura"#) {
            push_tag(&mut tags, "auraRemoval");
        }
        if has!(text, r#"(?i)\b(?:search|searches) (?:your|a|the)"#) {
            tags.push("search");
        }
        if has!(text, r#"(?i)opponent would search"#) {
            tags.push("searchLimit");
        }
        if has!(
            text,
            r#"(?i)\b(?:submerge target|submerge them|submerge all)"#
        ) {
            tags.push("drown");
        }
        if unit && has!(text, r#"\bSubmerge\b"#) {
            tags.push("swimmer");
        }
        if unit && has!(text, r#"\bSpellcaster\b"#) {
            tags.push("caster");
        }
        if unit && has!(text, r#"\bLethal\b"#) {
            tags.push("lethal");
        }
        if unit && has!(text, r#"\bDeathrite\b"#) {
            tags.push("deathrite");
        }
        if unit && has!(text, r#"\bCharge\b"#) {
            tags.push("charge");
        }
        if unit && has!(text, r#"(?i)strike damage against units heals"#) {
            tags.push("lifesteal");
        }
        if unit && has!(text, r#"Tap →"#) {
            tags.push("tapAbility");
        }
        // The catalogue classifies printed Bears as Beasts.
        let bear = card.subtype("Beast") && card.name.ends_with(" Bears");
        if unit && (card.subtype("Mortal") || card.subtype("Bear") || bear) {
            tags.push("mortalOrBear");
        }
        if has!(text, r#"(?i)disable target (?:nearby )?minion"#) {
            tags.push("disableMinion");
        }
        if unit && card.subtype("Monster") {
            tags.push("monster");
        }
        if unit && card.subtype("Undead") {
            tags.push("undead");
        }
        if has!(
            text,
            r#"(?i)\b(?:summon|conjure|leaves?) [^.\n]{0,40}skeleton tokens?"#
        ) {
            tags.push("skeleton");
        }
        if has!(
            text,
            r#"(?i)\b(?:sacrifice|destroy a minion or artifact you own)"#
        ) {
            tags.push("sacrifice");
        }
        if has!(
            text,
            r#"(?i)discard your top|put [^.\n]*into your cemetery"#
        ) {
            push_tag(&mut tags, "mill");
        }
        if has!(
            text,
            r#"(?i)from your cemetery|banish(?:ing)? a dead minion"#
        ) {
            tags.push("grave");
        }
        if has!(
            text,
            r#"(?i)\b(?:kill target minion|destroy target (?:nearby )?minion|burrow target minion|banish target (?:nearby )?minion)"#
        ) {
            tags.push("removeUnit");
        }
        if has!(text, r#"(?i)evade the attack|can't be attacked"#) {
            tags.push("evade");
        }
        if has!(text, r#"(?i)opponent loses .{0,45}if they .*site"#) {
            tags.push("sitePunishment");
        }
        if has!(
            text,
            r#"(?i)banish .{0,25}from (?:one|a|target|an opponent.s) cemetery"#
        ) {
            tags.push("graveHate");
        }
        let wants: Vec<_> = needs.matches(text).into_iter().collect();
        let name = &card.name;
        let program = cast
            .map(|rule| rule.summary(card))
            .unwrap_or_else(|| "None".into());
        writeln!(
            out,
            "Profile {{name:{name:?}, text:{text:?}, program:{program}, tags:&{tags:?}, wants:&{wants:?}}},"
        )
        .unwrap();
    }
    out.push_str("];\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, kind: &str, text: &str) -> Card {
        serde_json::from_value(serde_json::json!({
            "name": name,
            "type": kind,
            "text": text,
            "keywords": [],
            "script": {}
        }))
        .unwrap()
    }

    #[test]
    fn reviewed_trigger_tags_follow_instruction_and_kind() {
        use crate::dsl::book::*;
        let out = generate(&[
            card("New site", "Site", ShallowGrave::TEXT),
            card("New kite", "Minion", DesecratorKite::TEXT),
            card("New larvae", "Minion", GriefLarvae::TEXT),
            card("New robin", "Minion", RedbreastRobin::TEXT),
            card("New legion", "Minion", InfernalLegion::TEXT),
            card("Shallow Grave", "Site", ""),
            card("Grief Larvae", "Minion", ""),
        ]);
        assert_eq!(out.matches(r#"tags:&["site", "mill"]"#).count(), 1);
        assert_eq!(out.matches(r#"tags:&["unit", "damage", "ping"]"#).count(), 3);
        assert_eq!(out.matches(r#"tags:&["unit", "damage"]"#).count(), 1);
    }

    #[test]
    fn site_avatar_and_typed_declaration_tags_are_derived_without_duplicates() {
        let out = generate(&[
            card("Shallow Grave", "Site", "Genesis → Discard your top two spells."),
            card("Avatar of Air", "Avatar", "Tap → Draw a site."),
            card("Vandal Imp", "Minion", "Genesis → Destroy a random artifact."),
            card("Desecrator Kite", "Minion", "Airborne\n\nAt the end of your turn, deal 1 damage to this site."),
            card("Bosk Troll", "Minion", ""),
        ]);
        assert!(out.contains(r#"Profile {name:"Shallow Grave", text:"Genesis → Discard your top two spells.", program:None, tags:&["site", "mill"]"#));
        assert!(out.contains(r#"Profile {name:"Avatar of Air", text:"Tap → Draw a site.", program:None, tags:&["avatar"]"#));
        assert!(out.contains(r#"Profile {name:"Vandal Imp", text:"Genesis → Destroy a random artifact.", program:None, tags:&["unit", "artifactRemoval"]"#));
        assert!(out.contains(r#"Profile {name:"Desecrator Kite", text:"Airborne\n\nAt the end of your turn, deal 1 damage to this site.", program:None, tags:&["unit", "damage", "ping"]"#));
        assert!(out.contains(r#"Profile {name:"Bosk Troll", text:"", program:None, tags:&["unit"]"#));
    }
}
