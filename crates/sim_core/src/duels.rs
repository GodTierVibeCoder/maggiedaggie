//! Mountain-Gate (*Shanmen*) 1v1 Honor Challenges, 8-Fighter Live Tournament Brackets,
//! Sore-Loser Elder Masked Night Ambushes, Distorted Teahouse Rumors & Impostor Encounters.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::grid::{Direction, GridPos, TileMap};
use crate::nemesis::NemesisBoard;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveHonorDuel {
    pub opponent_id: u64,
    pub sect_faction: String,
    pub rung: u8,
    pub tournament_round: Option<u8>,
    #[serde(default)]
    pub foul_committed: bool,
    #[serde(default)]
    pub duel_pact_idx: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveTournament {
    pub site_id: u16,
    pub round: u8,
    pub bracket_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumorEntry {
    pub day: u32,
    pub distortion: u8,
    pub base_deed: String,
    pub rendered: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImpostorAction {
    ExposeAndSlap,
    ExtortRoyalties,
    RecruitDecoy,
}

fn render_rumor(deed: &str, distortion: u8, hero: &str) -> String {
    let salt = deed.len() as u64 ^ hero.len() as u64;
    crate::proc_systems::compose_jianghu_rumor(deed, distortion, hero, salt.wrapping_mul(0x9E37), distortion as u32 + 1)
}

/// Record a notable deed in the Teahouse Rumor Mill cleanly.
pub fn record_deed(world: &mut World, deed: &str) {
    let day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
    let hero = world
        .query_filtered::<&DisplayName, With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .map_or_else(|| "a nameless wanderer".to_string(), |n| n.0.clone());
    let mut ws = world.resource_mut::<WorldState>();
    let base = deed.to_string();
    if !ws.deeds_recorded.contains(&base) {
        ws.deeds_recorded.push(base.clone());
        if ws.deeds_recorded.len() > 80 {
            let overflow = ws.deeds_recorded.len() - 80;
            ws.deeds_recorded.drain(0..overflow);
        }
    }
    let rendered = render_rumor(&base, 0, &hero);
    ws.push_rumor(RumorEntry { day, distortion: 0, base_deed: base, rendered });
}

/// Age rumors over simulated days so tales grow hilariously taller.
pub fn escalate_rumors(ws: &mut WorldState, hero_name: &str, days: u32) {
    if days == 0 || ws.rumors.is_empty() {
        return;
    }
    for r in &mut ws.rumors {
        if r.distortion < 2 {
            r.distortion = (r.distortion + 1).min(2);
            r.rendered = render_rumor(&r.base_deed, r.distortion, hero_name);
        }
    }
}

fn resolve_player_honor_concession(world: &mut World, duel: &ActiveHonorDuel, player: Entity) -> String {
    let opp = world
        .query_filtered::<(Entity, &StableId), With<HonorDuelist>>()
        .iter(world)
        .find(|(_, id)| id.0 == duel.opponent_id)
        .map(|(e, _)| e);
    if let Some(oe) = opp {
        world
            .entity_mut(oe)
            .remove::<HostileAi>()
            .remove::<HonorDuelist>()
            .insert(NeutralAi);
    }
    let mut ws = world.resource_mut::<WorldState>();
    ws.active_duel = None;
    ws.active_tournament = None;
    if let Some(mut pol) = world.get_resource_mut::<crate::sect_politics::SectPoliticsState>() {
        pol.tournament.active = false;
        pol.tournament.active_opponent_sid = None;
    }
    if let Some(pidx) = duel.duel_pact_idx
        && let Some(mut lb) = world.get_resource_mut::<crate::living_bonds::LivingBondsState>()
        && let Some(pact) = lb.duel_pacts.get_mut(pidx)
    {
        pact.resolved = true;
        pact.won = false;
    }
    let mut payout_note = String::new();
    if let Some(bet) = world
        .get_resource_mut::<crate::living_bonds::LivingBondsState>()
        .and_then(|mut lb| lb.active_duel_bet.take())
        && !bet.bet_on_self
    {
        let mult = if bet.masked { 4 } else { 2 };
        let win_amt = bet.wager * mult;
        if let Some(mut w) = world.get_mut::<Wallet>(player) {
            w.receive_copper_value(win_amt);
        }
        if bet.masked {
            payout_note = format!(" Masked Match-Fixing 4:1 payout: +{win_amt}c!");
        } else {
            payout_note = format!(" Teahouse dive wager paid +{win_amt}c!");
            crate::titles_epithets::award_player_epithet(world, "three_year_runaway");
        }
    }
    payout_note
}

/// Called from `systems::handle_damage` during an active legal 1v1 Honor Duel (`!foul_committed`).
/// Clamps lethal / sub-15% HP blows into clean non-lethal yields without starting a sect war.
pub fn try_resolve_honor_duel_yield(world: &mut World, target: Entity, _source: Option<Entity>) -> bool {
    let Some(duel) = world.resource::<WorldState>().active_duel.clone() else {
        return false;
    };
    if duel.foul_committed {
        return false;
    }
    let Some(hp) = world.get::<Health>(target).copied() else { return false };
    if hp.current * 100 > hp.max * 15 {
        return false;
    }

    let is_player = world.get::<DirectPlayerControl>(target).is_some();
    let is_duelist = world.get::<HonorDuelist>(target).is_some();
    if !is_player && !is_duelist {
        return false;
    }

    let clamp_hp = 2.max(hp.max / 5);
    if let Some(mut h) = world.get_mut::<Health>(target) {
        h.current = clamp_hp;
    }
    let Some(player) = world.query_filtered::<Entity, With<DirectPlayerControl>>().iter(world).next() else {
        return true;
    };

    if is_player {
        let payout_note = resolve_player_honor_concession(world, &duel, player);
        push_log(
            world,
            format!("You stagger at 15% qi and cup your fists in defeat, your opponent halts their blade cleanly under Jianghu honor!{payout_note}"),
        );
        return true;
    }

    // Player won the 1v1 Honor Bout!
    let duelist_info = world.get::<HonorDuelist>(target).cloned();
    if let Some(opp_pos) = world.get::<GridPos>(target).copied() {
        crate::martial_arts::emit_ink_slash_finisher(world, opp_pos, "YIELD", 29);
    }
    crate::martial_arts::gain_weapon_intent(world, player, crate::martial_arts::WeaponIntentKind::Sword, 8, "winning an honorable 1v1 duel");
    world.entity_mut(target).remove::<HostileAi>().remove::<HonorDuelist>().insert(NeutralAi);
    if let Some(mut intent) = world.get_mut::<Intent>(target) {
        intent.0 = None;
    }
    crate::social::remember(world, target, player, "fought an honorable 1v1 duel", 15, true);
    crate::jianghu_code::add_face(world, 8);
    crate::jianghu_code::add_public_renown(world, 6);
    crate::persona_stats::grow_persona_stat(
        world,
        player,
        crate::persona_stats::PersonaAttr::Presence,
        1,
        "winning an honorable 1v1 duel",
    );

    if let Some(round) = duelist_info.as_ref().and_then(|d| d.tournament_round) {
        let pol_tourn_active = world
            .get_resource::<crate::sect_politics::SectPoliticsState>()
            .is_some_and(|p| p.tournament.active);
        // Tournament bracket progression (`1 -> 2 -> 3`).
        if round < 3 {
            let next_round = round + 1;
            let next_name = if pol_tourn_active {
                let mut pol = world.resource_mut::<crate::sect_politics::SectPoliticsState>();
                if let Some(b) = pol.tournament.bouts.get_mut((round - 1) as usize) {
                    b.defeated = true;
                }
                pol.tournament.current_round = next_round;
                pol.tournament
                    .bouts
                    .get(round as usize)
                    .map(|b| b.opponent_name.clone())
                    .unwrap_or_else(|| "Seeded Master".to_string())
            } else {
                world
                    .resource::<WorldState>()
                    .active_tournament
                    .as_ref()
                    .and_then(|t| t.bracket_names.get(next_round as usize).cloned())
                    .unwrap_or_else(|| "Seeded Master".to_string())
            };
            if let Some(ref mut t) = world.resource_mut::<WorldState>().active_tournament {
                t.round = next_round;
            }
            let ppos = world.get::<GridPos>(player).copied().unwrap_or_default();
            if let Some(next_e) = spawn_honor_opponent(world, ppos, &duel.sect_faction, next_round, Some(next_round), &next_name) {
                let nsid = world.get::<StableId>(next_e).map_or(0, |s| s.0);
                if pol_tourn_active
                    && let Some(mut pol) = world.get_resource_mut::<crate::sect_politics::SectPoliticsState>()
                {
                    pol.tournament.active_opponent_sid = Some(nsid);
                }
                world.resource_mut::<WorldState>().active_duel = Some(ActiveHonorDuel {
                    opponent_id: nsid,
                    sect_faction: duel.sect_faction,
                    rung: next_round,
                    tournament_round: Some(next_round),
                    foul_committed: false,
                    duel_pact_idx: None,
                });
                push_log(
                    world,
                    format!("Round {round} victory! Crowd roars as [{next_name}] steps onto the lei-tai for Round {next_round}/3!"),
                );
            }
        } else {
            // Grand Tournament Champion!
            world.resource_mut::<WorldState>().active_duel = None;
            world.resource_mut::<WorldState>().active_tournament = None;
            if pol_tourn_active {
                {
                    let mut pol = world.resource_mut::<crate::sect_politics::SectPoliticsState>();
                    if let Some(b) = pol.tournament.bouts.get_mut(2) {
                        b.defeated = true;
                    }
                    pol.tournament.active = false;
                    pol.tournament.active_opponent_sid = None;
                    pol.tournament.championships_won += 1;
                    pol.merit += 60;
                    let my_peak = pol.peak;
                    if let Some(pk) = pol.peaks.iter_mut().find(|p| p.peak == my_peak) {
                        pk.spirit_vein_share = (pk.spirit_vein_share + 10).min(60);
                        pk.player_favor += 20;
                    }
                }
                if let Some(mut w) = world.get_mut::<Wallet>(player) {
                    w.low_stones += 3;
                }
                crate::titles_epithets::award_player_epithet(world, "six_peaks_grand_champion");
                push_log(
                    world,
                    "Six-Peaks Grand Champion! Swept the 7-Year Grand Sect Lei-Tai (+60 Merit, +3 Spirit Stones, +10% Vein Share)!",
                );
            } else {
                if let Some(mut w) = world.get_mut::<Wallet>(player) {
                    w.receive_copper_value(120);
                }
                crate::cultivation::gain_soul_exp(world, player, 25);
                crate::skills::practice(world, player, crate::skills::SkillId::SilverTongue, 2);
                record_deed(world, "swept the 8-fighter Jianghu Tournament Crown");
                push_log(
                    world,
                    "Grand Champion! You sweep the 8-fighter Tournament Lei-Tai (+120c prize, +25 Soul exp, Jianghu fame)!",
                );
            }
        }
        return true;
    }

    if let Some(pidx) = duel.duel_pact_idx {
        let mut rname = "your rival".to_string();
        let mut bet_win = 0u64;
        if let Some(mut lb) = world.get_resource_mut::<crate::living_bonds::LivingBondsState>() {
            if let Some(pact) = lb.duel_pacts.get_mut(pidx) {
                pact.resolved = true;
                pact.won = true;
                rname = pact.rival_name.clone();
            }
            if let Some(bet) = lb.active_duel_bet.take()
                && bet.bet_on_self
            {
                bet_win = bet.wager * 2;
            }
        }
        if let Some(mut clan) = world.get_resource_mut::<crate::family::ClanState>() {
            clan.reputation += 25;
        }
        if let Some(mut tj) = world.get_resource_mut::<crate::tianji_scrolls::TianjiState>() {
            tj.street_fame += 20;
        }
        if bet_win > 0
            && let Some(mut w) = world.get_mut::<Wallet>(player)
        {
            w.receive_copper_value(bet_win);
        }
        world.resource_mut::<WorldState>().active_duel = None;
        let bet_note = if bet_win > 0 { format!(" (+{bet_win}c bet payout!)") } else { String::new() };
        push_log(
            world,
            format!("You defeat {rname} live before ten thousand witnesses, redeeming your Three-Year Duel Pact (+25 Clan Rep, +20 Street Fame)!{bet_note}"),
        );
        return true;
    }

    // Mountain-Gate Honor Ladder Rung victory!
    let rung = duelist_info.map_or(duel.rung, |d| d.rung);
    let fac = duel.sect_faction.clone();
    let prize = 30u64 * rung as u64;
    if let Some(mut w) = world.get_mut::<Wallet>(player) {
        w.receive_copper_value(prize);
    }
    crate::social::add_reputation(world, &fac, 8);
    {
        let mut ws = world.resource_mut::<WorldState>();
        ws.active_duel = None;
        let cur = ws.current_site as usize;
        if let Some(site) = ws.sites.get_mut(cur) {
            site.gate_rung_cleared = site.gate_rung_cleared.max(rung);
        }
        if rung >= 3 {
            ws.pending_sore_loser_ambush = Some(fac.clone());
        }
    }
    record_deed(world, &format!("defeated Rung {rung} champion at the Mountain Gate"));
    push_log(
        world,
        format!("Honorable Gate Victory (Rung {rung}/4)! +{prize}c purse, +8 Sect face, and no murder feud sparked!"),
    );
    true
}

/// Foul play inside an active legal 1v1 duel breaks honor, cuts reputation, and alerts sect guards.
pub fn breach_honor_duel(world: &mut World, reason: &str) {
    let fac = {
        let mut ws = world.resource_mut::<WorldState>();
        let Some(ref mut d) = ws.active_duel else { return };
        if d.foul_committed {
            return;
        }
        d.foul_committed = true;
        d.sect_faction.clone()
    };
    if let Some(player) = world.query_filtered::<Entity, With<DirectPlayerControl>>().iter(world).next() {
        crate::cultivation::add_heart_demon(world, player, 10, -12);
    }
    crate::social::add_reputation(world, &fac, -20);
    crate::jianghu_code::add_face(world, -15);
    crate::jianghu_code::add_secret_karma(world, 12);
    let guards: Vec<Entity> = world
        .query_filtered::<(Entity, &Faction), (With<NeutralAi>, Without<Dead>)>()
        .iter(world)
        .filter(|(_, f)| f.0 == fac)
        .map(|(e, _)| e)
        .collect();
    for g in guards {
        world.entity_mut(g).remove::<NeutralAi>().insert(HostileAi);
    }
    push_log(
        world,
        format!("Disgrace at the Mountain Gate! ({reason}), you broke the 1v1 honor compact (-20 rep, guards rush in)!"),
    );
}

pub(crate) fn spawn_honor_opponent(
    world: &mut World,
    near: GridPos,
    faction: &str,
    rung: u8,
    tournament_round: Option<u8>,
    custom_name: &str,
) -> Option<Entity> {
    let def = world
        .resource::<ContentRegistry>()
        .creatures
        .get("sect_disciple")
        .or_else(|| world.resource::<ContentRegistry>().creatures.get("sect_elder"))
        .or_else(|| world.resource::<ContentRegistry>().creatures.values().next())
        .cloned()?;
    let sid = {
        let mut n = world.resource_mut::<crate::sim::NextStableId>();
        n.0 += 1;
        StableId(n.0)
    };
    let spot = Direction::ALL
        .iter()
        .map(|d| GridPos::new(near.x + d.delta().0 * 2, near.y + d.delta().1 * 2))
        .find(|p| world.resource::<TileMap>().is_walkable(*p))
        .unwrap_or_else(|| Direction::ALL.iter().map(|d| near.step(*d)).find(|p| world.resource::<TileMap>().is_walkable(*p)).unwrap_or(near));
    let scale_hp = def.max_hp + rung as i32 * 12;
    let body = Body {
        parts: def
            .body
            .as_ref()
            .and_then(|bp| world.resource::<ContentRegistry>().body_plans.get(bp))
            .map(|p| p.parts.iter().map(BodyPart::from_def).collect())
            .unwrap_or_default(),
    };
    let ent = world
        .spawn((
            (
                sid,
                CreatureKind(def.id),
                DisplayName(custom_name.to_string()),
                ProperName,
                Appearance { glyph: def.glyph, palette_index: 29, sprite: def.sprite },
                spot,
            ),
            (
                Energy { current: 0, speed: def.speed },
                Health { current: scale_hp, max: scale_hp },
                Combat {
                    damage: crate::content::IntRange {
                        min: def.damage.min + rung as i32,
                        max: def.damage.max + rung as i32 + 1,
                    },
                    accuracy: def.accuracy + rung as u32 * 2,
                    armor: def.armor + (rung as i32 / 2),
                },
                Faction(faction.to_string()),
                Vision { radius: 9 },
            ),
            (
                BlocksMovement,
                HostileAi,
                Intent::default(),
                AutoTravel(Some(near)),
                Viewshed::default(),
                body,
                Inventory { items: Vec::new(), capacity: def.carry_capacity },
                Wallet::default(),
                crate::skills::LearnedSkills::default(),
                HonorDuelist { sect_faction: faction.to_string(), rung, tournament_round },
            ),
        ))
        .id();
    Some(ent)
}

/// If a defeated Senior Elder armed a sore-loser ambush, resolve either impostor decoy absorption or 2 assassins!
pub fn maybe_trigger_sore_loser_ambush(sim: &mut crate::sim::Simulation) -> bool {
    let (pending, decoy) = {
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        let pending = ws.pending_sore_loser_ambush.take();
        let decoy = if pending.is_some() && ws.has_impostor_decoy {
            ws.has_impostor_decoy = false;
            true
        } else {
            false
        };
        (pending, decoy)
    };
    let Some(fac) = pending else { return false };
    if decoy {
        push_log(
            sim.world_mut(),
            format!("Your boastful impostor decoy drew the {} sore-loser ambush away cleanly!", fac.replace('_', " ")),
        );
        return true;
    }
    let Some(ppos) = sim.player_pos() else { return false };
    for d in [Direction::N, Direction::E] {
        let spot = sim.nearest_free_cell_except(ppos.step(d), &[]).unwrap_or(ppos);
        if let Ok(e) = sim.spawn_creature("masked_elder_assassin", spot, false) {
            sim.world_mut()
                .entity_mut(e)
                .insert((Faction(fac.clone()), HostileAi))
                .remove::<NeutralAi>();
        }
    }
    push_log(
        sim.world_mut(),
        format!(
            "Shadow figures leap from the brush wearing silk masks, suspiciously using {} sword-qi! ('The Elder sends his regards!')",
            fac.replace('_', " ")
        ),
    );
    true
}

impl crate::sim::Simulation {
    pub fn gate_rung_cleared(&self) -> u8 {
        let ws = self.world_state();
        ws.sites.get(ws.current_site as usize).map_or(0, |s| s.gate_rung_cleared)
    }

    pub fn active_duel_active(&self) -> bool {
        self.world_state().active_duel.is_some()
    }

    pub fn start_gate_challenge(&mut self) -> Result<String, String> {
        if self.in_overworld_map() || self.current_floor() != 0 {
            return Err("Stand in the surface courtyard of a Sect to challenge the Mountain Gate.".to_string());
        }
        if self.world_state().active_duel.is_some() {
            return Err("Finish your current honor bout first.".to_string());
        }
        let (fac, rung, sname) = {
            let ws = self.world_state();
            if ws.overworld_pos.is_some() {
                return Err("Travel inside a Sect gate to issue a Shanmen challenge.".to_string());
            }
            let Some(site) = ws.sites.get(ws.current_site as usize) else {
                return Err("No Sect found here.".to_string());
            };
            if site.kind != SiteKind::Sect {
                return Err("Mountain-Gate Honor Challenges belong at Sect gates!".to_string());
            }
            let next_rung = (site.gate_rung_cleared + 1).min(4);
            (site.faction.clone(), next_rung, site.name.clone())
        };
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let title = match rung {
            1 => "Outer Gate Defender",
            2 => "Inner Senior Brother",
            3 => "Core True Disciple",
            _ => "Peak Elder Li",
        };
        let opp_e = spawn_honor_opponent(self.world_mut(), ppos, &fac, rung, None, title)
            .ok_or("No sect champion available.")?;
        let osid = self.world().get::<StableId>(opp_e).map_or(0, |s| s.0);
        self.world_mut().resource_mut::<WorldState>().active_duel = Some(ActiveHonorDuel {
            opponent_id: osid,
            sect_faction: fac,
            rung,
            tournament_round: None,
            foul_committed: false,
            duel_pact_idx: None,
        });
        self.refresh_vision();
        self.push_replay(crate::save::ReplayCommand::StartGateChallenge);
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_DUEL_OR_PILL_LURE);
        let msg = format!("Gong! You salute the {sname} gate, {title} (Rung {rung}/4) steps out for a legal 1v1 duel!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn enter_tournament(&mut self) -> Result<String, String> {
        if self.in_overworld_map() || self.current_floor() != 0 {
            return Err("Stand in a Market Town or Sect square to enter a Tournament.".to_string());
        }
        if self.world_state().active_duel.is_some() {
            return Err("Finish your current bout first.".to_string());
        }
        let (sid, fac, ok_kind, mut seed_names) = {
            let ws = self.world_state();
            if ws.overworld_pos.is_some() {
                return Err("Enter a Market Town or Sect plaza first.".to_string());
            }
            let Some(site) = ws.sites.get(ws.current_site as usize) else {
                return Err("No tournament square here.".to_string());
            };
            let ok = matches!(site.kind, SiteKind::MarketTown | SiteKind::ImperialCapital | SiteKind::Sect);
            let mut names: Vec<String> = ws.npcs.iter().filter(|n| n.alive).take(4).map(|n| n.name.clone()).collect();
            for rec in self.world().resource::<NemesisBoard>().ranked().into_iter().take(3) {
                names.push(rec.title());
            }
            while names.len() < 4 {
                names.push(format!("Wandering Blade #{}", names.len() + 1));
            }
            (site.id, site.faction.clone(), ok, names)
        };
        if !ok_kind {
            return Err("8-Fighter Jianghu Tournaments convene at Market Towns or Sects.".to_string());
        }
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let r1_name = seed_names.first().cloned().unwrap_or_else(|| "Iron Sabre Han".to_string());
        seed_names.insert(0, "Player".into());
        let opp_e = spawn_honor_opponent(self.world_mut(), ppos, &fac, 1, Some(1), &r1_name)
            .ok_or("Could not seed Round 1 opponent.")?;
        let osid = self.world().get::<StableId>(opp_e).map_or(0, |s| s.0);
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            ws.active_tournament = Some(ActiveTournament {
                site_id: sid,
                round: 1,
                bracket_names: seed_names,
            });
            ws.active_duel = Some(ActiveHonorDuel {
                opponent_id: osid,
                sect_faction: fac,
                rung: 1,
                tournament_round: Some(1),
                foul_committed: false,
                duel_pact_idx: None,
            });
        }
        self.refresh_vision();
        self.push_replay(crate::save::ReplayCommand::EnterTournament);
        let msg = format!("The 8-Fighter Jianghu Bracket opens! Quarterfinal (Round 1/3): face [{r1_name}]!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn visit_teahouse(&mut self) -> Result<String, String> {
        if self.in_overworld_map() || self.current_floor() != 0 {
            return Err("Visit a Village or Market Town teahouse to hear Jianghu rumors.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let valid_site = {
            let ws = self.world_state();
            ws.overworld_pos.is_none()
                && ws
                    .sites
                    .get(ws.current_site as usize)
                    .is_some_and(|s| matches!(s.kind, SiteKind::Village | SiteKind::MarketTown | SiteKind::ImperialCapital | SiteKind::Sect))
        };
        if !valid_site {
            return Err("There is no teahouse in the wilds; head into a Village or Market Town.".to_string());
        }
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(5));
        if !paid {
            return Err("Need 5c for a pot of spirit tea at the teahouse.".to_string());
        }
        crate::skills::activate_tea_incense_buff(self.world_mut(), player, 120);
        let cur_day = self.world().resource::<GameTime>().day() as u32 + 1;
        let fresh_day = self.world().resource::<WorldState>().last_teahouse_day < cur_day;
        if fresh_day {
            self.world_mut().resource_mut::<WorldState>().last_teahouse_day = cur_day;
            crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SilverTongue, 2);
        }

        // Reveal one hidden Overworld site once per game day!
        let lead = if fresh_day {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let (ox, oy) = ws.player_overworld_pos();
            ws.sites
                .iter_mut()
                .filter(|s| !s.discovered)
                .min_by_key(|s| (s.x - ox).abs().max((s.y - oy).abs()))
                .map(|s| {
                    s.discovered = true;
                    format!("Teahouse secret lead -> {} ({}) at Overworld [{},{}]!", s.name, s.kind.label(), s.x, s.y)
                })
        } else {
            None
        };

        // Pick latest exaggerated rumor or synthesize local lore.
        let latest_rumor = self
            .world_state()
            .rumors
            .last()
            .map(|r| r.rendered.clone())
            .unwrap_or_else(|| "Merchants whisper that hidden dragon veins slumber deep across the southern hills.".to_string());

        // Spawn a swaggering `jianghu_impostor` when player has >= 2 deeds and none active yet!
        let hero_name = self.world().get::<DisplayName>(player).map_or_else(|| "Hero".to_string(), |n| n.0.clone());
        let deed_cnt = self.world_state().deeds_recorded.len();
        let has_imp = self
            .world_mut()
            .query_filtered::<&ImpostorState, Without<Dead>>()
            .iter(self.world())
            .any(|i| !i.settled);
        let mut impostor_note = None;
        if deed_cnt >= 2 && !has_imp {
            let spot = self.nearest_free_cell_except(ppos.step(Direction::E), &[player]).unwrap_or(ppos);
            if let Ok(imp) = self.spawn_creature("jianghu_impostor", spot, false) {
                let boast = format!("Stand back! I am the famous {hero_name}!");
                self.world_mut().entity_mut(imp).insert(ImpostorState {
                    claims_name: hero_name.clone(),
                    boast: boast.clone(),
                    settled: false,
                });
                impostor_note = Some(format!("A flashy fraud leaps onto a stool nearby: \"{boast}\""));
            }
        }

        let rev_cnt = crate::tianji_scrolls::uncover_batch(self.world_mut(), 3);
        let mut parts = vec![latest_rumor];
        if rev_cnt > 0 {
            parts.push(format!("Tianji rumors uncovered {rev_cnt} hidden leaderboard entries!"));
        }
        if let Some(l) = lead {
            parts.push(l);
        }
        if let Some(i) = impostor_note {
            parts.push(i);
        }
        let msg = parts.join(" | ");
        self.refresh_vision();
        let _ = crate::wacky_mini::maybe_trigger_organic_world_event(
            self.world_mut(),
            crate::wacky_mini::OrganicEventContext::TeahouseVisit,
        );
        self.push_replay(crate::save::ReplayCommand::VisitTeahouse);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn impostor_action(&mut self, imp: Entity, act: ImpostorAction) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let state = self
            .world()
            .get::<ImpostorState>(imp)
            .cloned()
            .ok_or("They are not impersonating you.")?;
        if state.settled {
            return Err("That impostor's racket has already been settled.".to_string());
        }
        let isid = self.world().get::<StableId>(imp).map_or(0, |s| s.0);
        if let Some(mut st) = self.world_mut().get_mut::<ImpostorState>(imp) {
            st.settled = true;
        }
        let msg = match act {
            ImpostorAction::ExposeAndSlap => {
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(45);
                }
                crate::social::add_reputation(self.world_mut(), "jianghu", 6);
                record_deed(self.world_mut(), "slapped a shameless impostor clear across a teahouse");
                format!("Smack! You unmask the fake [{}] in front of the crowd (+45c recovered coins, +6 Jianghu rep)!", state.claims_name)
            }
            ImpostorAction::ExtortRoyalties => {
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(35);
                }
                crate::cultivation::add_heart_demon(self.world_mut(), player, 2, -3);
                "You whisper a chilling threat and pocket 35c name-licensing royalties (-3 karma)!".to_string()
            }
            ImpostorAction::RecruitDecoy => {
                self.world_mut().resource_mut::<WorldState>().has_impostor_decoy = true;
                "You toss the terrified fraud a spare cloak, they will soak the next sect ambush as your decoy!".to_string()
            }
        };
        self.push_replay(crate::save::ReplayCommand::ImpostorAction { target: isid, act });
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// StableId wrapper around [`Self::impostor_action`].
    pub fn impostor_action_by_sid(&mut self, imp_sid: u64, act: ImpostorAction) -> Result<String, String> {
        let imp = self
            .entity_by_id(StableId(imp_sid))
            .ok_or_else(|| "Impostor not found nearby.".to_string())?;
        self.impostor_action(imp, act)
    }

    /// Voluntarily cup fists and concede an active legal 1v1 Honor Duel cleanly.
    pub fn concede_honor_duel(&mut self) -> Result<String, String> {
        self.concede_honor_duel_inner(true)
    }

    pub(crate) fn concede_honor_duel_inner(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let Some(duel) = self.world_state().active_duel.clone() else {
            return Err("No active honor duel to concede.".to_string());
        };
        if duel.foul_committed {
            return Err("Honor was already broken in this fight; concession is no longer accepted.".to_string());
        }
        let payout_note = resolve_player_honor_concession(self.world_mut(), &duel, player);
        self.refresh_vision();
        if record {
            self.push_replay(crate::save::ReplayCommand::ConcedeHonorDuel);
        }
        let msg = format!("You cup your fists and concede the 1v1 honor bout cleanly!{payout_note}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
