//! Phase 5 (v0.5.30): Four Scholarly Arts (Qin, Qi, Shu, Hua), Hidden Sweeper Master (Saodi Seng),
//! Chuan Gong Qi Transmission & Player-Carved Inheritance Caves.

use crate::components::*;
use crate::save::ReplayCommand;
use crate::scene_popups::{ScenePopupData, ScenePopupQueue, VfxEvent};
use crate::sim::{Simulation, ZoneName};
use crate::skills::{SkillId, grant_inspiration, practice};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarvedPoem {
    pub id: u64,
    pub author: String,
    pub title: String,
    pub verse: String,
    pub site_name: String,
    pub day: u32,
    #[serde(default)]
    pub sword_intent_infused: bool,
    #[serde(default)]
    pub admirers: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChuanGongRecord {
    pub id: u64,
    pub master_name: String,
    pub recipient_name: String,
    pub day: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InheritanceCave {
    pub id: u64,
    pub founder_name: String,
    pub epitaph: String,
    pub site_name: String,
    pub art_name: String,
    pub relic_id: String,
    pub day_sealed: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_by: Option<String>,
    #[serde(default)]
    pub site_id: u16,
    #[serde(default)]
    pub overworld_xy: (i32, i32),
    #[serde(default)]
    pub vault_items: Vec<String>,
}

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LegacyArtsState {
    pub weiqi_matches_won: u32,
    pub guqin_duets_played: u32,
    pub sonic_sword_resonance_turns: u32,
    pub sweeper_epiphanies: u32,
    pub sweeper_met_sids: Vec<u64>,
    pub carved_poems: Vec<CarvedPoem>,
    pub chuan_gong_history: Vec<ChuanGongRecord>,
    pub inheritance_caves: Vec<InheritanceCave>,
    pub next_legacy_id: u64,
}

impl Default for LegacyArtsState {
    fn default() -> Self {
        Self {
            weiqi_matches_won: 0,
            guqin_duets_played: 0,
            sonic_sword_resonance_turns: 0,
            sweeper_epiphanies: 0,
            sweeper_met_sids: Vec::new(),
            carved_poems: Vec::new(),
            chuan_gong_history: Vec::new(),
            inheritance_caves: Vec::new(),
            next_legacy_id: 1,
        }
    }
}

fn current_day(world: &World) -> u32 {
    world
        .get_resource::<GameTime>()
        .map_or(1, |gt| (gt.ticks / TICKS_PER_DAY) as u32 + 1)
}

fn ensure_state(world: &mut World) {
    if world.get_resource::<LegacyArtsState>().is_none() {
        world.insert_resource(LegacyArtsState::default());
    }
}

fn find_living_by_sid(world: &World, sid: u64) -> Option<Entity> {
    world.iter_entities().find_map(|er| {
        (er.get::<StableId>().is_some_and(|s| s.0 == sid) && !er.contains::<Dead>()).then_some(er.id())
    })
}

impl Simulation {
    pub fn legacy_arts(&self) -> &LegacyArtsState {
        self.world().resource::<LegacyArtsState>()
    }

    /// Play a quick life-and-death Weiqi (Go) match to untangle a cultivation bottleneck.
    pub fn play_weiqi_match(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        {
            let world = self.world_mut();
            ensure_state(world);
            if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                c.progress = c.progress.saturating_add(35);
                c.heart_demon = c.heart_demon.saturating_sub(15);
            }
            if world.get::<DaoMastery>(player).is_none() {
                world.entity_mut(player).insert(DaoMastery::default());
            }
            if let Some(mut dm) = world.get_mut::<DaoMastery>(player) {
                *dm.daos.entry("sword".to_string()).or_insert(0) += 10;
            }
            practice(world, player, SkillId::ArrayComprehension, 6);
            world.resource_mut::<LegacyArtsState>().weiqi_matches_won += 1;
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "weiqi_stone_clack".to_string(),
                color_slot: 31,
                shockwave: false,
            });
            pq.push_floating(ppos, "WEIQI CLARITY!", "qi");
        }
        if record {
            self.push_replay(ReplayCommand::PlayWeiqiMatch);
        }
        let msg = "Black and white jade stones snap into a ko fight! A mental knot loosens (+35 Cult XP, -15 Heart Demon, +10 Sword Dao).".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Play a moonlit Guqin duet to calm Xinmo and awaken sonic sword waves.
    pub fn play_moonlit_guqin_duet(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        {
            let world = self.world_mut();
            ensure_state(world);
            if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                c.heart_demon = c.heart_demon.saturating_sub(22);
            }
            crate::persona_stats::adjust_sanity(world, player, 15, "playing a moonlit Guqin duet");
            let partner = {
                let mut q = world.query_filtered::<(Entity, &crate::grid::GridPos), (Without<HostileAi>, Without<Dead>)>();
                q.iter(world)
                    .filter(|(e, p)| *e != player && p.chebyshev(ppos) <= 8)
                    .min_by_key(|(e, p)| (p.chebyshev(ppos), *e))
                    .map(|(e, _)| e)
            };
            if let Some(pe) = partner {
                crate::social::remember(world, pe, player, "moonlit guqin duet", 20, false);
            }
            practice(world, player, SkillId::GuqinMusic, 8);
            let mut st = world.resource_mut::<LegacyArtsState>();
            st.guqin_duets_played += 1;
            st.sonic_sword_resonance_turns = 20;
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "guqin_moonlight_chord".to_string(),
                color_slot: 30,
                shockwave: false,
            });
            pq.push_floating(ppos, "MOONLIT GUQIN DUET!", "qi");
        }
        if record {
            self.push_replay(ReplayCommand::PlayMoonlitGuqinDuet);
        }
        let msg = "Seven jade strings ripple across the moonlit courtyard (-22 Heart Demon, +15 Sanity, 20t Sonic Sword Resonance)!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Carve a persistent Cliff Sword-Poem (Tishi) into local stone.
    pub fn carve_cliff_poem(&mut self, title: &str, verse: &str, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let author = self
            .world()
            .get::<DisplayName>(player)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "Nameless Swordsman".to_string());
        let site_name = self.world().resource::<ZoneName>().0.clone();
        let clean_title = if title.trim().is_empty() {
            "Song of Cloud and Blade"
        } else {
            title.trim()
        };
        let clean_verse = if verse.trim().is_empty() {
            "Ten miles of bamboo bend beneath one frost-clear stroke."
        } else {
            verse.trim()
        };

        {
            let world = self.world_mut();
            ensure_state(world);
            let day = current_day(world);
            let mut st = world.resource_mut::<LegacyArtsState>();
            let id = st.next_legacy_id;
            st.next_legacy_id = st.next_legacy_id.saturating_add(1);
            st.carved_poems.push(CarvedPoem {
                id,
                author,
                title: clean_title.to_string(),
                verse: clean_verse.to_string(),
                site_name,
                day,
                sword_intent_infused: true,
                admirers: 0,
            });
            if st.carved_poems.len() > 12 {
                st.carved_poems.remove(0);
            }
            grant_inspiration(world, player, 12);
            crate::jianghu_code::add_face(world, 6);
            crate::martial_arts::gain_weapon_intent(
                world,
                player,
                crate::martial_arts::WeaponIntentKind::Sword,
                8,
                "carving a Cliff Sword-Poem",
            );
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "weiqi_stone_clack".to_string(),
                color_slot: 29,
                shockwave: false,
            });
            pq.push_floating(ppos, "SWORD-POEM CARVED!", "status");
        }
        if record {
            self.push_replay(ReplayCommand::CarveCliffPoem {
                title: clean_title.to_string(),
                verse: clean_verse.to_string(),
            });
        }
        let msg = format!("You etch \"{clean_title}\" into stone with bare sword-intent (+12 Inspiration, +6 Face, +8 Sword Intent).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Admire a persistent Cliff Sword-Poem (Tishi) to gather Sword Intent.
    pub fn admire_cliff_poem(&mut self, poem_id: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let title = {
            let world = self.world_mut();
            ensure_state(world);
            let mut st = world.resource_mut::<LegacyArtsState>();
            let poem = if poem_id == 0 {
                st.carved_poems.last_mut()
            } else {
                st.carved_poems.iter_mut().find(|p| p.id == poem_id)
            };
            let Some(p) = poem else {
                return Err("No carved Cliff Sword-Poem stands here yet.".to_string());
            };
            p.admirers = p.admirers.saturating_add(1);
            let t = p.title.clone();
            grant_inspiration(world, player, 25);
            crate::martial_arts::gain_weapon_intent(
                world,
                player,
                crate::martial_arts::WeaponIntentKind::Sword,
                8,
                "pondering a Cliff Sword-Poem",
            );
            t
        };
        if record {
            self.push_replay(ReplayCommand::AdmireCliffPoem(poem_id));
        }
        let msg = format!("You trace the sharp strokes of \"{title}\" (+25 Inspiration, +8 Sword Intent).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Humble greeting vs. arrogant dismissal toward an unflagged Hidden Sweeper Master (Saodi Seng).
    pub fn interact_hidden_sweeper(&mut self, sweeper_sid: u64, humble: bool, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("No player position.")?;
        let sweeper = find_living_by_sid(self.world(), sweeper_sid)
            .ok_or("The sweeper is no longer here.")?;
        let spos = self.world().get::<crate::grid::GridPos>(sweeper).copied().ok_or("No position.")?;
        if ppos.chebyshev(spos) > 2 {
            return Err("Step closer to the temple sweeper first.".to_string());
        }

        if !humble {
            {
                let world = self.world_mut();
                crate::jianghu_code::add_face(world, -6);
            }
            if record {
                self.push_replay(ReplayCommand::HiddenSweeperAct { sweeper_sid, humble: false });
            }
            let msg = "The old sweeper smiles quietly, leans back on his bamboo broom, and lets a dry leaf drift past your boots (-6 Face).".to_string();
            push_log(self.world_mut(), msg.clone());
            return Ok(msg);
        }

        if self.legacy_arts().sweeper_met_sids.contains(&sweeper_sid) {
            return Err("The sweeper nods kindly: one sweep of dust is lesson enough for today.".to_string());
        }

        {
            let world = self.world_mut();
            ensure_state(world);
            if world.get::<DaoMastery>(player).is_none() {
                world.entity_mut(player).insert(DaoMastery::default());
            }
            if let Some(mut dm) = world.get_mut::<DaoMastery>(player) {
                *dm.daos.entry("sword".to_string()).or_insert(0) += 25;
            }
            if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                c.heart_demon = c.heart_demon.saturating_sub(30);
            }
            if world
                .resource::<crate::content::ContentRegistry>()
                .items
                .contains_key("ancient_sweeper_sutra")
                && let Some(ie) = crate::items::spawn_standard_item(world, "ancient_sweeper_sutra")
                && let Some(mut inv) = world.get_mut::<Inventory>(player)
            {
                inv.items.push(ie);
            }
            let mut st = world.resource_mut::<LegacyArtsState>();
            st.sweeper_met_sids.push(sweeper_sid);
            st.sweeper_epiphanies += 1;
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: spos.x,
                cy: spos.y,
                cells: vec![(spos.x, spos.y)],
                motif: "guqin_moonlight_chord".to_string(),
                color_slot: 30,
                shockwave: true,
            });
            pq.push_scene(ScenePopupData {
                kind: "sweeper_epiphany".to_string(),
                icon: "scroll".to_string(),
                title: "Silent Sweep, Boundless Sea".to_string(),
                subtitle: "Hidden Sweeper Master Epiphany".to_string(),
                flavor: "You bowed to sweepings and dust; the dust answered with a century of clarity.".to_string(),
                lines: vec![
                    "Gift: Dusty Sweeping-Yard Sutra".to_string(),
                    "Dao Insight: +25 Sword Dao Mastery, -30 Heart Demon".to_string(),
                ],
                badges: vec![
                    "Hidden Master".to_string(),
                    "+25 Dao Mastery".to_string(),
                    "-30 Heart Demon".to_string(),
                ],
            });
        }
        if record {
            self.push_replay(ReplayCommand::HiddenSweeperAct { sweeper_sid, humble: true });
        }
        let msg = "Touched by unforced humility, the old sweeper slips a yellowed palm-leaf manual into your sleeve (+25 Dao Mastery, -30 Heart Demon)!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// True Martial Legacy: Chuan Gong transfers decades of internal Qi to an adjacent disciple/ally.
    pub fn impart_chuan_gong(&mut self, target_sid: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("No player position.")?;
        let target = find_living_by_sid(self.world(), target_sid)
            .ok_or("Recipient is no longer present.")?;
        if target == player || self.world().get::<HostileAi>(target).is_some() {
            return Err("Chuan Gong can only be imparted to a willing ally or disciple.".to_string());
        }
        let tpos = self.world().get::<crate::grid::GridPos>(target).copied().ok_or("No position.")?;
        if ppos.chebyshev(tpos) > 2 {
            return Err("Sit within 2 tiles to press palms and transmit internal Qi.".to_string());
        }
        let master_name = self
            .world()
            .get::<DisplayName>(player)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "Master".to_string());
        let recip_name = self
            .world()
            .get::<DisplayName>(target)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "Disciple".to_string());

        {
            let world = self.world_mut();
            ensure_state(world);
            let day = current_day(world);
            if let Some(mut pe) = world.get_mut::<Persona>(player) {
                pe.age = pe.age.saturating_add(10);
            }
            if world.get::<Companion>(target).is_some() {
                crate::companions::grant_companion_xp(world, target, 85);
            }
            if let Some(mut thp) = world.get_mut::<Health>(target) {
                thp.max += 25;
                thp.current = thp.max;
            }
            if let Some(mut tcb) = world.get_mut::<Combat>(target) {
                tcb.damage.min += 4;
                tcb.damage.max += 4;
            }
            let recip_fac = world
                .get::<Faction>(target)
                .map(|f| f.0.clone())
                .unwrap_or_else(|| "jianghu".to_string());
            crate::martial_arts::gain_weapon_intent(
                world,
                target,
                crate::martial_arts::WeaponIntentKind::Sword,
                25,
                "received Chuan Gong",
            );
            if let Some(mut cai) = world.get_mut::<crate::sect::ColonistAi>(target) {
                cai.loyalty = (cai.loyalty + 20).min(100);
            }
            crate::jianghu_code::record_life_debt(
                world,
                target_sid,
                recip_name.clone(),
                recip_fac,
                "received Chuan Gong Qi transmission".to_string(),
            );
            crate::social::remember(world, target, player, "imparted decades of qi (Chuan Gong)", 40, false);
            let mut st = world.resource_mut::<LegacyArtsState>();
            let id = st.next_legacy_id;
            st.next_legacy_id = st.next_legacy_id.saturating_add(1);
            st.chuan_gong_history.push(ChuanGongRecord {
                id,
                master_name: master_name.clone(),
                recipient_name: recip_name.clone(),
                day,
            });
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: tpos.x,
                cy: tpos.y,
                cells: vec![(tpos.x, tpos.y)],
                motif: "core_condense".to_string(),
                color_slot: 29,
                shockwave: true,
            });
            pq.push_scene(ScenePopupData {
                kind: "chuan_gong".to_string(),
                icon: "qi".to_string(),
                title: format!("Chuan Gong: Legacy Passed to {recip_name}"),
                subtitle: "Palm-to-Back Qi Transmission".to_string(),
                flavor: "Decades of bitter cultivation cross palm to spine in a single silent breath.".to_string(),
                lines: vec![
                    format!("Price Paid: 10 years of mortal lifespan ({master_name})"),
                    format!("Empowered: {recip_name} (+25 max HP, +4 ATK, +40 bond)"),
                ],
                badges: vec![
                    "10 Yr Cost".to_string(),
                    "+25 HP".to_string(),
                    "+4 ATK".to_string(),
                ],
            });
        }
        if record {
            self.push_replay(ReplayCommand::ImpartChuanGong(target_sid));
        }
        let msg = format!("You press palms to {recip_name}'s back and pass decades of internal Qi (Chuan Gong: -10 yrs, disciple empowered)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Seal your Dao Art, epitaph, and relic inside a persistent Inheritance Cave for future heirs.
    pub fn carve_inheritance_cave(&mut self, epitaph: &str, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let founder_name = self
            .world()
            .get::<DisplayName>(player)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "Wandering Ancestor".to_string());
        let site_name = self.world().resource::<ZoneName>().0.clone();
        let clean_epi = if epitaph.trim().is_empty() {
            "Walk gently, strike once, and never bow to hollow slogans."
        } else {
            epitaph.trim()
        };
        let art_name = self
            .world()
            .get::<Techniques>(player)
            .and_then(|t| t.0.first().cloned())
            .unwrap_or_else(|| "Cloud-Splitting Sword Stroke".to_string());
        let relic_id = if self.content().items.contains_key("jiuyin_true_scripture_complete")
            && self.world().get::<Inventory>(player).is_some_and(|inv| {
                inv.items
                    .iter()
                    .any(|&it| self.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "jiuyin_true_scripture_complete"))
            })
        {
            "jiuyin_true_scripture_complete"
        } else {
            "ancient_sweeper_sutra"
        };

        let id = {
            let world = self.world_mut();
            ensure_state(world);
            let day = current_day(world);
            let (site_id, ow_xy) = {
                let ws = world.resource::<WorldState>();
                (ws.current_site, ws.player_overworld_pos())
            };
            // Find or spawn an unlocked Inheritance Vault Chest adjacent to the player.
            let existing_vault = world.iter_entities().find_map(|er| {
                let gp = er.get::<crate::grid::GridPos>().copied()?;
                if gp.chebyshev(ppos) > 2 {
                    return None;
                }
                let pf = er.get::<PlacedFurniture>()?;
                let is_vault = er
                    .get::<DisplayName>()
                    .is_some_and(|d| d.0.contains("Inheritance Vault"));
                (pf.def_id == "iron_vault_chest" && !pf.locked && is_vault).then_some(er.id())
            });
            let vault_e = if let Some(ve) = existing_vault {
                Some(ve)
            } else {
                let map = world.resource::<crate::grid::TileMap>().clone();
                let occ: std::collections::BTreeSet<crate::grid::GridPos> = world
                    .iter_entities()
                    .filter(|er| er.get::<Dead>().is_none() && (er.get::<BlocksMovement>().is_some() || er.get::<PlacedFurniture>().is_some()))
                    .filter_map(|er| er.get::<crate::grid::GridPos>().copied())
                    .collect();
                let spot = crate::grid::Direction::ALL
                    .into_iter()
                    .map(|d| ppos.step(d))
                    .find(|p| map.is_walkable(*p) && !occ.contains(p));
                if let Some(sp) = spot {
                    if let Some(fe) = crate::furniture::spawn_furniture(world, "iron_vault_chest", Some("iron"), sp, None, false, None) {
                        world.entity_mut(fe).insert(DisplayName("Inheritance Vault Chest".to_string()));
                        if world.get::<Inventory>(fe).is_none() {
                            world.entity_mut(fe).insert(Inventory::default());
                        }
                        Some(fe)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            let vault_items: Vec<String> = vault_e
                .and_then(|ve| world.get::<Inventory>(ve))
                .map(|inv| {
                    inv.items
                        .iter()
                        .filter_map(|&ie| {
                            if crate::storage_stacking::item_locked(world, ie) {
                                return None;
                            }
                            world.get::<ItemKind>(ie).map(|k| k.0.clone())
                        })
                        .take(6)
                        .collect()
                })
                .unwrap_or_default();
            if let Some(mut intel) = world.get_resource_mut::<crate::atlas_intel::AtlasIntelState>() {
                intel.pinpointed_keys.insert(format!("site:{site_id}"));
            }
            let mut st = world.resource_mut::<LegacyArtsState>();
            let cid = st.next_legacy_id;
            st.next_legacy_id = st.next_legacy_id.saturating_add(1);
            st.inheritance_caves.push(InheritanceCave {
                id: cid,
                founder_name: founder_name.clone(),
                epitaph: clean_epi.to_string(),
                site_name: site_name.clone(),
                art_name,
                relic_id: relic_id.to_string(),
                day_sealed: day,
                claimed_by: None,
                site_id,
                overworld_xy: ow_xy,
                vault_items,
            });
            crate::jianghu_code::add_face(world, 10);
            world.resource_mut::<WorldState>().push_chronicle(
                day,
                "Legacy",
                format!("{founder_name} sealed an Inheritance Cave in {site_name}."),
            );
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "core_condense".to_string(),
                color_slot: 20,
                shockwave: false,
            });
            pq.push_floating(ppos, "INHERITANCE CAVE SEALED!", "qi");
            cid
        };
        if record {
            self.push_replay(ReplayCommand::CarveInheritanceCave(clean_epi.to_string()));
        }
        let msg = format!("Sealed Inheritance Cave #{id} in {site_name}: \"{clean_epi}\" (+10 Face).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Unseal an Inheritance Cave and inherit the predecessor's sword marks, relic & epitaph.
    pub fn claim_inheritance_cave(&mut self, cave_id: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let heir_name = self
            .world()
            .get::<DisplayName>(player)
            .map(|d| d.0.clone())
            .unwrap_or_else(|| "Worthy Heir".to_string());

        let (founder, epitaph, art_name, relic_id, vault_items) = {
            let world = self.world_mut();
            ensure_state(world);
            let mut st = world.resource_mut::<LegacyArtsState>();
            let cave = if cave_id == 0 {
                st.inheritance_caves.iter_mut().find(|c| c.claimed_by.is_none())
            } else {
                st.inheritance_caves.iter_mut().find(|c| c.id == cave_id && c.claimed_by.is_none())
            };
            let Some(c) = cave else {
                return Err("No unclaimed Inheritance Cave waits here yet.".to_string());
            };
            c.claimed_by = Some(heir_name);
            (c.founder_name.clone(), c.epitaph.clone(), c.art_name.clone(), c.relic_id.clone(), c.vault_items.clone())
        };

        {
            let world = self.world_mut();
            if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                c.progress = c.progress.saturating_add(30);
            }
            if world.get::<DaoMastery>(player).is_none() {
                world.entity_mut(player).insert(DaoMastery::default());
            }
            if let Some(mut dm) = world.get_mut::<DaoMastery>(player) {
                *dm.daos.entry("sword".to_string()).or_insert(0) += 15;
            }
            crate::martial_arts::gain_weapon_intent(
                world,
                player,
                crate::martial_arts::WeaponIntentKind::Sword,
                12,
                "inheriting a sealed Inheritance Cave",
            );
            let mut granted_relic = false;
            if world.resource::<crate::content::ContentRegistry>().items.contains_key(&relic_id)
                && let Some(ie) = crate::items::spawn_standard_item(world, &relic_id)
                && let Some(mut inv) = world.get_mut::<Inventory>(player)
            {
                inv.items.push(ie);
                granted_relic = true;
            }
            for vid in vault_items.into_iter().take(6) {
                if granted_relic && vid == relic_id {
                    continue;
                }
                if world.resource::<crate::content::ContentRegistry>().items.contains_key(&vid)
                    && let Some(ie) = crate::items::spawn_standard_item(world, &vid)
                    && let Some(mut inv) = world.get_mut::<Inventory>(player)
                {
                    inv.items.push(ie);
                }
            }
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
                kind: "inheritance_cave".to_string(),
                icon: "scroll".to_string(),
                title: format!("Legacy Inherited from {founder}"),
                subtitle: "Unsealed Inheritance Cave".to_string(),
                flavor: epitaph.clone(),
                lines: vec![
                    format!("Inherited Mark: {art_name}"),
                    "Gains: +30 Cult XP, +15 Sword Dao, +12 Sword Intent & sealed relic".to_string(),
                ],
                badges: vec![
                    "+30 Cult XP".to_string(),
                    "+15 Dao".to_string(),
                    "+12 Sword Intent".to_string(),
                ],
            });
        }
        if record {
            self.push_replay(ReplayCommand::ClaimInheritanceCave(cave_id));
        }
        let msg = format!("Unsealed {founder}'s Inheritance Cave! Inherited sword marks and relic (+30 Cult XP, +15 Dao, +12 Sword Intent).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
