//! Phase 13 (`v0.5.30`): Sect Commander Governance State, Gate Intake & Spy Detection,
//! Overworld Expedition Squads, Peak Specializations, Disciple Mood/Drama & Sect Laws.

use crate::components::*;
use crate::grid::GridPos;
use crate::save::ReplayCommand;
use crate::sect::{ColonistAi, SectJob, SectRank, SectState};
use crate::sim::Simulation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectLawDoctrine {
    Righteous,
    #[default]
    Pragmatic,
    Demonic,
}

impl SectLawDoctrine {
    pub fn id(self) -> &'static str {
        match self {
            Self::Righteous => "righteous",
            Self::Pragmatic => "pragmatic",
            Self::Demonic => "demonic",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Righteous => "Righteous Orthodox",
            Self::Pragmatic => "Pragmatic Neutral",
            Self::Demonic => "Demonic Ruthless",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "righteous" => Self::Righteous,
            "demonic" => Self::Demonic,
            _ => Self::Pragmatic,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateApplicant {
    pub id: u64,
    pub name: String,
    pub root_label: String,
    pub realm_label: String,
    pub talent_score: u8,
    pub is_rival_spy: bool,
    pub spy_revealed: bool,
    pub bio: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectExpedition {
    pub id: u64,
    pub target_name: String,
    pub target_xy: (i32, i32),
    pub mission_kind: String,
    pub member_sids: Vec<u64>,
    pub member_names: Vec<String>,
    pub launch_day: u32,
    pub return_day: u32,
    pub completed: bool,
    pub report: String,
    pub loot_stones: i32,
    pub loot_herbs: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscipleDramaEvent {
    pub id: u64,
    pub disciple_sid: u64,
    pub disciple_name: String,
    pub kind: String,
    pub summary: String,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeakSpecialization {
    pub district_xy: (i32, i32),
    pub peak_role: String,
}

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SectCommanderState {
    pub next_id: u64,
    pub last_day: u32,
    pub doctrine: SectLawDoctrine,
    pub stipend_level: u8,
    pub gate_locked: bool,
    pub disciple_moods: BTreeMap<u64, i32>,
    pub inner_demon_risk: BTreeMap<u64, u8>,
    pub mentor_pairs: BTreeMap<u64, u64>,
    pub gate_applicants: Vec<GateApplicant>,
    pub expeditions: Vec<SectExpedition>,
    pub drama_events: Vec<DiscipleDramaEvent>,
    pub peak_specs: Vec<PeakSpecialization>,
    #[serde(default)]
    pub undercover_spy_sids: BTreeSet<u64>,
    #[serde(default)]
    pub converted_spy_sids: BTreeSet<u64>,
    #[serde(default)]
    pub spy_sabotage_log: Vec<String>,
    #[serde(default)]
    pub last_festival_day: u32,
}

impl Default for SectCommanderState {
    fn default() -> Self {
        Self {
            next_id: 1,
            last_day: 0,
            doctrine: SectLawDoctrine::Pragmatic,
            stipend_level: 1,
            gate_locked: false,
            disciple_moods: BTreeMap::new(),
            inner_demon_risk: BTreeMap::new(),
            mentor_pairs: BTreeMap::new(),
            gate_applicants: Vec::new(),
            expeditions: Vec::new(),
            drama_events: Vec::new(),
            peak_specs: Vec::new(),
            undercover_spy_sids: BTreeSet::new(),
            converted_spy_sids: BTreeSet::new(),
            spy_sabotage_log: Vec::new(),
            last_festival_day: 0,
        }
    }
}

fn find_sect_treasury_entity(world: &World) -> Option<Entity> {
    let saved_sid = world.get_resource::<SectState>().and_then(|s| s.treasury_chest_sid);
    world.iter_entities().find_map(|er| {
        let pf = er.get::<PlacedFurniture>()?;
        let sid = er.get::<StableId>()?.0;
        let matches = saved_sid == Some(sid)
            || (pf.owner_faction.as_deref() == Some("player_sect") && pf.def_id == "iron_vault_chest");
        matches.then_some(er.id())
    })
}

fn treasury_has_healing_pill(world: &World) -> bool {
    let Some(te) = find_sect_treasury_entity(world) else {
        return false;
    };
    let Some(inv) = world.get::<Inventory>(te) else {
        return false;
    };
    let reg = world.resource::<crate::content::ContentRegistry>();
    inv.items.iter().any(|&ie| {
        world
            .get::<ItemKind>(ie)
            .and_then(|k| reg.items.get(&k.0))
            .is_some_and(|d| d.on_use.as_ref().is_some_and(|u| u.heal > 0))
    })
}

fn take_healing_pill_from_treasury(world: &mut World) -> bool {
    let Some(te) = find_sect_treasury_entity(world) else {
        return false;
    };
    let pill = {
        let reg = world.resource::<crate::content::ContentRegistry>();
        world.get::<Inventory>(te).and_then(|inv| {
            inv.items.iter().copied().find(|&ie| {
                world
                    .get::<ItemKind>(ie)
                    .and_then(|k| reg.items.get(&k.0))
                    .is_some_and(|d| d.on_use.as_ref().is_some_and(|u| u.heal > 0))
            })
        })
    };
    let Some(pe) = pill else {
        return false;
    };
    if let Some(mut inv) = world.get_mut::<Inventory>(te) {
        inv.items.retain(|&x| x != pe);
    }
    if let Ok(ent) = world.get_entity_mut(pe) {
        ent.despawn();
    }
    true
}

const APP_NAMES: &[&str] = &[
    "Shen Qingsong",
    "Su Waner",
    "Zhao Tie",
    "Bai Lingshuang",
    "Chen Mufeng",
    "Xu Yan",
    "Wen Ruyu",
    "Han Wudi",
];

const APP_ROOTS: &[&str] = &[
    "Dual Wood-Water (Good)",
    "Single Sword-Metal (Prodigy!)",
    "Four-Element Mixed (Fair)",
    "Triple Fire-Wood-Earth (Steady)",
    "Heavenly Thunder Variant (Rare!)",
];

fn make_applicant(id: u64, day: u32, slot: usize, world_seed: u64) -> GateApplicant {
    let mut rng = crate::rng::SimRng::derive(
        world_seed ^ id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (day as u64).wrapping_mul(0x517C_C1B7_2722_0A95),
        crate::rng::streams::PROC_EVENTS,
    );
    let idx = (id as usize + day as usize + slot * 3) % APP_NAMES.len();
    let ridx = (id as usize + slot * 2) % APP_ROOTS.len();
    let talent = (52 + ((id.wrapping_mul(17) + slot as u64 * 11) % 44)) as u8;
    let is_rival_spy = rng.below(100) < 22;
    let bio = match rng.below(4) {
        0 => "Orphaned mountain youth seeking steady dao mentorship and shelter.",
        1 => "Carries crisp handwriting and an unusually clean travel writ from a distant valley.",
        2 => "Former herb-picker whose boots are oddly clean for someone crossing the muddy pass.",
        _ => "Quiet wanderer with calloused sword-hands and a modest bundle of dried rations.",
    };
    GateApplicant {
        id,
        name: APP_NAMES[idx].to_string(),
        root_label: APP_ROOTS[ridx].to_string(),
        realm_label: if talent >= 82 { "Qi Condensation" } else { "Mortal" }.to_string(),
        talent_score: talent,
        is_rival_spy,
        spy_revealed: false,
        bio: bio.to_string(),
    }
}

/// Daily sect commander tick: gate applicants, returning expeditions, moods, and disciple drama.
pub fn tick_sect_commander(world: &mut World) {
    if !world.resource::<SectState>().founded {
        return;
    }
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let last_day = world.resource::<SectCommanderState>().last_day;
    if cur_day <= last_day {
        return;
    }
    world.resource_mut::<SectCommanderState>().last_day = cur_day;

    // 1. Refresh gate applicants every 3 days if gate is open.
    let world_seed = world.get_resource::<crate::rng::WorldSeed>().map_or(0, |s| s.0);
    let gate_locked = world.resource::<SectCommanderState>().gate_locked;
    if !gate_locked && (cur_day.is_multiple_of(3) || world.resource::<SectCommanderState>().gate_applicants.is_empty()) {
        let mut sc = world.resource_mut::<SectCommanderState>();
        while sc.gate_applicants.len() < 3 {
            let slot = sc.gate_applicants.len();
            sc.next_id = sc.next_id.wrapping_add(1);
            let nid = sc.next_id;
            sc.gate_applicants.push(make_applicant(nid, cur_day, slot, world_seed));
        }
    }

    // 2. Complete returning Overworld expedition squads.
    let mut completed_stones = 0i32;
    let mut completed_herbs = 0i32;
    let mut completed_msgs = Vec::new();
    {
        let mut sc = world.resource_mut::<SectCommanderState>();
        for ex in &mut sc.expeditions {
            if !ex.completed && cur_day >= ex.return_day {
                ex.completed = true;
                completed_stones += ex.loot_stones;
                completed_herbs += ex.loot_herbs;
                ex.report = format!(
                    "Squad returned safely from {} (+{} stones, +{} herbs).",
                    ex.target_name, ex.loot_stones, ex.loot_herbs
                );
                completed_msgs.push(ex.report.clone());
            }
        }
    }
    if !completed_msgs.is_empty() {
        {
            let mut st = world.resource_mut::<SectState>();
            st.spirit_stones += completed_stones;
            st.herb_stock += completed_herbs;
            st.prestige += 5 * completed_msgs.len() as i32;
        }
        if completed_herbs > 0
            && let Some(te) = find_sect_treasury_entity(world)
            && world.get::<Inventory>(te).is_some_and(|i| i.items.len() < 40)
            && world.resource::<crate::content::ContentRegistry>().items.contains_key("blood_ginseng")
        {
            for _ in 0..completed_herbs.min(3) {
                if let Some(ie) = crate::items::spawn_standard_item(world, "blood_ginseng")
                    && let Some(mut inv) = world.get_mut::<Inventory>(te)
                {
                    inv.items.push(ie);
                }
            }
        }
        for m in completed_msgs {
            push_log(world, m);
        }
    }

    // 3. Update disciple moods from stipend & pill stocks; spawn drama every 5 days.
    let stipend = world.resource::<SectCommanderState>().stipend_level;
    let has_pills = world.resource::<SectState>().pill_stock > 0 || treasury_has_healing_pill(world);
    let disciples: Vec<(u64, String)> = world
        .iter_entities()
        .filter(|e| !e.contains::<Dead>() && e.contains::<ColonistAi>())
        .filter_map(|e| {
            let sid = e.get::<StableId>()?.0;
            let nm = e.get::<DisplayName>().map_or_else(|| "Disciple".to_string(), |d| d.0.clone());
            Some((sid, nm))
        })
        .collect();
    {
        let mut sc = world.resource_mut::<SectCommanderState>();
        let delta = match stipend {
            0 => -2,
            2 => 3,
            _ => 1,
        } + if has_pills { 1 } else { 0 };
        for (sid, _) in &disciples {
            let m = sc.disciple_moods.entry(*sid).or_insert(72);
            *m = (*m + delta).clamp(15, 100);
        }
        if cur_day >= 5 && cur_day.is_multiple_of(5) && sc.drama_events.len() < 3 && let Some((dsid, dname)) = disciples.first() {
            sc.next_id = sc.next_id.wrapping_add(1);
            let eid = sc.next_id;
            let kind = match (cur_day / 5) % 3 {
                0 => "Bottleneck Petition",
                1 => "Spirit-Vein Dispute",
                _ => "Elder Council Motion",
            };
            sc.drama_events.push(DiscipleDramaEvent {
                id: eid,
                disciple_sid: *dsid,
                disciple_name: dname.clone(),
                kind: kind.to_string(),
                summary: format!("{dname} raises a {kind}: request 1 pill or 12 stones to stabilize cultivation."),
                choices: vec![
                    "Grant Request (+Mood, +Loyalty)".to_string(),
                    "Deny Firmly (-Mood, Save Resources)".to_string(),
                ],
            });
        }
    }

    // Surface any pending enemy siege threat on player_sect as a Commander drama event.
    let siege_alert = world
        .get_resource_mut::<crate::world_sim::WorldState>()
        .and_then(|mut ws| ws.pending_sect_siege.take());
    if let Some((att_name, _sday)) = siege_alert {
        let mut sc = world.resource_mut::<SectCommanderState>();
        sc.next_id = sc.next_id.wrapping_add(1);
        let eid = sc.next_id;
        sc.drama_events.push(DiscipleDramaEvent {
            id: eid,
            disciple_sid: 0,
            disciple_name: att_name.clone(),
            kind: "Mountain-Gate Siege Warning".to_string(),
            summary: format!("{att_name} vanguard banners probe your Mountain-Gate Arrays! Rally disciples or reinforce defenses."),
            choices: vec![
                "Mobilize Ward Arrays (+Loyalty, -Resources)".to_string(),
                "Hold Gates Silently (Save Resources)".to_string(),
            ],
        });
        push_log(world, format!("[Siege Alert] {att_name} probes your Mountain-Gate Arrays!"));
    }

    // Yearly festival morale & recruitment boost inside founded sects.
    if let Some(fest) = crate::festivals::active_festival(world) {
        let last_f = world.resource::<SectCommanderState>().last_festival_day;
        if cur_day > last_f.saturating_add(2) {
            let mut sc = world.resource_mut::<SectCommanderState>();
            sc.last_festival_day = cur_day;
            for (sid, _) in &disciples {
                let m = sc.disciple_moods.entry(*sid).or_insert(72);
                *m = (*m + 8).clamp(15, 100);
            }
            if sc.gate_applicants.len() < 4 {
                sc.next_id = sc.next_id.wrapping_add(1);
                let nid = sc.next_id;
                sc.gate_applicants.push(make_applicant(nid, cur_day, 3, world_seed));
            }
            push_log(
                world,
                format!(
                    "Festival spirits lift the sect during {} (+8 disciple mood)!",
                    fest.label()
                ),
            );
        }
    }

    tick_sect_spies(world, cur_day);
    let _ = crate::proc_events::maybe_trigger_proc_event(
        world,
        crate::proc_events::EventTriggerContext::SectColony,
    );
}

/// Phase 23: Undercover rival spies either pull slapstick sabotage or undergo a tearful Cozy-Sect Defection!
pub fn tick_sect_spies(world: &mut World, cur_day: u32) {
    let spies: Vec<u64> = world
        .resource::<SectCommanderState>()
        .undercover_spy_sids
        .iter()
        .copied()
        .collect();
    if spies.is_empty() {
        return;
    }
    let koi_harmony = world
        .get_resource::<crate::furniture::HomesteadState>()
        .map_or(0, |h| h.koi_harmony);
    let stipend = world.resource::<SectCommanderState>().stipend_level;
    for dsid in spies {
        let info = world.iter_entities().find_map(|er| {
            if er.get::<Dead>().is_some() || !er.get::<StableId>().is_some_and(|s| s.0 == dsid) {
                return None;
            }
            let pos = er.get::<GridPos>().copied().unwrap_or(GridPos::new(1, 1));
            let nm = er.get::<DisplayName>().map_or_else(|| "Disciple".to_string(), |d| d.0.clone());
            Some((er.id(), pos, nm))
        });
        let Some((ent, spos, name)) = info else {
            continue;
        };
        let mood = world
            .resource::<SectCommanderState>()
            .disciple_moods
            .get(&dsid)
            .copied()
            .unwrap_or(72);
        let mentored = world
            .resource::<SectCommanderState>()
            .mentor_pairs
            .contains_key(&dsid);
        let good_room = matches!(
            crate::dongfu::evaluate_feng_shui(world, spos).grade,
            crate::dongfu::FengShuiGrade::AuspiciousAbode | crate::dongfu::FengShuiGrade::SupremeGrottoHeaven
        );
        if stipend >= 2 && mentored && (mood >= 85 || koi_harmony >= 10 || good_room) {
            {
                let mut sc = world.resource_mut::<SectCommanderState>();
                sc.undercover_spy_sids.remove(&dsid);
                sc.converted_spy_sids.insert(dsid);
                let note = format!(
                    "Tearful Cozy-Sect Defection! {name} confesses they were a rival spy, burns their secret orders, and mails their old patriarch a fake map to a Sundering Anomaly!"
                );
                sc.spy_sabotage_log.push(note.clone());
                push_log(world, note);
            }
            if let Some(mut ai) = world.get_mut::<ColonistAi>(ent) {
                ai.loyalty = 95;
            }
            world.resource_mut::<SectState>().prestige += 10;
            continue;
        }
        let note = match cur_day % 3 {
            0 => {
                crate::surfaces::place_surface(world, spos, crate::surfaces::SurfaceKind::PoisonMist, Some(4));
                let mut st = world.resource_mut::<SectState>();
                if st.herb_stock > 0 {
                    st.herb_stock -= 1;
                }
                "Slapstick Sabotage: Someone swapped pill-hall herbs for laxative weeds (Suspicious Bowel-Cleansing Pills leave trailing miasma)!".to_string()
            }
            1 => {
                let mut sc = world.resource_mut::<SectCommanderState>();
                for m in sc.disciple_moods.values_mut() {
                    *m = (*m - 4).max(15);
                }
                "Slapstick Sabotage: Someone shoved an incense altar right beside a wine vat for maximum Feng Shui clash!".to_string()
            }
            _ => {
                let mut sc = world.resource_mut::<SectCommanderState>();
                if let Some(ex) = sc.expeditions.iter_mut().find(|e| !e.completed && e.loot_stones > 3) {
                    ex.loot_stones -= 3;
                }
                "Slapstick Sabotage: A suspiciously neat carrier pigeon leaked your sect expedition route!".to_string()
            }
        };
        world.resource_mut::<SectCommanderState>().spy_sabotage_log.push(note.clone());
        push_log(world, note);
    }
}

impl Simulation {
    pub fn sect_commander(&self) -> &SectCommanderState {
        self.world().resource::<SectCommanderState>()
    }

    pub fn sect_commander_action(&mut self, act: &str, arg1: i64, arg2: &str) -> Result<String, String> {
        self.sect_commander_action_inner(act, arg1, arg2, true)
    }

    pub(crate) fn sect_commander_action_inner(
        &mut self,
        act: &str,
        arg1: i64,
        arg2: &str,
        record: bool,
    ) -> Result<String, String> {
        if !self.sect_founded() && act != "return_commander" {
            let _ = self.found_sect(None)?;
        }
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SECT_COMMANDER_ACTION);
        let msg = match act {
            "embody" => return self.embody_sect_member_inner(arg1.max(0) as u64, record),
            "return_commander" => return self.return_to_sect_commander(),
            "set_job" => {
                let job = match arg2.trim().to_ascii_lowercase().as_str() {
                    "farm" | "farm_herbs" => SectJob::FarmHerbs,
                    "refine" | "refine_pills" => SectJob::RefinePills,
                    "forge" | "forge_gear" => SectJob::ForgeGear,
                    "talisman" | "paint_talismans" => SectJob::PaintTalismans,
                    "array" | "maintain_formation" => SectJob::MaintainFormation,
                    "guard" => SectJob::Guard,
                    "teach" => SectJob::Teach,
                    _ => SectJob::Cultivate,
                };
                self.assign_disciple_job(arg1.max(0) as u64, job)?
            }
            "promote" => {
                let dsid = arg1.max(0) as u64;
                let ent = self
                    .world()
                    .iter_entities()
                    .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == dsid) && e.contains::<ColonistAi>())
                    .map(|e| e.id())
                    .ok_or("Disciple not found.")?;
                let cur_rank = self.world().get::<ColonistAi>(ent).ok_or("Disciple not found.")?.rank;
                let next_rank = match cur_rank {
                    SectRank::Sweeper => SectRank::OuterDisciple,
                    SectRank::OuterDisciple => SectRank::InnerDisciple,
                    SectRank::InnerDisciple => SectRank::CoreDisciple,
                    SectRank::CoreDisciple => SectRank::Elder,
                    SectRank::Elder => SectRank::YoungSectMaster,
                    SectRank::YoungSectMaster | SectRank::Patriarch => SectRank::Patriarch,
                };
                if let Some(mut ca) = self.world_mut().get_mut::<ColonistAi>(ent) {
                    ca.rank = next_rank;
                }
                self.world_mut().resource_mut::<SectCommanderState>().disciple_moods.entry(dsid).and_modify(|m| *m = (*m + 10).min(100)).or_insert(85);
                format!("Promoted disciple to {}!", next_rank.label())
            }
            "pair_mentor" => {
                let app_sid = arg1.max(0) as u64;
                let master_sid = arg2.parse::<u64>().unwrap_or(0);
                self.world_mut().resource_mut::<SectCommanderState>().mentor_pairs.insert(app_sid, master_sid);
                "Paired master and apprentice in the Sect Registry.".to_string()
            }
            "refresh_gate" => {
                let world_seed = self.world().get_resource::<crate::rng::WorldSeed>().map_or(0, |s| s.0);
                let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                sc.gate_applicants.clear();
                for slot in 0..3 {
                    sc.next_id = sc.next_id.wrapping_add(1);
                    let nid = sc.next_id;
                    sc.gate_applicants.push(make_applicant(nid, cur_day, slot, world_seed));
                }
                "Called fresh applicants up to the Mountain Gate.".to_string()
            }
            "inspect_applicant" => {
                let aid = arg1.max(0) as u64;
                let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                let app = sc.gate_applicants.iter_mut().find(|a| a.id == aid).ok_or("Applicant not found.")?;
                app.spy_revealed = true;
                if app.is_rival_spy {
                    format!("WARNING: {} is a planted RIVAL SPY disguised as a recruit!", app.name)
                } else {
                    format!("{} passes divine-sense inspection (clean background).", app.name)
                }
            }
            "recruit_applicant" => {
                let aid = arg1.max(0) as u64;
                let app = {
                    let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                    let idx = sc.gate_applicants.iter().position(|a| a.id == aid).ok_or("Applicant not found.")?;
                    sc.gate_applicants.remove(idx)
                };
                let anchor = self
                    .patriarch_entity()
                    .and_then(|p| self.world().get::<GridPos>(p).copied())
                    .or_else(|| self.player_pos())
                    .unwrap_or(GridPos::new(4, 4));
                let spot = self.nearest_free_cell_except(anchor, &[]).unwrap_or(anchor);
                let fac = self.world().resource::<SectState>().faction.clone();
                let d = self.spawn_creature("sect_disciple", spot, false).map_err(|e| format!("{e}"))?;
                let dsid = self.world().get::<StableId>(d).map(|s| s.0).unwrap_or(0);
                self.world_mut().entity_mut(d).remove::<NeutralAi>().insert((
                    Faction(fac),
                    DisplayName(app.name.clone()),
                    ColonistAi {
                        job: SectJob::Cultivate,
                        rank: if app.talent_score >= 82 { SectRank::InnerDisciple } else { SectRank::OuterDisciple },
                        loyalty: if app.is_rival_spy { 30 } else { 78 },
                    },
                ));
                if app.is_rival_spy {
                    let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                    sc.inner_demon_risk.insert(dsid, 45);
                    sc.undercover_spy_sids.insert(dsid);
                }
                format!("Recruited {} into your sect!", app.name)
            }
            "reject_applicant" => {
                let aid = arg1.max(0) as u64;
                let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                let idx = sc.gate_applicants.iter().position(|a| a.id == aid).ok_or("Applicant not found.")?;
                let app = sc.gate_applicants.remove(idx);
                if app.is_rival_spy {
                    format!("Dismissed {} (thwarted a rival spy!).", app.name)
                } else {
                    format!("Turned {} away from the Mountain Gate.", app.name)
                }
            }
            "launch_expedition" => {
                let (m_name, kind, days, stones, herbs) = match arg1 {
                    1 => ("Wild Spirit-Herb Valley", "Herb Harvest", 3u32, 8, 18),
                    2 => ("Black-Wind Outpost", "Bandit Sweep", 4u32, 32, 4),
                    _ => ("Jade-Vein Quarry", "Spirit-Vein Mining", 3u32, 24, 6),
                };
                let squad: Vec<(u64, String)> = self
                    .world()
                    .iter_entities()
                    .filter(|e| !e.contains::<Dead>() && e.contains::<ColonistAi>())
                    .filter_map(|e| {
                        let s = e.get::<StableId>()?.0;
                        let n = e.get::<DisplayName>().map_or_else(|| "Disciple".to_string(), |d| d.0.clone());
                        Some((s, n))
                    })
                    .take(3)
                    .collect();
                if squad.is_empty() {
                    return Err("Recruit at least one disciple before launching an expedition.".to_string());
                }
                let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                sc.next_id = sc.next_id.wrapping_add(1);
                let eid = sc.next_id;
                let tname = if arg2.is_empty() { m_name } else { arg2 };
                sc.expeditions.push(SectExpedition {
                    id: eid,
                    target_name: tname.to_string(),
                    target_xy: (20 + (eid as i32 * 7) % 60, 15 + (eid as i32 * 5) % 40),
                    mission_kind: kind.to_string(),
                    member_sids: squad.iter().map(|(s, _)| *s).collect(),
                    member_names: squad.iter().map(|(_, n)| n.clone()).collect(),
                    launch_day: cur_day,
                    return_day: cur_day + days,
                    completed: false,
                    report: format!("En route (returns Day {}).", cur_day + days),
                    loot_stones: stones,
                    loot_herbs: herbs,
                });
                format!("Dispatched {} disciple(s) to {} (returns Day {}).", squad.len(), tname, cur_day + days)
            }
            "set_doctrine" => {
                let d = SectLawDoctrine::from_id(arg2);
                self.world_mut().resource_mut::<SectCommanderState>().doctrine = d;
                if let Some(mut pol) = self.world_mut().get_resource_mut::<crate::sect_politics::SectPoliticsState>() {
                    pol.doctrine = match d {
                        SectLawDoctrine::Righteous => crate::sect_politics::SectDoctrine::OrthodoxRighteous,
                        SectLawDoctrine::Pragmatic => crate::sect_politics::SectDoctrine::SecludedScholarly,
                        SectLawDoctrine::Demonic => crate::sect_politics::SectDoctrine::RuthlessDemonic,
                    };
                }
                format!("Sect Law Doctrine set to {}.", d.label())
            }
            "set_stipend" => {
                let lv = arg1.clamp(0, 2) as u8;
                self.world_mut().resource_mut::<SectCommanderState>().stipend_level = lv;
                format!("Disciple stipend level set to {}.", ["Austere", "Standard", "Generous"][lv as usize])
            }
            "toggle_gate_lock" => {
                let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                sc.gate_locked = !sc.gate_locked;
                if sc.gate_locked {
                    "Mountain Gate SEALED: no outside applicants allowed.".to_string()
                } else {
                    "Mountain Gate OPENED: wandering disciples may apply.".to_string()
                }
            }
            "set_peak_spec" => {
                let role = if arg2.is_empty() { "Sword Peak" } else { arg2 };
                let xy = self.world_state().player_overworld_pos();
                let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                if let Some(ex) = sc.peak_specs.iter_mut().find(|p| p.district_xy == xy) {
                    ex.peak_role = role.to_string();
                } else {
                    sc.peak_specs.push(PeakSpecialization { district_xy: xy, peak_role: role.to_string() });
                }
                format!("Designated sector [{},{}] as {role}.", xy.0, xy.1)
            }
            "resolve_drama" => {
                let eid = arg1.max(0) as u64;
                let choice = arg2.parse::<u8>().unwrap_or(0);
                let ev = {
                    let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                    let idx = sc.drama_events.iter().position(|e| e.id == eid).ok_or("Drama event not found.")?;
                    sc.drama_events.remove(idx)
                };
                if choice == 0 {
                    let used_stock = {
                        let mut st = self.world_mut().resource_mut::<SectState>();
                        if st.pill_stock > 0 {
                            st.pill_stock -= 1;
                            true
                        } else {
                            false
                        }
                    };
                    let used_note = if used_stock {
                        ""
                    } else if take_healing_pill_from_treasury(self.world_mut()) {
                        " [from Sect Treasury Coffer]"
                    } else {
                        let mut st = self.world_mut().resource_mut::<SectState>();
                        st.spirit_stones = (st.spirit_stones - 12).max(0);
                        ""
                    };
                    self.world_mut().resource_mut::<SectCommanderState>().disciple_moods.entry(ev.disciple_sid).and_modify(|m| *m = (*m + 14).min(100)).or_insert(88);
                    format!("Granted {}'s {} (+14 Mood){used_note}.", ev.disciple_name, ev.kind)
                } else {
                    self.world_mut().resource_mut::<SectCommanderState>().disciple_moods.entry(ev.disciple_sid).and_modify(|m| *m = (*m - 10).max(10)).or_insert(55);
                    format!("Denied {}'s {} (-10 Mood, treasury preserved).", ev.disciple_name, ev.kind)
                }
            }
            "trigger_drama_sample" => {
                let first = self
                    .world()
                    .iter_entities()
                    .find(|e| !e.contains::<Dead>() && e.contains::<ColonistAi>())
                    .and_then(|e| Some((e.get::<StableId>()?.0, e.get::<DisplayName>()?.0.clone())))
                    .ok_or("No sect disciple available.")?;
                let mut sc = self.world_mut().resource_mut::<SectCommanderState>();
                sc.next_id = sc.next_id.wrapping_add(1);
                let eid = sc.next_id;
                sc.drama_events.push(DiscipleDramaEvent {
                    id: eid,
                    disciple_sid: first.0,
                    disciple_name: first.1.clone(),
                    kind: "Bottleneck Petition".to_string(),
                    summary: format!("{} asks for 1 pill or 12 stones to overcome an inner bottleneck.", first.1),
                    choices: vec![
                        "Grant Request (+Mood, +Loyalty)".to_string(),
                        "Deny Firmly (-Mood, Save Resources)".to_string(),
                    ],
                });
                format!("{} submitted a bottleneck petition.", first.1)
            }
            "audit_spies" => {
                tick_sect_spies(self.world_mut(), cur_day);
                let sc = self.world().resource::<SectCommanderState>();
                format!(
                    "Sect Spy Registry checked ({} active undercover, {} cozy-converted).",
                    sc.undercover_spy_sids.len(),
                    sc.converted_spy_sids.len()
                )
            }
            _ => return Err(format!("Unknown sect commander action: {act}")),
        };
        if record {
            self.push_replay(ReplayCommand::SectCommanderAct {
                act: act.to_string(),
                arg1,
                arg2: arg2.to_string(),
            });
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
