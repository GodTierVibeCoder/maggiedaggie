//! Unified integration test harness for `sim_core` (compiles & links once instead of 25 separate binaries).

#[path = "suite/character_creation.rs"]
mod character_creation;
#[path = "suite/companions.rs"]
mod companions;
#[path = "suite/content_loading.rs"]
mod content_loading;
#[path = "suite/crafts.rs"]
mod crafts;
#[path = "suite/cultivation.rs"]
mod cultivation;
#[path = "suite/cultivation_depth.rs"]
mod cultivation_depth;
#[path = "suite/dungeon.rs"]
mod dungeon;
#[path = "suite/explore.rs"]
mod explore;
#[path = "suite/grades.rs"]
mod grades;
#[path = "suite/immortal.rs"]
mod immortal;
#[path = "suite/items.rs"]
mod items;
#[path = "suite/jianghu.rs"]
mod jianghu;
#[path = "suite/meridians.rs"]
mod meridians;
#[path = "suite/modding.rs"]
mod modding;
#[path = "suite/perception.rs"]
mod perception;
#[path = "suite/portraits.rs"]
mod portraits;
#[path = "suite/relationships.rs"]
mod relationships;
#[path = "suite/romance_family.rs"]
mod romance_family;
#[path = "suite/save.rs"]
mod save;
#[path = "suite/sect.rs"]
mod sect;
#[path = "suite/simulation.rs"]
mod simulation;
#[path = "suite/social.rs"]
mod social;
#[path = "suite/stabilization.rs"]
mod stabilization;
#[path = "suite/v2_2_systems.rs"]
mod v2_2_systems;
#[path = "suite/v2_3_cultivation.rs"]
mod v2_3_cultivation;
#[path = "suite/v2_4_social_oaths.rs"]
mod v2_4_social_oaths;
#[path = "suite/v2_5_nemesis.rs"]
mod v2_5_nemesis;
#[path = "suite/v2_5_full.rs"]
mod v2_5_full;
#[path = "suite/v2_6_skills_dao_seals.rs"]
mod v2_6_skills_dao_seals;
#[path = "suite/v2_7_overworld_dongfu_duels.rs"]
mod v2_7_overworld_dongfu_duels;
#[path = "suite/v2_8_species_scenarios_tutorial.rs"]
mod v2_8_species_scenarios_tutorial;
#[path = "suite/v2_9_court_corruption_and_overworld_art.rs"]
mod v2_9_court_corruption_and_overworld_art;
#[path = "suite/v3_1_visuals_and_persona.rs"]
mod v3_1_visuals_and_persona;
#[path = "suite/v3_2_continental_overworld.rs"]
mod v3_2_continental_overworld;
#[path = "suite/v3_3_world_history_weaver.rs"]
mod v3_3_world_history_weaver;
#[path = "suite/v3_4_sects_politics_and_quests.rs"]
mod v3_4_sects_politics_and_quests;
#[path = "suite/v3_5_mortal_emperor_and_longqi.rs"]
mod v3_5_mortal_emperor_and_longqi;
#[path = "suite/v3_6_tixiu_soul_and_playable_xinmo.rs"]
mod v3_6_tixiu_soul_and_playable_xinmo;
#[path = "suite/v3_7_tianji_leaderboards_and_masks.rs"]
mod v3_7_tianji_leaderboards_and_masks;
#[path = "suite/v3_8_faction_wars_and_gate_sieges.rs"]
mod v3_8_faction_wars_and_gate_sieges;
#[path = "suite/v3_9_emergent_alchemy_and_natal_fabao.rs"]
mod v3_9_emergent_alchemy_and_natal_fabao;
#[path = "suite/v3_10_chemistry_dianxue_and_bloodlines.rs"]
mod v3_10_chemistry_dianxue_and_bloodlines;
#[path = "suite/v3_11_beast_ecology_and_mijing.rs"]
mod v3_11_beast_ecology_and_mijing;
#[path = "suite/v3_12_four_immortal_planes_and_diyu.rs"]
mod v3_12_four_immortal_planes_and_diyu;
#[path = "suite/v4_1_maps_windows_swimming_bathhouse.rs"]
mod v4_1_maps_windows_swimming_bathhouse;
#[path = "suite/v4_2_regional_towns_furniture_traps_basements.rs"]
mod v4_2_regional_towns_furniture_traps_basements;
#[path = "suite/v4_3_two_stage_crafting_feng_shui_architect.rs"]
mod v4_3_two_stage_crafting_feng_shui_architect;
#[path = "suite/v4_4_char_family_origins_schedules.rs"]
mod v4_4_char_family_origins_schedules;
#[path = "suite/v4_5_playtest_and_progression.rs"]
mod v4_5_playtest_and_progression;
#[path = "suite/v5_10_tutorials_and_compendium.rs"]
mod v5_10_tutorials_and_compendium;
#[path = "suite/v0_5_12_studios_stacking_skills_and_balance.rs"]
mod v0_5_12_studios_stacking_skills_and_balance;
#[path = "suite/v0_5_20_phase7_char_wizard_and_world_forge.rs"]
mod v0_5_20_phase7_char_wizard_and_world_forge;
#[path = "suite/v0_5_30_phase1_poi_and_pursuit.rs"]
mod v0_5_30_phase1_poi_and_pursuit;
#[path = "suite/v0_5_30_phase2_boards_biaoju_and_atlas.rs"]
mod v0_5_30_phase2_boards_biaoju_and_atlas;
#[path = "suite/v0_5_30_phase2_5_atlas_intel.rs"]
mod v0_5_30_phase2_5_atlas_intel;
#[path = "suite/v0_5_30_phase2_6_natural_borders_and_factions.rs"]
mod v0_5_30_phase2_6_natural_borders_and_factions;
#[path = "suite/v0_5_30_phase3_continuity_diyu_and_companions.rs"]
mod v0_5_30_phase3_continuity_diyu_and_companions;
#[path = "suite/v0_5_30_phase4_crime_alarms_and_fencing.rs"]
mod v0_5_30_phase4_crime_alarms_and_fencing;
#[path = "suite/v0_5_30_phase5_portraits_and_profile.rs"]
mod v0_5_30_phase5_portraits_and_profile;
#[path = "suite/v0_5_30_phase6_jianghu_studios_and_titles.rs"]
mod v0_5_30_phase6_jianghu_studios_and_titles;
#[path = "suite/v0_5_30_phase7_sect_arch_war_empire_ecology.rs"]
mod v0_5_30_phase7_sect_arch_war_empire_ecology;
#[path = "suite/v0_5_30_phase7_5_deep_jianghu_and_gu.rs"]
mod v0_5_30_phase7_5_deep_jianghu_and_gu;
#[path = "suite/v0_5_30_phase8_crucibles_severing_and_ascension.rs"]
mod v0_5_30_phase8_crucibles_severing_and_ascension;
#[path = "suite/v0_5_30_phase9a_heaven_continents_clans_and_raids.rs"]
mod v0_5_30_phase9a_heaven_continents_clans_and_raids;
#[path = "suite/v0_5_30_phase9b_sprites_release_and_compendium.rs"]
mod v0_5_30_phase9b_sprites_release_and_compendium;
#[path = "suite/v5_30_gear_overhaul.rs"]
mod v5_30_gear_overhaul;
#[path = "suite/v5_30_phase10_worldgen.rs"]
mod v5_30_phase10_worldgen;
#[path = "suite/v5_30_phase11_combat_and_realms.rs"]
mod v5_30_phase11_combat_and_realms;
#[path = "suite/v5_30_phase12_living_bonds.rs"]
mod v5_30_phase12_living_bonds;
#[path = "suite/v5_30_phase13_sect_commander.rs"]
mod v5_30_phase13_sect_commander;
#[path = "suite/v5_30_phase14_upper_realms_world.rs"]
mod v5_30_phase14_upper_realms_world;
#[path = "suite/v5_30_phase15_upper_realms_loops.rs"]
mod v5_30_phase15_upper_realms_loops;
#[path = "suite/v5_30_phase16_sect_frontier_and_architect.rs"]
mod v5_30_phase16_sect_frontier_and_architect;
#[path = "suite/village.rs"]
mod village;
#[path = "suite/vision.rs"]
mod vision;
