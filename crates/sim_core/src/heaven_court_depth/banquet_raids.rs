//! Celestial raid exit, cloud stable chores, peach banquet sabotage, and fake-god shrine resolution.

use crate::components::*;
use crate::diyu_celestial::CelestialDiyuState;
use crate::grid::{GridPos, TileMap};
use crate::immortal::ImmortalState;
use crate::save::spawn_entities;
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::systems::{PlayerVision, push_log};
use bevy_ecs::prelude::*;
use std::collections::BTreeSet;
use super::*;

impl Simulation {
    pub(crate) fn exit_celestial_raid_map(&mut self) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied entity.")?;
        let (saved_pos, snap) = {
            let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
            let sp = hd.active_raid.as_ref().and_then(|r| r.return_pos);
            hd.active_raid = None;
            (
                sp,
                hd.raid_return_snap.take().ok_or("No active Celestial Raid map to leave.")?,
            )
        };
        let companions: Vec<Entity> = {
            let leader_id = self.world().get::<StableId>(player).map(|s| s.0);
            self.world()
                .iter_entities()
                .filter(|e| !e.contains::<Dead>() && e.get::<Companion>().is_some_and(|c| Some(c.leader) == leader_id))
                .map(|e| e.id())
                .collect()
        };
        let mut travellers = BTreeSet::from([player]);
        for m in std::iter::once(player).chain(companions.iter().copied()) {
            if let Some(inv) = self.world().get::<Inventory>(m) {
                travellers.extend(inv.items.iter().copied());
            }
            if let Some(body) = self.world().get::<Body>(m) {
                travellers.extend(body.equipped());
            }
        }
        let w = self.world_mut();
        let all_non_trav: Vec<Entity> = w
            .query::<(Entity, &StableId)>()
            .iter(w)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, _)| e)
            .collect();
        for e in all_non_trav {
            w.despawn(e);
        }
        let s = snap.active_site;
        let rows: Vec<&str> = s.active_map.iter().map(String::as_str).collect();
        let map = TileMap::from_ascii(&rows);
        let explored = crate::dungeon::rows_to_tileset(&s.active_explored, &map);
        let landing = saved_pos
            .filter(|&p| map.in_bounds(p) && map.is_walkable(p))
            .or_else(|| map.iter().find(|(_, t)| t.is_walkable()).map(|(p, _)| p))
            .unwrap_or(GridPos::new(2, 2));
        w.insert_resource(snap.world_state);
        w.insert_resource(ActiveBiome(s.biome));
        w.insert_resource(ZoneName(s.zone_name));
        w.insert_resource(s.dungeon);
        w.insert_resource(map);
        w.insert_resource(s.active_surfaces);
        w.resource_mut::<PlayerVision>().explored = explored;
        spawn_entities(w, &s.active_entities);
        for &te in &travellers {
            if (w.get::<DirectPlayerControl>(te).is_some() || w.get::<Companion>(te).is_some())
                && let Some(mut gp) = w.get_mut::<GridPos>(te)
            {
                *gp = landing;
            }
        }
        self.refresh_vision();
        Ok("Returned safely from the Celestial Raid!".to_string())
    }

    /// Phase 24: Muck fiery Qilin stalls at the Bimawen Cloud-Stables.
    pub fn muck_cloud_stables(&mut self) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied immortal.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
        let mut gained = 0;
        for _ in 0..2 {
            if let Ok(it) = self.spawn_item("qilin_manure_fuel", ppos) {
                self.world_mut().entity_mut(it).remove::<GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(it);
                }
                gained += 1;
            }
        }
        let is_bimawen = self.immortal_state().office.as_deref() == Some("bimawen_cloud_stable_keeper");
        let merit_gain = if is_bimawen { 10 } else { 6 };
        self.world_mut().resource_mut::<ImmortalState>().merit += merit_gain;
        let eavesdropped = {
            let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
            hd.stable_manure_mucked = hd.stable_manure_mucked.saturating_add(1);
            if let Some(d) = hd.lord_dossiers.iter_mut().find(|d| !d.inspected) {
                d.inspected = true;
                Some(d.lord_name.clone())
            } else {
                None
            }
        };
        let extra = eavesdropped
            .map(|n| format!(" Eavesdropped on drunk Marshals gossiping about {n}!"))
            .unwrap_or_default();
        let msg = format!("Mucked fiery Qilin stables (+{gained} Fiery Qilin Manure, +{merit_gain} Merit).{extra}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Unlatch the Cloud-Stables and unleash stampeding astral horses.
    pub fn unlatch_cloud_stables(&mut self) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied immortal.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
        let in_banquet = self
            .heaven_depth()
            .active_raid
            .as_ref()
            .is_some_and(|r| r.kind == CelestialRaidKind::MillennialPeachBanquet);
        for i in 0..3 {
            let spot = self.nearest_walkable_offset(ppos, 2 + i);
            let horse_id = if self.content().creatures.contains_key("imm_jade_qilin_calf") {
                "imm_jade_qilin_calf"
            } else {
                "wild_boar"
            };
            if let Ok(he) = self.spawn_creature(horse_id, spot, false) {
                if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(he) {
                    dn.0 = "Stampeding Astral Horse".to_string();
                }
                self.world_mut()
                    .entity_mut(he)
                    .remove::<HostileAi>()
                    .insert((NeutralAi, ProperName));
            }
        }
        let hostiles: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|er| er.id() != player && er.contains::<HostileAi>() && er.get::<Dead>().is_none())
            .take(3)
            .map(|er| er.id())
            .collect();
        let bruised = hostiles.len();
        for he in hostiles {
            if let Some(mut hp) = self.world_mut().get_mut::<Health>(he) {
                hp.current = (hp.current - 12).max(1);
            }
        }
        if in_banquet {
            for dx in [1, -1] {
                let gp = self.nearest_walkable_offset(GridPos::new(ppos.x + dx, ppos.y), 2);
                if let Ok(peach) = self.spawn_item("yaochi_peach_6k", gp) {
                    crate::items::place_on_ground(self.world_mut(), peach, gp);
                }
            }
        }
        self.world_mut().resource_mut::<HeavenCourtDepthState>().cloud_stables_unlatched = true;
        {
            let mut imm = self.world_mut().resource_mut::<ImmortalState>();
            imm.purge_heat = (imm.purge_heat + 25).min(100);
        }
        crate::titles_epithets::award_player_epithet(self.world_mut(), "great_sage_stable_menace");
        let extra = if in_banquet { " Two 6,000-year peaches tumble off the banquet buffet!" } else { "" };
        let msg = format!(
            "Ten thousand astral horses stampede across the terraces! ({bruised} hostile(s) bruised -12 HP, +25 Heat).{extra}"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Enter the playable 36x22 Millennial Peach Banquet Hall.
    pub fn enter_peach_banquet_hall(&mut self) -> Result<String, String> {
        self.enter_celestial_raid_map(CelestialRaidKind::MillennialPeachBanquet)
    }

    /// Phase 24: Sabotage the Millennial Peach Banquet ("seating", "spike_nectar", "flip_table").
    pub fn banquet_sabotage_action(&mut self, kind: &str) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied immortal.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(15, 11));
        {
            let hd = self.heaven_depth();
            if hd
                .active_raid
                .as_ref()
                .is_none_or(|r| r.kind != CelestialRaidKind::MillennialPeachBanquet)
            {
                return Err("Enter the 36x22 Millennial Peach Banquet Hall first.".to_string());
            }
        }
        let msg = match kind {
            "seating" => {
                let guests: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter(|er| {
                        er.id() != player
                            && er.get::<Dead>().is_none()
                            && er.get::<DisplayName>().is_some_and(|dn| dn.0.starts_with("Patriarch of "))
                    })
                    .take(2)
                    .map(|er| er.id())
                    .collect();
                for ge in guests {
                    self.world_mut()
                        .entity_mut(ge)
                        .remove::<NeutralAi>()
                        .insert(HostileAi);
                }
                if let Ok(peach) = self.spawn_item("yaochi_peach_6k", ppos) {
                    crate::items::place_on_ground(self.world_mut(), peach, ppos);
                }
                self.world_mut().resource_mut::<HeavenCourtDepthState>().banquet_seating_sabotaged = true;
                "Forged the seating chart! Sworn rival Patriarchs trade punches across a dropped 6,000-year peach!".to_string()
            }
            "spike_nectar" => {
                let bottle = self.world().get::<Inventory>(player).and_then(|inv| {
                    inv.items.iter().copied().find(|&it| {
                        self.world().get::<ItemKind>(it).is_some_and(|k| {
                            matches!(k.0.as_str(), "bottled_meng_po_soup" | "hallucinogenic_pill_slag")
                        })
                    })
                });
                if let Some(it) = bottle {
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.retain(|&x| x != it);
                    }
                    let _ = self.world_mut().despawn(it);
                } else {
                    let ok = self.world_mut().get_mut::<Qi>(player).is_some_and(|mut q| {
                        if q.current >= 8 {
                            q.current -= 8;
                            true
                        } else {
                            false
                        }
                    });
                    if !ok {
                        return Err("Carry Bottled Meng Po Soup, Pill Slag, or spend 8 Qi to spike the Jade Nectar.".to_string());
                    }
                }
                let others: Vec<Entity> = self
                    .world()
                    .iter_entities()
                    .filter(|er| er.id() != player && er.get::<Dead>().is_none() && er.get::<Health>().is_some())
                    .map(|er| er.id())
                    .collect();
                for oe in others {
                    self.world_mut()
                        .entity_mut(oe)
                        .insert(CombatStatus { stunned_turns: 4, rooted_turns: 0 });
                }
                self.world_mut().resource_mut::<HeavenCourtDepthState>().banquet_nectar_spiked = true;
                self.world_mut().resource_mut::<ImmortalState>().merit += 25;
                "You spike the Jade Nectar! A Golden Immortal forgets their own name mid-toast (all guests stunned 4t, +25 Merit)!".to_string()
            }
            "flip_table" => {
                {
                    let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                    hd.banquet_table_flipped = true;
                    if let Some(ref mut r) = hd.active_raid {
                        r.kind = CelestialRaidKind::YaochiBaguaHeist;
                    }
                }
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "bagua_pill_furnace",
                    Some("bronze"),
                    GridPos::new(26, 11),
                    Some("orthodox_court"),
                    false,
                    None,
                );
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(18, 9), false);
                let _ = self.spawn_creature("tianbing_guard", GridPos::new(18, 12), false);
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.purge_heat = 100;
                    imm.celestial_war_active = true;
                }
                crate::titles_epithets::award_player_epithet(self.world_mut(), "banquet_table_flipper");
                "TABLE FLIPPED! Porcelain shatters as the Millennial Peach Banquet erupts into a live Yaochi & Bagua Vault Heist!".to_string()
            }
            _ => return Err(format!("Unknown banquet sabotage action: {kind}")),
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Claim Tax-Exempt Xianghuo Shrine status to deflect Celestial IRS Auditors.
    pub fn claim_tax_exempt_shrine(&mut self) -> Result<String, String> {
        let has_shrine = !self.heaven_depth().faith_shrines.is_empty();
        let incense = self.celestial_diyu().incense_power;
        if !has_shrine && incense < 10 {
            return Err("Consecrate a Mortal Faith Shrine or gather 10 Incense Power to claim Tax-Exempt status.".to_string());
        }
        let heat_after = {
            let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
            hd.tax_exempt_shrine_active = true;
            hd.quota_enforcer_heat /= 2;
            hd.quota_enforcer_heat
        };
        let msg = format!(
            "Registered as a Tax-Exempt Xianghuo Shrine! Celestial IRS Auditors back off (Quota Heat -> {heat_after}%). Just remember to chant whenever one passes."
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Suplex or franchise a con-artist Weasel-Yao squatting on a Mortal Faith Shrine.
    pub fn resolve_fake_god_shrine(&mut self, site_id: u16, franchise: bool) -> Result<String, String> {
        let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
        let resolved_id = {
            let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
            let idx = hd
                .faith_shrines
                .iter()
                .position(|s| s.site_id == site_id)
                .or_else(|| (!hd.faith_shrines.is_empty()).then_some(0))
                .ok_or("Consecrate a Mortal Faith Shrine first.")?;
            let sh = &mut hd.faith_shrines[idx];
            sh.crisis = None;
            if !franchise {
                sh.devotees = sh.devotees.saturating_add(40);
            }
            sh.site_id
        };
        if franchise {
            {
                let mut hd = self.world_mut().resource_mut::<HeavenCourtDepthState>();
                if !hd.franchised_weasel_shrines.contains(&resolved_id) {
                    hd.franchised_weasel_shrines.push(resolved_id);
                }
            }
            self.world_mut().resource_mut::<CelestialDiyuState>().incense_power += 12;
            crate::titles_epithets::award_player_epithet(self.world_mut(), "false_god_franchisor");
            let msg = format!(
                "Franchised the glued-beard Weasel-Yao at Shrine #{resolved_id} as your Regional Sub-Deity (+12 Incense, +40% shrine yield)!"
            );
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        } else {
            let spot = self.nearest_walkable_offset(ppos, 2);
            if self.content().creatures.contains_key("jackal_bandit")
                && let Ok(we) = self.spawn_creature("jackal_bandit", spot, false)
            {
                if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(we) {
                    dn.0 = "Con-Artist Weasel-Yao (Glued Beard)".to_string();
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(we) {
                    w.copper = 35;
                }
                self.world_mut()
                    .entity_mut(we)
                    .remove::<NeutralAi>()
                    .insert((ProperName, HostileAi));
            }
            self.world_mut().resource_mut::<CelestialDiyuState>().incense_power += 15;
            let msg = format!(
                "Descended to suplex the Con-Artist Weasel-Yao at Shrine #{resolved_id}! (+40 devotees, +15 Incense)"
            );
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        }
    }
}
