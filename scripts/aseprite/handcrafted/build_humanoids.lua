-- Generates ALL 35 unique 48x48 handcrafted humanoids, origins, NPCs, and faction units.
-- 100% pure layered Aseprite pixel art (ZERO AI generation).

local function this_dir()
  local info = debug.getinfo(1, "S")
  local src = (info and info.source or ""):gsub("^@", ""):gsub("\\", "/")
  return src:match("^(.*)/[^/]+$") or "."
end

local K = dofile(this_dir() .. "/draw_kit.lua")

local specs = {
  -- === Protagonist & 6 Playable Origins (7) ===
  {
    id = "wanderer", cloth_ramp = true,
    robe = { 14, 13, 12 }, sash = { 26, 25, 24 }, trim = { 29, 28 },
    head_ribbon = true,
    hair_hat = "topknot", face = "friendly",
    pendant = "jade", robe_style = "hanfu",
  },
  {
    id = "player_yao_beast",
    robe = { 19, 18, 16 }, sash = { 29, 28, 24 }, skin = { 31, 29 },
    hair = { 29, 28, 24 }, back_prop = "fox_tail", hair_hat = "fox_ears",
    face = "fox_snout", robe_style = "tunic", eye_col = 25,
  },
  {
    id = "player_sword_spirit", float = true, outline_glow = false,
    robe = { 15, 14, 12 }, sash = { 30, 14, 5 }, skin = { 31, 23 },
    hair = { 31, 15, 13 }, back_prop = "floating_swords",
    hair_hat = "topknot", trim = { 30, 14 }, face = "spirit_cyan",
    eye_col = 30, eye_glow = true, wide_sleeves = true,
  },
  {
    id = "player_jiangshi",
    robe = { 5, 3, 1 }, sash = { 29, 28, 24 }, skin = { 21, 19 },
    hand_col = { 21, 18 }, trim = { 29, 28 }, robe_style = "imperial",
    torso_style = "mandarin", hair_hat = "qing_cap_talisman",
    face = "undead_jade", eye_col = 26, eye_glow = true, wide_sleeves = true,
  },
  {
    id = "player_plant_spirit",
    robe = { 20, 18, 16 }, sash = { 27, 26, 25 }, skin = { 23, 21 },
    hair = { 19, 17, 16 }, robe_style = "lotus", wide_sleeves = true,
    hair_hat = "lotus_crown", face = "friendly", front_prop = "herb_sprig",
    eye_col = 17,
  },
  {
    id = "player_automaton",
    robe = { 29, 28, 10 }, sleeve = { 29, 28, 8 }, sash = { 19, 18, 16 },
    skin = { 29, 28 }, hand_col = { 29, 28 }, trim = { 29, 28 },
    robe_style = "armor", torso_style = "armor", chest_core = 30,
    hair_hat = "automaton_crest", face = "visor_cyan",
  },
  {
    id = "player_heart_demon",
    robe = { 3, 2, 1 }, sash = { 26, 25, 24 }, skin = { 13, 12 },
    back_prop = "cape_dark", robe_style = "tattered", wide_sleeves = true,
    hair_hat = "hood_dark", face = "cracked_mask",
  },

  -- === Village, Town & Trade NPCs (8) ===
  {
    id = "villager", cloth_ramp = true,
    robe = { 14, 13, 12 }, sash = { 11, 10, 8 }, boot = { 9, 8, 1 },
    hair_hat = "headband", face = "friendly", robe_style = "tunic",
  },
  {
    id = "village_elder",
    robe = { 14, 13, 12 }, sash = { 29, 28, 24 }, trim = { 29, 28 },
    wide_sleeves = true, hair_hat = "topknot_white", face = "bearded_white",
    front_prop = "walking_cane",
  },
  {
    id = "herbalist",
    robe = { 19, 18, 16 }, sash = { 28, 10, 8 }, trim = { 29, 28 },
    boot = { 10, 8, 1 }, back_prop = "herb_basket", hair_hat = "douli_hat",
    face = "friendly", front_prop = "herb_sprig",
  },
  {
    id = "blacksmith",
    robe = { 11, 9, 8 }, sleeve = { 29, 28, 24 }, sash = { 25, 24, 8 },
    boot = { 9, 8, 1 }, torso_style = "apron", hair_hat = "headband",
    face = "stern", front_prop = "forge_hammer",
  },
  {
    id = "merchant",
    robe = { 19, 18, 16 }, sash = { 29, 28, 24 }, trim = { 29, 28 },
    trim_cuffs = true, pendant = "gold", hair_hat = "merchant_cap",
    face = "jovial", front_prop = "abacus_pouch",
  },
  {
    id = "tavern_innkeeper",
    robe = { 31, 15, 13 }, sleeve = { 31, 15, 13 }, sash = { 26, 25, 24 },
    torso_style = "vest", hair_hat = "merchant_cap", face = "jovial",
    front_prop = "wine_jug",
  },
  {
    id = "wandering_physician",
    robe = { 31, 22, 20 }, sash = { 19, 18, 16 }, trim = { 20, 18 },
    wide_sleeves = true, hair_hat = "scholar_bun", face = "friendly",
    pendant = "gourd", front_prop = "medicine_gourd",
  },
  {
    id = "roving_caravan",
    robe = { 11, 10, 8 }, sash = { 26, 25, 24 }, boot = { 9, 8, 1 },
    back_prop = "pack_caravan", hair_hat = "douli_hat", face = "friendly",
    robe_style = "tunic", front_prop = "walking_cane",
  },

  -- === Sect, Monastery & Beggar NPCs (6) ===
  {
    id = "sect_disciple", cloth_ramp = true,
    robe = { 14, 13, 12 }, sash = { 6, 5, 3 }, trim = { 15, 14 },
    back_prop = "ribbon_jade", pose = "sword_seal",
    hair_hat = "topknot", face = "friendly",
  },
  {
    id = "sect_elder", cloth_ramp = true,
    robe = { 14, 13, 12 }, sash = { 29, 28, 24 }, trim = { 29, 28 },
    wide_sleeves = true, trim_cuffs = true, hair_hat = "topknot_white",
    face = "bearded_white", front_prop = "fuchen_whisk",
  },
  {
    id = "monastic_monk",
    robe = { 29, 28, 24 }, sash = { 26, 25, 24 }, torso_style = "kasaya",
    hair_hat = "bald_monk", face = "stern", front_prop = "monk_staff",
  },
  {
    id = "monastic_disciple",
    robe = { 28, 11, 9 }, sash = { 25, 24, 8 }, torso_style = "kasaya",
    hair_hat = "bald_monk", face = "friendly", robe_style = "tunic",
  },
  {
    id = "beggar_gaibang",
    robe = { 11, 9, 8 }, sash = { 10, 8, 1 }, pendant = "gourd",
    robe_style = "patched", hair_hat = "wild_hair", face = "bearded_dark",
    front_prop = "bamboo_staff",
  },
  {
    id = "beggar_disciple",
    robe = { 10, 9, 8 }, sash = { 11, 10, 8 }, pendant = "rope",
    robe_style = "patched", hair_hat = "wild_hair", face = "friendly",
    front_prop = "bamboo_staff",
  },

  -- === Court, Law, Heaven & Jianghu Factions (14) ===
  {
    id = "jade_sovereign_haotian",
    robe = { 29, 28, 24 }, sash = { 26, 25, 24 }, trim = { 31, 29 },
    wide_sleeves = true, trim_cuffs = true, robe_style = "imperial",
    back_prop = "halo_gold", hair_hat = "emperor_mian",
    face = "bearded_white", front_prop = "ruyi_scepter",
  },
  {
    id = "heavenly_enforcer",
    robe = { 29, 28, 10 }, sash = { 26, 25, 24 }, trim = { 30, 14 },
    torso_style = "armor", robe_style = "armor", chest_core = 30,
    back_prop = "cape_crimson", hair_hat = "tianbing_helm",
    face = "stern", front_prop = "halberd",
  },
  {
    id = "tianbing_soldier",
    robe = { 15, 13, 4 }, sash = { 29, 28, 24 }, trim = { 29, 28 },
    torso_style = "armor", robe_style = "armor",
    hair_hat = "tianbing_helm", face = "stern", front_prop = "spear",
  },
  {
    id = "censorate_inquisitor",
    robe = { 26, 25, 24 }, sash = { 29, 28, 24 }, trim = { 29, 28 },
    torso_style = "mandarin", robe_style = "imperial",
    hair_hat = "inquisitor_hat", face = "bearded_dark",
    front_prop = "scroll_ledger",
  },
  {
    id = "imperial_guard",
    robe = { 26, 25, 24 }, sash = { 29, 28, 24 }, trim = { 15, 13 },
    torso_style = "armor", robe_style = "armor",
    hair_hat = "guard_helm", face = "stern", front_prop = "spear",
  },
  {
    id = "constable_catcher",
    robe = { 5, 4, 2 }, sash = { 26, 25, 24 }, trim = { 26, 25 },
    robe_style = "armor", hair_hat = "constable_hat",
    face = "stern", front_prop = "iron_chains",
  },
  {
    id = "bandit_chief",
    robe = { 26, 24, 1 }, sash = { 29, 28, 24 }, torso_style = "tiger",
    robe_style = "armor", back_prop = "cape_dark",
    hair_hat = "headband", face = "scarred", front_prop = "broad_dao",
  },
  {
    id = "jackal_bandit",
    robe = { 10, 8, 1 }, sash = { 25, 24, 1 }, robe_style = "tunic",
    hair_hat = "straw_band", face = "scarred", front_prop = "broad_dao",
  },
  {
    id = "masked_cutthroat",
    robe = { 4, 2, 1 }, sash = { 25, 24, 1 }, robe_style = "tunic",
    hair_hat = "assassin_hood", face = "masked_veil",
    eye_col = 26, eye_glow = true, front_prop = "twin_daggers",
  },
  {
    id = "masked_elder_assassin",
    robe = { 3, 2, 1 }, sash = { 26, 25, 24 }, wide_sleeves = true,
    back_prop = "cape_dark", hair_hat = "assassin_hood",
    face = "porcelain_mask", front_prop = "jade_blade",
  },
  {
    id = "shadow_broker",
    robe = { 5, 3, 1 }, sash = { 28, 24, 1 }, wide_sleeves = true,
    back_prop = "cape_dark", hair_hat = "merchant_cap",
    face = "masked_veil", front_prop = "lantern_staff",
  },
  {
    id = "jianghu_impostor",
    robe = { 19, 17, 16 }, sash = { 26, 25, 24 }, back_prop = "cape_emerald",
    hair_hat = "douli_hat", face = "masked_veil", front_prop = "hip_jian",
  },
  {
    id = "sealed_ancient_cultivator", float = true,
    robe = { 13, 12, 3 }, sash = { 29, 28, 24 }, skin = { 15, 13 },
    back_prop = "aura_chains", wide_sleeves = true,
    hair_hat = "topknot_white", face = "bearded_white",
    eye_col = 30, eye_glow = true,
  },
  {
    id = "natal_soul_avatar", float = true, outline_glow = false,
    robe = { 30, 14, 5 }, sash = { 31, 30, 14 }, skin = { 31, 30 },
    hair = { 31, 30, 14 }, back_prop = "ribbon_cyan", wide_sleeves = true,
    hair_hat = "topknot", trim = { 31, 30 }, face = "spirit_cyan",
    eye_col = 31, eye_glow = true,
  },
}

local only = app.params and app.params.only
local built = 0
for _, spec in ipairs(specs) do
  if not only or only == "" or only == spec.id then
    K.draw_humanoid(spec)
    built = built + 1
  end
end
print(string.format("BUILT %d HANDCRAFTED HUMANOID SPRITES.", built))
