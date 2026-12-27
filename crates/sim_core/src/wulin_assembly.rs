//! Phase 5 (v0.5.30): Grand Wulin Dahui (Peak Assembly & Huashan Lunjian).
//!
//! Three-phase summit hosted on a mist-ringed Cloud-Terrace Sacred Peak:
//! 1. Mountain-Foot Banquet (spot poison plots, toast elders, expose Weijunzi hypocrites)
//! 2. Dao Debate (Lun Dao) & Cloud-Terrace Peak Duels
//! 3. Crowning the Five Greats of the Realm & claiming the Supreme Nine-Yin True Scripture

use crate::components::*;
use crate::grid::{GridPos, Tile, TileMap};
use crate::save::ReplayCommand;
use crate::scene_popups::{ScenePopupData, ScenePopupQueue, VfxEvent};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, push_log};
use crate::titles_epithets::{EarnedTitles, OfficialTitleEntry};
use crate::world_sim::{SiteSnapshot, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FiveGreatsTitle {
    EasternSwordSovereign,
    WesternVenomSage,
    SouthernSovereignMonk,
    NorthernBeggarSaint,
    CentralDivineDaoist,
}

impl FiveGreatsTitle {
    pub const ALL: [Self; 5] = [
        Self::EasternSwordSovereign,
        Self::WesternVenomSage,
        Self::SouthernSovereignMonk,
        Self::NorthernBeggarSaint,
        Self::CentralDivineDaoist,
    ];

    pub fn from_idx(i: u8) -> Self {
        match i {
            1 => Self::WesternVenomSage,
            2 => Self::SouthernSovereignMonk,
            3 => Self::NorthernBeggarSaint,
            4 => Self::CentralDivineDaoist,
            _ => Self::EasternSwordSovereign,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::EasternSwordSovereign => "eastern_sword_sovereign",
            Self::WesternVenomSage => "western_venom_sage",
            Self::SouthernSovereignMonk => "southern_sovereign_monk",
            Self::NorthernBeggarSaint => "northern_beggar_saint",
            Self::CentralDivineDaoist => "central_divine_daoist",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::EasternSwordSovereign => "Eastern Sword Sovereign",
            Self::WesternVenomSage => "Western Venom Sage",
            Self::SouthernSovereignMonk => "Southern Sovereign Monk",
            Self::NorthernBeggarSaint => "Northern Beggar Saint",
            Self::CentralDivineDaoist => "Central Divine Daoist",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WulinBanquetAction {
    SpotPoisonPlot,
    ToastElders,
    ExposeHypocriteGuest,
}

#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WulinAssemblyState {
    pub active_on_peak: bool,
    pub peak_phase: u8,
    pub banquet_done: bool,
    pub poison_plot_spotted: bool,
    pub hypocrite_exposed_at_banquet: bool,
    pub debate_score: i32,
    pub debate_done: bool,
    pub duel_won: bool,
    pub assemblies_won: u32,
    pub next_assembly_day: u32,
    pub five_greats: BTreeMap<String, String>,
    pub pursuit_ambush_armed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_return: Option<(GridPos, SiteSnapshot)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summit_rival_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summit_nemesis_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summit_feud_id: Option<u64>,
}

impl Default for WulinAssemblyState {
    fn default() -> Self {
        Self {
            active_on_peak: false,
            peak_phase: 0,
            banquet_done: false,
            poison_plot_spotted: false,
            hypocrite_exposed_at_banquet: false,
            debate_score: 0,
            debate_done: false,
            duel_won: false,
            assemblies_won: 0,
            next_assembly_day: 360,
            five_greats: BTreeMap::new(),
            pursuit_ambush_armed: false,
            peak_return: None,
            summit_rival_name: None,
            summit_nemesis_id: None,
            summit_feud_id: None,
        }
    }
}

fn current_day(world: &World) -> u32 {
    world
        .get_resource::<GameTime>()
        .map_or(1, |gt| (gt.ticks / TICKS_PER_DAY) as u32 + 1)
}

fn ensure_state(world: &mut World) {
    if world.get_resource::<WulinAssemblyState>().is_none() {
        world.insert_resource(WulinAssemblyState::default());
    }
}

impl Simulation {
    pub fn wulin_assembly(&self) -> &WulinAssemblyState {
        self.world().resource::<WulinAssemblyState>()
    }

    pub fn in_wulin_peak(&self) -> bool {
        self.world()
            .get_resource::<WulinAssemblyState>()
            .is_some_and(|w| w.active_on_peak)
    }

    /// Ascend to the mist-ringed `34x22` Cloud-Terrace Sacred Peak for the Grand Wulin Dahui.
    pub fn enter_wulin_assembly(&mut self, record: bool) -> Result<String, String> {
        if self.is_sect_mode() {
            return Err("Return to embodied control before ascending the Sacred Peak.".to_string());
        }
        if self.in_wulin_peak() {
            return Err("You are already standing atop the Cloud-Terrace Sacred Peak.".to_string());
        }
        if self.in_overworld_map() {
            return Err("Enter a local settlement before taking the summons to the Sacred Peak.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let return_pos = self.player_pos().unwrap_or(GridPos::new(10, 10));

        let (travellers, snap) = self.capture_and_despawn_non_travellers(player);
        let entry_pos = GridPos::new(17, 17);

        let mut map = TileMap::new(34, 22, Tile::Wall);
        for y in 2..20 {
            for x in 3..31 {
                let is_ring = y <= 3 || y >= 18 || x <= 4 || x >= 29;
                if is_ring {
                    let t = if (x + y) % 5 == 0 {
                        Tile::LotusPond
                    } else if (x + y) % 2 == 0 {
                        Tile::BambooGrove
                    } else {
                        Tile::Wall
                    };
                    map.set(GridPos::new(x, y), t);
                } else {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
        }
        // Central stone stair runner & cleared entry path.
        for y in 5..19 {
            map.set(GridPos::new(17, y), Tile::Floor);
            map.set(GridPos::new(16, y), Tile::Floor);
            map.set(GridPos::new(18, y), Tile::Floor);
        }

        {
            let w = self.world_mut();
            ensure_state(w);
            w.insert_resource(ActiveBiome("azure_cloud_sect".to_string()));
            w.insert_resource(ZoneName("Cloud-Terrace Sacred Peak (Wulin Dahui)".to_string()));
            w.insert_resource(map.clone());
            w.insert_resource(SurfaceMap::default());
            w.resource_mut::<PlayerVision>().explored = crate::fov::TileSet::for_map(&map);
            for &te in &travellers {
                if (w.get::<DirectPlayerControl>(te).is_some() || w.get::<Companion>(te).is_some())
                    && let Some(mut gp) = w.get_mut::<GridPos>(te)
                {
                    *gp = entry_pos;
                }
            }
            let mut st = w.resource_mut::<WulinAssemblyState>();
            st.active_on_peak = true;
            st.peak_phase = 1;
            st.banquet_done = false;
            st.poison_plot_spotted = false;
            st.hypocrite_exposed_at_banquet = false;
            st.debate_score = 0;
            st.debate_done = false;
            st.duel_won = false;
            st.peak_return = Some((return_pos, snap));
        }

        // Place summit props cleanly.
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "wulin_exit_arch", None, GridPos::new(17, 18), None, false, None);
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "wulin_banquet_table", Some("ironwood"), GridPos::new(11, 12), None, false, None);
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "wulin_debate_stele", Some("spirit_jade"), GridPos::new(17, 7), None, false, None);
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "weiqi_stone_board", Some("limestone"), GridPos::new(23, 12), None, false, None);
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "guqin_zither_stand", Some("ironwood"), GridPos::new(23, 8), None, false, None);
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(13, 6), None, false, None);
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(21, 6), None, false, None);
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(13, 15), None, false, None);
        let _ = crate::furniture::spawn_furniture(self.world_mut(), "street_lantern", None, GridPos::new(21, 15), None, false, None);

        // Pull in top active Nemesis or unresolved Blood Feud rival for the peak bracket.
        let top_nem = self
            .world()
            .get_resource::<crate::nemesis::NemesisBoard>()
            .and_then(|nb| nb.ranked().into_iter().find(|n| n.is_active()).map(|n| (n.id, n.name.clone())));
        let top_feud = self
            .world()
            .get_resource::<crate::jianghu_code::JianghuCodeState>()
            .and_then(|jc| jc.blood_feuds.iter().find(|f| !f.resolved).map(|f| (f.id, f.avenger_name.clone())));
        let (challenger_name, nem_id, feud_id) = match (top_nem, top_feud) {
            (Some((nid, nname)), Some((fid, _))) => (nname, Some(nid), Some(fid)),
            (Some((nid, nname)), None) => (nname, Some(nid), None),
            (None, Some((fid, fname))) => (fname, None, Some(fid)),
            (None, None) => ("Tianji Prodigy Luo Han".to_string(), None, None),
        };
        {
            let mut st = self.world_mut().resource_mut::<WulinAssemblyState>();
            st.summit_rival_name = Some(challenger_name.clone());
            st.summit_nemesis_id = nem_id;
            st.summit_feud_id = feud_id;
        }
        // Populate live sect leader, rival challenger, and banquet guest.
        if let Ok(elder) = self.spawn_creature("sect_elder", GridPos::new(11, 10), false) {
            self.world_mut().entity_mut(elder).insert((DisplayName("Patriarch Qingxuan".to_string()), ProperName));
        }
        if let Ok(prodigy) = self.spawn_creature("sect_disciple", GridPos::new(19, 8), false) {
            self.world_mut().entity_mut(prodigy).insert((DisplayName(challenger_name.clone()), ProperName));
        }
        if let Ok(guest) = self.spawn_creature("merchant", GridPos::new(12, 13), false) {
            self.world_mut().entity_mut(guest).insert((DisplayName("Smiling Scholar Wei".to_string()), ProperName));
        }
        if nem_id.is_some() || feud_id.is_some() {
            push_log(
                self.world_mut(),
                format!("Your sworn rival {challenger_name} awaits atop the Cloud Terrace!"),
            );
        }

        self.world_mut().resource_mut::<ScenePopupQueue>().push_vfx(VfxEvent::CellBurst {
            cx: entry_pos.x,
            cy: entry_pos.y,
            cells: vec![(entry_pos.x, entry_pos.y)],
            motif: "festival_lantern_chime".to_string(),
            color_slot: 29,
            shockwave: true,
        });
        if record {
            self.push_replay(ReplayCommand::EnterWulinAssembly);
        }
        self.refresh_vision();
        let msg = "Clouds part as you ascend the Cloud-Terrace Sacred Peak for the Grand Wulin Dahui!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Descend back to the Jianghu scene saved before ascending the Sacred Peak.
    pub fn exit_wulin_assembly(&mut self, record: bool) -> Result<String, String> {
        let Some((return_pos, snap)) = self
            .world_mut()
            .get_resource_mut::<WulinAssemblyState>()
            .and_then(|mut st| {
                st.active_on_peak = false;
                st.peak_return.take()
            })
        else {
            return Err("You are not currently atop the Sacred Peak.".to_string());
        };
        let player = self.player().ok_or("No active protagonist.")?;
        let (travellers, _peak_snap) = self.capture_and_despawn_non_travellers(player);
        self.restore_site_snapshot(snap, &travellers, return_pos);
        crate::poi_directory::reset_floor_directory(self.world_mut());

        let pursuit = self.wulin_assembly().pursuit_ambush_armed;
        let msg = if pursuit {
            let day = current_day(self.world());
            let pname = self
                .world()
                .get::<DisplayName>(player)
                .map(|d| d.0.clone())
                .unwrap_or_else(|| "The Champion".to_string());
            self.world_mut().resource_mut::<WorldState>().push_chronicle(
                day,
                "Pursuit",
                format!("Rival sects stir down the mountain road, hunting {pname} for the Supreme Nine-Yin True Scripture!"),
            );
            "You descend through parting mist as sharp eyes watch the road below, coveting your Supreme Manual!".to_string()
        } else {
            "You descend the stone steps from the Cloud-Terrace Sacred Peak back to the Jianghu.".to_string()
        };
        if record {
            self.push_replay(ReplayCommand::ExitWulinAssembly);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 1 of the summit: Mountain-Foot Banquet intrigue.
    pub fn wulin_banquet_action(&mut self, act: WulinBanquetAction, record: bool) -> Result<String, String> {
        if !self.in_wulin_peak() {
            return Err("Ascend to the Cloud-Terrace Sacred Peak first.".to_string());
        }
        let ppos = self.player_pos().unwrap_or_default();
        let msg = {
            let world = self.world_mut();
            ensure_state(world);
            let mut st = world.resource_mut::<WulinAssemblyState>();
            st.banquet_done = true;
            st.peak_phase = st.peak_phase.max(2);
            match act {
                WulinBanquetAction::SpotPoisonPlot => {
                    st.poison_plot_spotted = true;
                    crate::jianghu_code::add_face(world, 12);
                    crate::jianghu_code::add_public_renown(world, 10);
                    world.resource_mut::<ScenePopupQueue>().push_floating(ppos, "POISON PLOT FOILED!", "status");
                    "You catch the silver needle turning black in the banquet wine! Poison plot foiled (+12 Face, +10 Public Renown).".to_string()
                }
                WulinBanquetAction::ToastElders => {
                    crate::social::add_reputation(world, "azure_cloud_sect", 10);
                    crate::social::add_reputation(world, "willow_ford", 10);
                    crate::jianghu_code::add_face(world, 6);
                    world.resource_mut::<ScenePopupQueue>().push_floating(ppos, "ELDERS TOASTED!", "qi");
                    "You raise a measured cup to the assembled patriarchs, strengthening alliances (+10 Sect/Town Rep, +6 Face).".to_string()
                }
                WulinBanquetAction::ExposeHypocriteGuest => {
                    st.hypocrite_exposed_at_banquet = true;
                    crate::jianghu_code::add_face(world, 14);
                    crate::jianghu_code::add_public_renown(world, 12);
                    let mut pq = world.resource_mut::<ScenePopupQueue>();
                    pq.push_vfx(VfxEvent::CellBurst {
                        cx: ppos.x,
                        cy: ppos.y,
                        cells: vec![(ppos.x, ppos.y)],
                        motif: "mask_shatter".to_string(),
                        color_slot: 25,
                        shockwave: true,
                    });
                    pq.push_floating(ppos, "WEIJUNZI EXPOSED!", "danger");
                    "Before the whole banquet you toss down forged ledgers, unmasking a scheming Weijunzi guest (+14 Face, +12 Public Renown)!".to_string()
                }
            }
        };
        if record {
            self.push_replay(ReplayCommand::WulinBanquetAct(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 2A of the summit: Philosophical Dao Debate (*Lun Dao*).
    pub fn wulin_dao_debate(&mut self, record: bool) -> Result<String, String> {
        if !self.in_wulin_peak() {
            return Err("Ascend to the Cloud-Terrace Sacred Peak first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let dao_sum: i32 = self
            .world()
            .get::<DaoMastery>(player)
            .map_or(0, |d| d.daos.values().map(|&v| v as i32).sum());
        let stage_bonus = self
            .world()
            .get::<Cultivation>(player)
            .map_or(0, |c| (c.stage as i32 + 1) * 10);
        let score = (40 + dao_sum + stage_bonus).min(240);

        {
            let world = self.world_mut();
            ensure_state(world);
            if world.get::<DaoMastery>(player).is_none() {
                world.entity_mut(player).insert(DaoMastery::default());
            }
            if let Some(mut dm) = world.get_mut::<DaoMastery>(player) {
                *dm.daos.entry("sword".to_string()).or_insert(0) += 15;
            }
            crate::skills::grant_inspiration(world, player, 80);
            let mut st = world.resource_mut::<WulinAssemblyState>();
            st.debate_score = st.debate_score.max(score);
            st.debate_done = true;
            st.peak_phase = st.peak_phase.max(3);
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "guqin_moonlight_chord".to_string(),
                color_slot: 30,
                shockwave: false,
            });
            pq.push_floating(ppos, "LUN DAO VICTORY!", "qi");
        }
        if record {
            self.push_replay(ReplayCommand::WulinDaoDebate);
        }
        let msg = format!(
            "Your Dao discourse silences the Cloud Terrace (Score {score}/240, +15 Sword Dao, +80 Inspiration)!"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 2B of the summit: Cloud-Terrace Peak Martial Duel.
    pub fn wulin_cloud_duel_bout(&mut self, record: bool) -> Result<String, String> {
        if !self.in_wulin_peak() {
            return Err("Ascend to the Cloud-Terrace Sacred Peak first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let rival_notes = {
            let world = self.world_mut();
            ensure_state(world);
            let (nem_id, feud_id, rname) = {
                let st = world.resource::<WulinAssemblyState>();
                (st.summit_nemesis_id, st.summit_feud_id, st.summit_rival_name.clone())
            };
            let mut extra_face = 0i32;
            let mut notes = Vec::new();
            if let Some(fid) = feud_id
                && let Some(mut jc) = world.get_resource_mut::<crate::jianghu_code::JianghuCodeState>()
            {
                let resolved_name = jc
                    .blood_feuds
                    .iter_mut()
                    .find(|f| f.id == fid && !f.resolved)
                    .map(|feud| {
                        feud.resolved = true;
                        feud.avenger_name.clone()
                    });
                if let Some(aname) = resolved_name {
                    jc.feuds_resolved = jc.feuds_resolved.saturating_add(1);
                    extra_face += 4;
                    notes.push(format!("Blood Feud with {aname} settled!"));
                }
            }
            if let Some(nid) = nem_id
                && let Some(mut nb) = world.get_resource_mut::<crate::nemesis::NemesisBoard>()
                && let Some(rec) = nb.get_mut(nid)
            {
                rec.times_fled = rec.times_fled.saturating_add(1);
                extra_face += 4;
                notes.push(format!("Humbled rival {}!", rname.unwrap_or_else(|| rec.name.clone())));
            }
            let sect_founded = if let Some(mut sect) = world.get_resource_mut::<crate::sect::SectState>()
                && sect.founded
            {
                sect.prestige += 15;
                true
            } else {
                false
            };
            if sect_founded {
                let disciple_sids: Vec<u64> = world
                    .iter_entities()
                    .filter(|e| !e.contains::<Dead>() && e.contains::<crate::sect::ColonistAi>())
                    .filter_map(|e| e.get::<StableId>().map(|s| s.0))
                    .collect();
                if let Some(mut sc) = world.get_resource_mut::<crate::sect_commander::SectCommanderState>() {
                    for sid in disciple_sids {
                        let m = sc.disciple_moods.entry(sid).or_insert(72);
                        *m = (*m + 5).clamp(15, 100);
                    }
                }
                notes.push("+15 Sect Prestige".to_string());
            }
            crate::jianghu_code::add_face(world, 12 + extra_face);
            crate::martial_arts::gain_weapon_intent(
                world,
                player,
                crate::martial_arts::WeaponIntentKind::Sword,
                10,
                "Cloud-Terrace Peak Duel victory",
            );
            let mut st = world.resource_mut::<WulinAssemblyState>();
            st.duel_won = true;
            st.peak_phase = st.peak_phase.max(3);
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "face_glance".to_string(),
                color_slot: 29,
                shockwave: true,
            });
            pq.push_floating(ppos, "PEAK CHAMPION!", "status");
            notes.join(" ")
        };
        if record {
            self.push_replay(ReplayCommand::WulinCloudDuel);
        }
        let suffix = if rival_notes.is_empty() { String::new() } else { format!(" {rival_notes}") };
        let msg = format!("Three crisp exchanges cleave the summit mist! You win the Cloud-Terrace Peak Duel (+12 Face, +10 Sword Intent)!{suffix}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 3 of the summit: Claim one of the Five Greats titles & the Supreme Nine-Yin True Scripture.
    pub fn wulin_claim_five_greats(&mut self, title: FiveGreatsTitle, record: bool) -> Result<String, String> {
        if !self.in_wulin_peak() {
            return Err("Ascend to the Cloud-Terrace Sacred Peak first.".to_string());
        }
        if !self.wulin_assembly().debate_done && !self.wulin_assembly().duel_won {
            return Err("Prevail in either the Dao Debate (Lun Dao) or Cloud-Terrace Peak Duel first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let pname = self
            .world()
            .get::<DisplayName>(player)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "The Wanderer".to_string());

        {
            let world = self.world_mut();
            ensure_state(world);
            let day = current_day(world);
            if world.get::<EarnedTitles>(player).is_none() {
                world.entity_mut(player).insert(EarnedTitles::default());
            }
            if let Some(mut et) = world.get_mut::<EarnedTitles>(player) {
                if !et.official_titles.iter().any(|t| t.id == title.id()) {
                    et.official_titles.push(OfficialTitleEntry {
                        id: title.id().to_string(),
                        label: title.label().to_string(),
                        source: "Grand Wulin Dahui Peak Assembly".to_string(),
                    });
                }
                et.active_official = Some(title.id().to_string());
            }
            if world
                .resource::<crate::content::ContentRegistry>()
                .items
                .contains_key("jiuyin_true_scripture_complete")
                && let Some(ie) = crate::items::spawn_standard_item(world, "jiuyin_true_scripture_complete")
                && let Some(mut inv) = world.get_mut::<Inventory>(player)
            {
                inv.items.push(ie);
            }
            crate::jianghu_code::add_face(world, 18);
            crate::jianghu_code::add_public_renown(world, 20);
            {
                let mut st = world.resource_mut::<WulinAssemblyState>();
                st.five_greats.insert(title.label().to_string(), pname.clone());
                st.assemblies_won = st.assemblies_won.saturating_add(1);
                st.next_assembly_day = day.saturating_add(360);
                st.pursuit_ambush_armed = true;
            }
            world.resource_mut::<WorldState>().push_chronicle(
                day,
                "Wulin Dahui",
                format!("{pname} claimed the title of {} and the Supreme Nine-Yin True Scripture!", title.label()),
            );
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "festival_lantern_chime".to_string(),
                color_slot: 29,
                shockwave: true,
            });
            pq.push_scene(ScenePopupData {
                kind: "wulin_five_greats".to_string(),
                icon: "scroll".to_string(),
                title: format!("Five Greats Crowned: {}", title.label()),
                subtitle: "Grand Wulin Dahui Peak Assembly".to_string(),
                flavor: "Ten thousand swords dip beneath the cloud sea as a new legend is etched into stone.".to_string(),
                lines: vec![
                    format!("Bestowed Title: {}", title.label()),
                    "Prize: Supreme Nine-Yin True Scripture".to_string(),
                    "Warning: Hungry masters wait along the mountain road below.".to_string(),
                ],
                badges: vec![
                    title.label().to_string(),
                    "+18 Face".to_string(),
                    "Supreme Manual".to_string(),
                ],
            });
        }
        if record {
            self.push_replay(ReplayCommand::WulinClaimFiveGreats(title));
        }
        let msg = format!(
            "Crowned {} at the Cloud-Terrace Peak! Claimed the Supreme Nine-Yin True Scripture (+18 Face, +20 Public Renown)!",
            title.label()
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
