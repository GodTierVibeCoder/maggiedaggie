//! Phase 4 (v0.5.30): En-Chou (Life & Blood Debts), Face (Mianzi), and the Weijunzi Hypocrite Path.
//!
//! Pure deterministic social/moral ledger with zero rendering or audio imports and zero
//! `SimRng`/`NameRng` consumption inside passive hooks (death, rescues, duels, background aging).

use crate::components::*;
use crate::grid::GridPos;
use crate::save::ReplayCommand;
use crate::scene_popups::{ScenePopupData, ScenePopupQueue, VfxEvent};
use crate::sim::Simulation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

const MAX_EVIDENCE: usize = 10;
const MAX_LIFE_DEBTS: usize = 12;
const MAX_BLOOD_FEUDS: usize = 10;

pub const SILENCE_BRIBE_COPPER: u64 = 25;
pub const GLANCE_MIN_FACE: i32 = 70;
pub const GLANCE_MAX_DIST: i32 = 5;
pub const SPARE_MAX_HP_PCT: i32 = 35;

const AVENGER_SURNAMES: &[&str] = &[
    "Yan", "Lin", "Shen", "Gu", "Bai", "Xiao", "Ye", "Huo", "Tang", "Mo", "Su", "Chu",
];
const AVENGER_GIVENS: &[&str] = &[
    "Qing", "Wuyou", "Feng", "Cang", "Yue", "Heng", "Zhen", "Ming", "Xue", "Lang", "Shuang", "Jue",
];

fn deterministic_avenger_name(seed_id: u64, victim_sid: u64) -> String {
    let mix = seed_id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ victim_sid.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let sn = AVENGER_SURNAMES[(mix as usize) % AVENGER_SURNAMES.len()];
    let gn = AVENGER_GIVENS[((mix >> 11) as usize) % AVENGER_GIVENS.len()];
    format!("{sn} {gn}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceEntry {
    pub id: u64,
    pub witness_name: String,
    pub holder_faction: String,
    pub deed: String,
    pub day: u32,
    #[serde(default)]
    pub destroyed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifeDebt {
    pub id: u64,
    pub debtor_sid: u64,
    pub debtor_name: String,
    pub faction: String,
    pub reason: String,
    pub day_owed: u32,
    #[serde(default)]
    pub repaid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloodFeud {
    pub id: u64,
    pub avenger_name: String,
    pub slain_kin: String,
    pub faction: String,
    pub origin_day: u32,
    #[serde(default)]
    pub days_elapsed: u32,
    pub maturity_days: u32,
    #[serde(default)]
    pub realm_tier: u8,
    #[serde(default)]
    pub emerged: bool,
    #[serde(default)]
    pub resolved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avenger_sid: Option<u64>,
}

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JianghuCodeState {
    pub face: i32,
    pub public_renown: i32,
    pub secret_karma: i32,
    pub unmasked_hypocrite: bool,
    pub hypocrite_scandals: u32,
    pub evidence: Vec<EvidenceEntry>,
    pub life_debts: Vec<LifeDebt>,
    pub blood_feuds: Vec<BloodFeud>,
    pub next_entry_id: u64,
    pub glances_settled: u32,
    pub debts_repaid: u32,
    pub feuds_resolved: u32,
}

impl Default for JianghuCodeState {
    fn default() -> Self {
        Self {
            face: 50,
            public_renown: 20,
            secret_karma: 0,
            unmasked_hypocrite: false,
            hypocrite_scandals: 0,
            evidence: Vec::new(),
            life_debts: Vec::new(),
            blood_feuds: Vec::new(),
            next_entry_id: 1,
            glances_settled: 0,
            debts_repaid: 0,
            feuds_resolved: 0,
        }
    }
}

impl JianghuCodeState {
    pub fn is_weijunzi_hypocrite(&self) -> bool {
        self.public_renown >= 45 && self.secret_karma >= 35 && !self.unmasked_hypocrite
    }

    pub fn face_tier_label(&self) -> &'static str {
        match self.face {
            85.. => "Peerless Majesty",
            70..=84 => "Commanding Face",
            45..=69 => "Respected Name",
            25..=44 => "Shaky Standing",
            _ => "Disgraced",
        }
    }

    pub fn active_evidence_count(&self) -> usize {
        self.evidence.iter().filter(|e| !e.destroyed).count()
    }

    pub fn unpaid_debt_count(&self) -> usize {
        self.life_debts.iter().filter(|d| !d.repaid).count()
    }

    pub fn active_feud_count(&self) -> usize {
        self.blood_feuds.iter().filter(|f| !f.resolved).count()
    }

    pub fn matured_feud_count(&self) -> usize {
        self.blood_feuds
            .iter()
            .filter(|f| !f.resolved && !f.emerged && f.days_elapsed >= f.maturity_days)
            .count()
    }
}

fn current_day(world: &World) -> u32 {
    world
        .get_resource::<GameTime>()
        .map_or(1, |gt| (gt.ticks / TICKS_PER_DAY) as u32 + 1)
}

fn ensure_state(world: &mut World) {
    if world.get_resource::<JianghuCodeState>().is_none() {
        world.insert_resource(JianghuCodeState::default());
    }
}

pub fn add_face(world: &mut World, delta: i32) {
    ensure_state(world);
    let mut st = world.resource_mut::<JianghuCodeState>();
    st.face = (st.face + delta).clamp(0, 100);
}

pub fn add_public_renown(world: &mut World, delta: i32) {
    ensure_state(world);
    let mut st = world.resource_mut::<JianghuCodeState>();
    st.public_renown = (st.public_renown + delta).clamp(0, 100);
}

pub fn add_secret_karma(world: &mut World, delta: i32) {
    ensure_state(world);
    let mut st = world.resource_mut::<JianghuCodeState>();
    st.secret_karma = (st.secret_karma + delta).clamp(0, 100);
}

/// Sync witnessed crimes into the Jianghu moral ledger (Secret Karma, Face, Evidence & Weijunzi exposure).
/// Zero `SimRng` consumption so deterministic replays stay locked.
pub fn on_crime_committed(
    world: &mut World,
    faction: &str,
    charge: &str,
    heat: u64,
    mask_active: bool,
) {
    ensure_state(world);
    let karma_add = (heat / 8).clamp(3, 18) as i32;
    add_secret_karma(world, karma_add);
    if !mask_active {
        let face_loss = (heat / 15).clamp(1, 6) as i32;
        add_face(world, -face_loss);
    }
    if heat >= 20 {
        let witness = format!("{} Bailiff", faction.replace('_', " "));
        let _ = record_evidence(world, witness, faction.to_string(), charge.to_string());
    }
    let expose = !mask_active
        && heat >= 80
        && world.resource::<JianghuCodeState>().is_weijunzi_hypocrite();
    if expose {
        {
            let mut st = world.resource_mut::<JianghuCodeState>();
            st.unmasked_hypocrite = true;
            st.hypocrite_scandals = st.hypocrite_scandals.saturating_add(1);
            st.face = (st.face - 15).clamp(0, 100);
            st.public_renown = (st.public_renown - 20).clamp(0, 100);
        }
        if let Some(mut emp) = world.get_resource_mut::<crate::mortal_empire::MortalEmpireState>() {
            emp.jinyiwei_terror = (emp.jinyiwei_terror + 6).min(100);
            emp.edicts_log
                .push("Dragon-Guard scandal dossier opened on unmasked hypocrite.".to_string());
        }
        push_log(
            world,
            "WEIJUNZI EXPOSED! Your brazen crime tears away your righteous mask (-15 Face, -20 Renown, Dragon-Guard alert!).",
        );
    }
}

pub fn record_evidence(
    world: &mut World,
    witness_name: String,
    holder_faction: String,
    deed: String,
) -> u64 {
    ensure_state(world);
    let day = current_day(world);
    let mut st = world.resource_mut::<JianghuCodeState>();
    let id = st.next_entry_id;
    st.next_entry_id = st.next_entry_id.saturating_add(1);
    st.evidence.push(EvidenceEntry {
        id,
        witness_name,
        holder_faction,
        deed,
        day,
        destroyed: false,
    });
    if st.evidence.len() > MAX_EVIDENCE {
        if let Some(pos) = st.evidence.iter().position(|e| e.destroyed) {
            st.evidence.remove(pos);
        } else {
            st.evidence.remove(0);
        }
    }
    id
}

pub fn record_life_debt(
    world: &mut World,
    debtor_sid: u64,
    debtor_name: String,
    faction: String,
    reason: String,
) -> u64 {
    ensure_state(world);
    let day_owed = current_day(world);
    let mut st = world.resource_mut::<JianghuCodeState>();
    if debtor_sid != 0
        && let Some(existing) = st
            .life_debts
            .iter()
            .find(|d| !d.repaid && d.debtor_sid == debtor_sid)
    {
        return existing.id;
    }
    let id = st.next_entry_id;
    st.next_entry_id = st.next_entry_id.saturating_add(1);
    st.life_debts.push(LifeDebt {
        id,
        debtor_sid,
        debtor_name,
        faction,
        reason,
        day_owed,
        repaid: false,
    });
    if st.life_debts.len() > MAX_LIFE_DEBTS {
        if let Some(pos) = st.life_debts.iter().position(|d| d.repaid) {
            st.life_debts.remove(pos);
        } else {
            st.life_debts.remove(0);
        }
    }
    id
}

pub fn record_blood_feud(
    world: &mut World,
    slain_kin: String,
    faction: String,
    victim_sid: u64,
    realm_tier: u8,
) -> u64 {
    ensure_state(world);
    let origin_day = current_day(world);
    let mut st = world.resource_mut::<JianghuCodeState>();
    if let Some(existing) = st
        .blood_feuds
        .iter()
        .find(|f| !f.resolved && f.slain_kin == slain_kin)
    {
        return existing.id;
    }
    let id = st.next_entry_id;
    st.next_entry_id = st.next_entry_id.saturating_add(1);
    let avenger_name = deterministic_avenger_name(id, victim_sid);
    let maturity_days = 45 + ((victim_sid % 3) as u32) * 15;
    st.blood_feuds.push(BloodFeud {
        id,
        avenger_name,
        slain_kin,
        faction,
        origin_day,
        days_elapsed: 0,
        maturity_days,
        realm_tier: realm_tier.clamp(1, 4),
        emerged: false,
        resolved: false,
        avenger_sid: None,
    });
    if st.blood_feuds.len() > MAX_BLOOD_FEUDS {
        if let Some(pos) = st.blood_feuds.iter().position(|f| f.resolved) {
            st.blood_feuds.remove(pos);
        } else {
            st.blood_feuds.remove(0);
        }
    }
    id
}

/// Advance background training days for all active Blood Feuds (`Chou`).
/// Never consumes `SimRng` or `NameRng`.
pub fn tick_blood_feuds(world: &mut World, days: u32) {
    if days == 0 {
        return;
    }
    ensure_state(world);
    let cur_day = current_day(world);
    let mut newly_matured: Vec<(String, String)> = Vec::new();
    {
        let mut st = world.resource_mut::<JianghuCodeState>();
        for feud in &mut st.blood_feuds {
            if feud.resolved {
                continue;
            }
            let was_mature = feud.days_elapsed >= feud.maturity_days;
            feud.days_elapsed = feud.days_elapsed.saturating_add(days);
            if !was_mature && feud.days_elapsed >= feud.maturity_days {
                feud.realm_tier = feud.realm_tier.saturating_add(1).min(4);
                newly_matured.push((feud.avenger_name.clone(), feud.slain_kin.clone()));
            }
        }
    }
    if !newly_matured.is_empty()
        && let Some(mut ws) = world.get_resource_mut::<WorldState>()
    {
        for (avenger, kin) in newly_matured {
            ws.push_chronicle(
                cur_day,
                "Blood Feud",
                format!(
                    "Avenging Prodigy {avenger} completed bitter training, swearing vengeance for {kin}!"
                ),
            );
        }
    }
}

/// Hooked in `systems::handle_death` BEFORE `HostileAi` is stripped from `victim`.
/// Never consumes `SimRng` or `NameRng`.
pub fn on_entity_death(world: &mut World, victim: Entity, killer: Option<Entity>) {
    ensure_state(world);
    let vsid = world.get::<StableId>(victim).map_or(0, |s| s.0);

    // 1. Check if the slain creature was an emerged Blood Feud avenger.
    if vsid != 0 {
        let mut resolved_name = None;
        {
            let mut st = world.resource_mut::<JianghuCodeState>();
            if let Some(f) = st
                .blood_feuds
                .iter_mut()
                .find(|f| !f.resolved && f.avenger_sid == Some(vsid))
            {
                f.resolved = true;
                resolved_name = Some(f.avenger_name.clone());
            }
            if resolved_name.is_some() {
                st.feuds_resolved = st.feuds_resolved.saturating_add(1);
                st.face = (st.face + 6).clamp(0, 100);
            }
        }
        if let Some(aname) = resolved_name {
            push_log(
                world,
                format!("Blood feud settled: {aname}'s vow of vengeance ends in the dust (+6 Face)."),
            );
        }
    }

    // 2. Track secret murder karma, witnesses, and surviving kin Blood Feuds.
    let Some(killer_e) = killer else { return };
    if world.get::<DirectPlayerControl>(killer_e).is_none() || victim == killer_e {
        return;
    }
    if world.get::<HostileAi>(victim).is_some()
        || world.get::<CorpsePuppet>(victim).is_some()
        || world.get::<crate::dungeon::RealmGuardian>(victim).is_some()
    {
        return;
    }
    let victim_fac = world
        .get::<Faction>(victim)
        .map(|f| f.0.clone())
        .unwrap_or_default();
    if matches!(victim_fac.as_str(), "beasts" | "wildlife" | "heart_demons") {
        return;
    }

    let victim_name = world
        .get::<DisplayName>(victim)
        .map(|d| d.0.clone())
        .unwrap_or_else(|| "a traveler".to_string());
    let has_proper_or_named = world.get::<ProperName>(victim).is_some()
        || world.get::<DisplayName>(victim).is_some();
    let vpos = world.get::<GridPos>(victim).copied();

    add_secret_karma(world, 18);

    // Search for the nearest living peaceful witness within Chebyshev 7.
    if let Some(vp) = vpos {
        let witness = {
            let mut q = world.query_filtered::<(Entity, &GridPos, &Faction, Option<&DisplayName>), (With<NeutralAi>, Without<Dead>)>();
            q.iter(world)
                .filter(|(e, p, f, _)| {
                    *e != victim
                        && *e != killer_e
                        && !matches!(f.0.as_str(), "beasts" | "wildlife")
                        && p.chebyshev(vp) <= 7
                })
                .min_by_key(|(e, p, _, _)| (p.chebyshev(vp), *e))
                .map(|(_, _, f, dn)| {
                    let wn = dn
                        .map(|d| d.0.clone())
                        .unwrap_or_else(|| "A passing witness".to_string());
                    (wn, f.0.clone())
                })
        };
        if let Some((wname, wfac)) = witness {
            record_evidence(
                world,
                wname.clone(),
                wfac,
                format!("secretly slew {victim_name}"),
            );
            push_log(
                world,
                format!("{wname} witnessed your killing of {victim_name}! Incriminating evidence recorded."),
            );
        }
    }

    // Spawn a Blood Feud (Chou) tracker for named/sect victims if cap allows.
    let active_feuds = world.resource::<JianghuCodeState>().active_feud_count();
    if has_proper_or_named
        && !victim_fac.is_empty()
        && !matches!(victim_fac.as_str(), "bandits" | "blood_saber_cult" | "black_wind_bandits")
        && active_feuds < 6
    {
        let tier = if world
            .get::<Cultivation>(victim)
            .is_some_and(|c| c.realm != "mortal" && c.realm != "qi_condensation")
        {
            2
        } else {
            1
        };
        record_blood_feud(world, victim_name, victim_fac, vsid, tier);
    }
}

fn find_living_by_sid(world: &World, sid: u64) -> Option<Entity> {
    world.iter_entities().find_map(|er| {
        (er.get::<StableId>().is_some_and(|s| s.0 == sid) && !er.contains::<Dead>()).then_some(er.id())
    })
}

fn pick_valid_creature(world: &World, preferred: &[&str]) -> Option<String> {
    let reg = world.resource::<crate::content::ContentRegistry>();
    for id in preferred {
        if reg.creatures.contains_key(*id) {
            return Some((*id).to_string());
        }
    }
    reg.creatures.keys().next().cloned()
}

impl Simulation {
    pub fn jianghu_code(&self) -> &JianghuCodeState {
        self.world().resource::<JianghuCodeState>()
    }

    /// High Face (`>= 70`) pacifies a lesser non-boss hostile within 5 tiles without bloodshed.
    pub fn settle_with_glance(&mut self, target_sid: u64, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local scene to settle disputes with a glance.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let face = self.jianghu_code().face;
        if face < GLANCE_MIN_FACE {
            return Err(format!(
                "Your Face (Mianzi) is too low ({face}/{GLANCE_MIN_FACE}) to cow foes with a glance."
            ));
        }
        let ppos = self.player_pos().ok_or("No player position.")?;
        let target = find_living_by_sid(self.world(), target_sid)
            .ok_or("Target is no longer present.")?;
        if target == player || self.world().get::<HostileAi>(target).is_none() {
            return Err("Target is not a hostile challenger.".to_string());
        }
        if self.world().get::<crate::dungeon::RealmGuardian>(target).is_some()
            || self.world().get::<crate::nemesis::NemesisMark>(target).is_some()
        {
            return Err("A realm boss or sworn nemesis will not back down from a glance alone.".to_string());
        }
        let tpos = self.world().get::<GridPos>(target).copied().ok_or("Target has no position.")?;
        if ppos.chebyshev(tpos) > GLANCE_MAX_DIST {
            return Err(format!("Move within {GLANCE_MAX_DIST} tiles to lock eyes with them."));
        }
        let tname = self
            .world()
            .get::<DisplayName>(target)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "the ruffian".to_string());

        {
            let world = self.world_mut();
            world.entity_mut(target).remove::<HostileAi>().insert(NeutralAi);
            if let Some(mut intent) = world.get_mut::<Intent>(target) {
                intent.0 = None;
            }
            crate::social::remember(world, target, player, "awed by commanding gaze", 12, false);
            {
                let mut st = world.resource_mut::<JianghuCodeState>();
                st.face = (st.face + 4).clamp(0, 100);
                st.glances_settled = st.glances_settled.saturating_add(1);
            }
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: tpos.x,
                cy: tpos.y,
                cells: vec![(tpos.x, tpos.y)],
                motif: "face_glance".to_string(),
                color_slot: 29,
                shockwave: true,
            });
            pq.push_floating(tpos, "SETTLED BY A GLANCE!", "status");
        }
        if record {
            self.push_replay(ReplayCommand::SettleWithGlance(target_sid));
        }
        let msg = format!(
            "A single cold glance stops {tname} in their tracks. They sheathe their weapon and step back (+4 Face)."
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Spare a beaten (`<= 35%` HP) non-boss hostile within 2 tiles and bind a Life Debt (`En`).
    pub fn spare_and_bind_debt(&mut self, target_sid: u64, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local scene to spare a foe.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("No player position.")?;
        let target = find_living_by_sid(self.world(), target_sid)
            .ok_or("Target is no longer present.")?;
        if target == player || self.world().get::<HostileAi>(target).is_none() {
            return Err("Target is not an active hostile.".to_string());
        }
        if self.world().get::<crate::dungeon::RealmGuardian>(target).is_some() {
            return Err("A realm guardian cannot be bound into a personal life debt.".to_string());
        }
        let tpos = self.world().get::<GridPos>(target).copied().ok_or("Target has no position.")?;
        if ppos.chebyshev(tpos) > 2 {
            return Err("Close to within 2 tiles to spare them and bind a Life Debt (En).".to_string());
        }
        let hp = self.world().get::<Health>(target).copied().ok_or("Target has no health.")?;
        if hp.current * 100 > hp.max * SPARE_MAX_HP_PCT {
            return Err(format!("Weaken them to {SPARE_MAX_HP_PCT}% HP or lower first."));
        }
        let tname = self
            .world()
            .get::<DisplayName>(target)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "a spared foe".to_string());
        let tfac = self
            .world()
            .get::<Faction>(target)
            .map(|f| f.0.clone())
            .unwrap_or_else(|| "jianghu".to_string());

        {
            let world = self.world_mut();
            world.entity_mut(target).remove::<HostileAi>().insert(NeutralAi);
            if let Some(mut intent) = world.get_mut::<Intent>(target) {
                intent.0 = None;
            }
            if let Some(mut thp) = world.get_mut::<Health>(target) {
                thp.current = thp.current.max((thp.max / 4).max(2));
            }
            crate::social::remember(world, target, player, "spared my life", 35, false);
            record_life_debt(
                world,
                target_sid,
                tname.clone(),
                tfac,
                "spared on the brink of death".to_string(),
            );
            add_face(world, 8);
            add_public_renown(world, 6);
            if world
                .resource::<crate::content::ContentRegistry>()
                .items
                .contains_key("en_debt_jade_tally")
                && let Some(tally) = crate::items::spawn_standard_item(world, "en_debt_jade_tally")
                && let Some(mut inv) = world.get_mut::<Inventory>(player)
            {
                inv.items.push(tally);
            }
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: tpos.x,
                cy: tpos.y,
                cells: vec![(tpos.x, tpos.y)],
                motif: "blood_oath_bell".to_string(),
                color_slot: 30,
                shockwave: false,
            });
            pq.push_floating(tpos, "LIFE DEBT (EN) BOUND!", "qi");
        }
        if record {
            self.push_replay(ReplayCommand::SpareBindLifeDebt(target_sid));
        }
        let msg = format!(
            "You spare {tname} and claim a jade life-debt tally (En)! (+8 Face, +6 Public Renown)"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Invoke an unpaid Life Debt (`En`) to summon an allied rescuer beside you (+15 HP, +10 Qi).
    pub fn call_in_life_debt(&mut self, debt_id: u64, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local scene before calling in a Life Debt (En).".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("No player position.")?;
        let player_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
        let player_fac = self
            .world()
            .get::<Faction>(player)
            .map(|f| f.0.clone())
            .unwrap_or_else(|| "player".to_string());

        let (resolved_id, debtor_name) = {
            let st = self.jianghu_code();
            let entry = if debt_id == 0 {
                st.life_debts.iter().find(|d| !d.repaid)
            } else {
                st.life_debts.iter().find(|d| d.id == debt_id && !d.repaid)
            };
            let d = entry.ok_or("No unpaid Life Debt (En) available to call in.")?;
            (d.id, d.debtor_name.clone())
        };

        let spot = self
            .nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[player])
            .unwrap_or(GridPos::new(ppos.x + 1, ppos.y));
        let kind = pick_valid_creature(self.world(), &["sect_disciple", "imperial_guard", "villager"])
            .ok_or("No valid rescuer creature archetype available.")?;
        let rescuer = self
            .spawn_creature(&kind, spot, false)
            .map_err(|e| format!("Failed to summon rescuer: {e}"))?;

        {
            let world = self.world_mut();
            world
                .entity_mut(rescuer)
                .remove::<HostileAi>()
                .remove::<NeutralAi>()
                .insert((
                    DisplayName(debtor_name.clone()),
                    ProperName,
                    Companion { leader: player_sid },
                    Faction(player_fac),
                ));
            if let Some(mut hp) = world.get_mut::<Health>(player) {
                hp.current = (hp.current + 15).min(hp.max);
            }
            if let Some(mut qi) = world.get_mut::<Qi>(player) {
                qi.current = (qi.current + 10).min(qi.max);
            }
            {
                let mut st = world.resource_mut::<JianghuCodeState>();
                if let Some(d) = st.life_debts.iter_mut().find(|d| d.id == resolved_id) {
                    d.repaid = true;
                }
                st.debts_repaid = st.debts_repaid.saturating_add(1);
                st.face = (st.face + 3).clamp(0, 100);
            }
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: spot.x,
                cy: spot.y,
                cells: vec![(spot.x, spot.y)],
                motif: "blood_oath_bell".to_string(),
                color_slot: 30,
                shockwave: true,
            });
            pq.push_floating(ppos, "EN REPAID! +15 HP +10 Qi", "qi");
        }
        if record {
            self.push_replay(ReplayCommand::CallInLifeDebt(resolved_id));
        }
        self.refresh_vision();
        let msg = format!(
            "{debtor_name} answers your jade tally, arriving beside you to repay a Life Debt (En)! (+15 HP, +10 Qi, +3 Face)"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Silence or bribe a witness holding incriminating evidence (25c, or free at Face >= 80).
    pub fn silence_witness_evidence(&mut self, evidence_id: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let (resolved_id, witness_name) = {
            let st = self.jianghu_code();
            let ev = if evidence_id == 0 {
                st.evidence.iter().find(|e| !e.destroyed)
            } else {
                st.evidence.iter().find(|e| e.id == evidence_id && !e.destroyed)
            };
            let found = ev.ok_or("No active witness evidence remains.")?;
            (found.id, found.witness_name.clone())
        };

        let free_by_face = self.jianghu_code().face >= 80;
        if !free_by_face {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(SILENCE_BRIBE_COPPER));
            if !paid {
                return Err(format!(
                    "Requires {SILENCE_BRIBE_COPPER}c copper to bribe {witness_name} (or Face 80+ to silence with awe)."
                ));
            }
        }

        {
            let world = self.world_mut();
            let mut st = world.resource_mut::<JianghuCodeState>();
            if let Some(ev) = st.evidence.iter_mut().find(|e| e.id == resolved_id) {
                ev.destroyed = true;
            }
            st.secret_karma = (st.secret_karma + 4).clamp(0, 100);
        }
        if record {
            self.push_replay(ReplayCommand::SilenceWitnessEvidence(resolved_id));
        }
        let method = if free_by_face {
            "a chilling display of high Face"
        } else {
            "25c hush silver"
        };
        let msg = format!(
            "You silence {witness_name} with {method}. The ledger turns to ash (+4 Secret Karma)."
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Expose the player's hidden misdeeds in a dramatic Weijunzi hypocrite scandal.
    pub fn expose_hypocrite_scandal(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let pname = self
            .world()
            .get::<DisplayName>(player)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "The Cultivator".to_string());

        let (is_hypocrite, active_ev_lines): (bool, Vec<String>) = {
            let st = self.jianghu_code();
            let lines = st
                .evidence
                .iter()
                .filter(|e| !e.destroyed)
                .take(3)
                .map(|e| format!("Witness {}: {}", e.witness_name, e.deed))
                .collect();
            (st.is_weijunzi_hypocrite(), lines)
        };
        if !is_hypocrite && active_ev_lines.is_empty() {
            return Err("No active hypocrite mask or witness evidence can be exposed right now.".to_string());
        }

        {
            let world = self.world_mut();
            let day = current_day(world);
            {
                let mut st = world.resource_mut::<JianghuCodeState>();
                st.unmasked_hypocrite = true;
                st.hypocrite_scandals = st.hypocrite_scandals.saturating_add(1);
                st.face = (st.face - 35).clamp(0, 100);
                st.public_renown = (st.public_renown - 40).clamp(0, 100);
            }
            for fac in ["azure_cloud_sect", "willow_ford", "mortal_imperial_court"] {
                crate::social::add_reputation(world, fac, -15);
            }
            if let Some(mut ws) = world.get_resource_mut::<WorldState>() {
                ws.push_chronicle(
                    day,
                    "Scandal",
                    format!("Mask shattered! {pname} unmasked as a Weijunzi hypocrite!"),
                );
            }
            let mut popup_lines = active_ev_lines;
            if popup_lines.is_empty() {
                popup_lines.push("Whispered crimes catch up to your spotless reputation.".to_string());
            }
            popup_lines.push("Righteous factions drop standing by -15.".to_string());
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "mask_shatter".to_string(),
                color_slot: 25,
                shockwave: true,
            });
            pq.push_floating(ppos, "MASK SHATTERED!", "danger");
            pq.push_scene(ScenePopupData {
                kind: "weijunzi_scandal".to_string(),
                icon: "scroll".to_string(),
                title: "Mask Shattered! Weijunzi Exposed!".to_string(),
                subtitle: "Public Hypocrite Scandal".to_string(),
                flavor: "Behind the gentleman's jade fan lay a ledger written in blood.".to_string(),
                lines: popup_lines,
                badges: vec![
                    "-35 Face".to_string(),
                    "-40 Public Renown".to_string(),
                    "Unmasked Weijunzi".to_string(),
                ],
            });
        }
        if record {
            self.push_replay(ReplayCommand::ExposeHypocriteScandal);
        }
        let msg = format!(
            "Mask shattered! {pname} is exposed across the Jianghu as an unmasked Weijunzi hypocrite (-35 Face, -40 Public Renown)!"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Spawn a matured Blood Feud (`Chou`) avenger as a named hostile prodigy hunting the player.
    pub fn spawn_blood_feud_avenger(&mut self, feud_id: u64, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local scene to confront a Blood Feud avenger.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("No player position.")?;

        let (resolved_id, avenger_name, slain_kin, realm_tier) = {
            let st = self.jianghu_code();
            let entry = if feud_id == 0 {
                st.blood_feuds
                    .iter()
                    .find(|f| !f.resolved && !f.emerged && f.days_elapsed >= f.maturity_days)
            } else {
                st.blood_feuds
                    .iter()
                    .find(|f| f.id == feud_id && !f.resolved && !f.emerged && f.days_elapsed >= f.maturity_days)
            };
            let f = entry.ok_or("No matured Blood Feud avenger is ready to emerge.")?;
            (f.id, f.avenger_name.clone(), f.slain_kin.clone(), f.realm_tier)
        };

        let spot = self
            .nearest_free_cell_except(GridPos::new(ppos.x + 2, ppos.y), &[player])
            .unwrap_or(GridPos::new(ppos.x + 2, ppos.y));
        let kind = pick_valid_creature(self.world(), &["masked_cutthroat", "jackal_bandit", "sect_disciple"])
            .ok_or("No valid avenger creature archetype available.")?;
        let avenger = self
            .spawn_creature(&kind, spot, false)
            .map_err(|e| format!("Failed to spawn avenger: {e}"))?;

        {
            let world = self.world_mut();
            let asid = world.get::<StableId>(avenger).map_or(0, |s| s.0);
            world
                .entity_mut(avenger)
                .remove::<NeutralAi>()
                .insert((
                    HostileAi,
                    DisplayName(format!("Avenging Prodigy {avenger_name}")),
                    ProperName,
                ));
            if let Some(mut hp) = world.get_mut::<Health>(avenger) {
                let bonus = 12 * realm_tier as i32;
                hp.max += bonus;
                hp.current = hp.max;
            }
            if let Some(mut cb) = world.get_mut::<Combat>(avenger) {
                let atk_bonus = 2 * realm_tier as i32;
                cb.damage.min += atk_bonus;
                cb.damage.max += atk_bonus;
            }
            {
                let mut st = world.resource_mut::<JianghuCodeState>();
                if let Some(f) = st.blood_feuds.iter_mut().find(|f| f.id == resolved_id) {
                    f.emerged = true;
                    f.avenger_sid = Some(asid);
                }
            }
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: spot.x,
                cy: spot.y,
                cells: vec![(spot.x, spot.y)],
                motif: "blood_oath_bell".to_string(),
                color_slot: 25,
                shockwave: true,
            });
            pq.push_floating(spot, "BLOOD FOR BLOOD!", "danger");
        }
        if record {
            self.push_replay(ReplayCommand::SpawnBloodFeudAvenger(resolved_id));
        }
        self.refresh_vision();
        let msg = format!(
            "\"Blood for blood! Remember {slain_kin}!\" Avenging Prodigy {avenger_name} arrives to settle the feud!"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
