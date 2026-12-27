extends Node
## Zero-bloat procedural Wuxia audio & ambience engine for Xianlu.
## Pairs a Rust 32 kHz stereo traditional Chinese soundtrack synthesizer (guqin, guzheng,
## xiao/dizi flutes, silk pad, bianzhong/bianqing bells, muyu/bo-gu, stereo hall reverb)
## with dual-deck crossfading, Karplus-Strong fractional-delay guqin SFX, material footsteps,
## layered combat foley, and seamless equal-power looping biome/weather ambient beds.

const MIX_RATE := 22050
const SFX_VOL_DB := [-80.0, -14.0, -6.0, 0.0]
const AMB_VOL_DB := [-80.0, -24.0, -16.0, -9.0]
const MUSIC_VOL_DB := [-80.0, -18.0, -11.0, -5.0]
const CROSSFADE_SECS := 1.8
const COMBAT_HOLD_SECS := 8.0
const ALL_MOODS := ["title", "peaceful", "wilderness", "sect", "dungeon", "celestial", "combat", "inn", "boss"]
const PAN_ROTATION := [-45, 0, 45]

var sim: XianluSim
var mods_dir := ""
var _owned_sim: XianluSim

var amb_streams: Dictionary = {}
var mood_tracks: Dictionary = {}
var _music_path_cache: Dictionary = {}
var _sfx_cache: Dictionary = {}
const MAX_SFX_CACHE := 80
var _sfx_cache_lru: Array[String] = []
var _variant_cursor: Dictionary = {}
var _cue_last_ms: Dictionary = {}
var _last_vfx_motif_ms := -10000
var _accent_cursor := 0

var players: Array[AudioStreamPlayer] = []
var amb_base_player: AudioStreamPlayer
var amb_weather_player: AudioStreamPlayer
var amb_accent_player: AudioStreamPlayer
var music_player: AudioStreamPlayer
var music_player_alt: AudioStreamPlayer

var sfx_level := 2
var ambience_level := 2
var music_level := 2
var master_pct := 100
var sfx_pct := 70
var ambience_pct := 70
var music_pct := 70
var user_muted := false
var focus_muted := false
var force_muted := false
var muted := false
var next_player := 0

var _active_mood := "title"
var _playing_mood := ""
var _active_biome := ""
var _active_tod := "day"
var _active_in_ow := false
var _deck_idx := 0
var _xfade_t := 0.0
var _xfading := false
var _xfade_from_db := -48.0
var _combat_hold_t := 0.0
var _boss_hold_t := 0.0
var _active_amb_key := ""
var _active_weather_key := ""
var _last_amb_state := ""
var _amb_t := 0.0
var _accent_timer := 6.5
var _rng := RandomNumberGenerator.new()


func _ready() -> void:
	_rng.seed = 20260530
	for _i in 12:
		var p := AudioStreamPlayer.new()
		add_child(p)
		players.append(p)
	amb_base_player = AudioStreamPlayer.new()
	add_child(amb_base_player)
	amb_weather_player = AudioStreamPlayer.new()
	add_child(amb_weather_player)
	amb_accent_player = AudioStreamPlayer.new()
	add_child(amb_accent_player)
	music_player = AudioStreamPlayer.new()
	add_child(music_player)
	music_player_alt = AudioStreamPlayer.new()
	add_child(music_player_alt)
	set_process(false)


func _exit_tree() -> void:
	cleanup_refs()


func cleanup_refs() -> void:
	set_process(false)
	for p in players:
		if p != null:
			p.stop()
			p.stream = null
	if amb_base_player != null:
		amb_base_player.stop()
		amb_base_player.stream = null
	if amb_weather_player != null:
		amb_weather_player.stop()
		amb_weather_player.stream = null
	if amb_accent_player != null:
		amb_accent_player.stop()
		amb_accent_player.stream = null
	if music_player != null:
		music_player.stop()
		music_player.stream = null
	if music_player_alt != null:
		music_player_alt.stop()
		music_player_alt.stream = null
	amb_streams.clear()
	mood_tracks.clear()
	_music_path_cache.clear()
	_sfx_cache.clear()
	_sfx_cache_lru.clear()
	_variant_cursor.clear()
	_cue_last_ms.clear()
	_last_vfx_motif_ms = -10000
	_accent_cursor = 0
	sim = null
	_owned_sim = null
	_active_amb_key = ""
	_active_weather_key = ""
	_active_biome = ""
	_active_tod = "day"
	_active_in_ow = false
	_last_amb_state = ""
	_playing_mood = ""
	_xfading = false
	_combat_hold_t = 0.0


func set_volume_level(level: int, p_force_mute := false) -> void:
	set_audio_levels(level, ambience_level, music_level, p_force_mute)


func _pct_to_db(pct: int, max_db: float) -> float:
	var eff := float(clampi(pct, 0, 100)) * (float(clampi(master_pct, 0, 100)) / 100.0) / 100.0
	if eff <= 0.001:
		return -80.0
	return max_db + linear_to_db(eff)


func _sfx_db() -> float:
	return _pct_to_db(sfx_pct, 0.0)


func _amb_db() -> float:
	return _pct_to_db(ambience_pct, -9.0)


func _music_db() -> float:
	return _pct_to_db(music_pct, -5.0)


func _apply_live_audio_state() -> void:
	var hard_mute := force_muted or user_muted or focus_muted or master_pct <= 0
	muted = hard_mute or sfx_pct <= 0
	var amb_active := (not hard_mute) and ambience_pct > 0
	var music_active := (not hard_mute) and music_pct > 0
	if amb_base_player != null:
		if not amb_active:
			amb_base_player.stop()
		else:
			amb_base_player.volume_db = _amb_db()
			if _active_amb_key != "" and not amb_base_player.playing:
				_apply_amb_base(_active_amb_key)
	if amb_weather_player != null:
		if not amb_active:
			amb_weather_player.stop()
		else:
			amb_weather_player.volume_db = _weather_vol_db(_active_weather_key)
			if _active_weather_key != "" and not amb_weather_player.playing:
				_apply_amb_weather(_active_weather_key)
	if amb_accent_player != null and not amb_active:
		amb_accent_player.stop()
	set_process(amb_active or music_active)
	if music_player != null and music_player_alt != null:
		if not music_active:
			music_player.stop()
			music_player_alt.stop()
			_xfading = false
			_playing_mood = ""
		else:
			var active_deck := music_player if _deck_idx == 0 else music_player_alt
			if _playing_mood == _active_mood and active_deck.playing and not _xfading:
				active_deck.volume_db = _music_db()
			elif _active_mood != "":
				_begin_music_crossfade(_active_mood)


func set_audio_percentages(
	p_master: int,
	p_sfx: int,
	p_amb: int,
	p_music: int,
	p_user_muted := false,
	p_force_mute := false,
) -> void:
	master_pct = clampi(p_master, 0, 100)
	sfx_pct = clampi(p_sfx, 0, 100)
	ambience_pct = clampi(p_amb, 0, 100)
	music_pct = clampi(p_music, 0, 100)
	sfx_level = 0 if sfx_pct <= 0 else (1 if sfx_pct < 50 else (2 if sfx_pct < 85 else 3))
	ambience_level = 0 if ambience_pct <= 0 else (1 if ambience_pct < 50 else (2 if ambience_pct < 85 else 3))
	music_level = 0 if music_pct <= 0 else (1 if music_pct < 50 else (2 if music_pct < 85 else 3))
	user_muted = p_user_muted
	force_muted = p_force_mute
	_apply_live_audio_state()


func set_focus_muted(on: bool) -> void:
	if focus_muted == on:
		return
	focus_muted = on
	_apply_live_audio_state()


func play_test_cue() -> void:
	play_cue("quest_chime", 0.0)


func set_audio_levels(p_sfx: int, p_amb: int, p_music: int, p_force_mute := false) -> void:
	var map_pct := [0, 35, 70, 100]
	set_audio_percentages(
		master_pct,
		map_pct[clampi(p_sfx, 0, 3)],
		map_pct[clampi(p_amb, 0, 3)],
		map_pct[clampi(p_music, 0, 3)],
		user_muted,
		p_force_mute,
	)


func _quantize_pan(pan: float) -> int:
	if pan <= -0.18:
		return -45
	if pan >= 0.18:
		return 45
	return 0


func _ensure_sfx_wav(cue: String, variant: int, _pan_bucket: int) -> AudioStreamWAV:
	# Deduplicate stereo SFX across pan buckets (single centered PCM buffer per cue/variant).
	var key := "%s|%d|0" % [cue, variant]
	if _sfx_cache.has(key):
		var old_i := _sfx_cache_lru.find(key)
		if old_i >= 0:
			_sfx_cache_lru.remove_at(old_i)
		_sfx_cache_lru.append(key)
		return _sfx_cache[key]
	var s := _get_synth_sim()
	if s == null:
		return null
	var rate: int = s.sfx_sample_rate()
	var pcm: PackedByteArray = s.synth_sfx_pcm(cue, variant, 0)
	if pcm.size() < 4 or pcm.size() % 4 != 0:
		return null
	var wav := AudioStreamWAV.new()
	wav.format = AudioStreamWAV.FORMAT_16_BITS
	wav.mix_rate = rate
	wav.stereo = true
	wav.data = pcm
	_sfx_cache[key] = wav
	_sfx_cache_lru.append(key)
	while _sfx_cache_lru.size() > MAX_SFX_CACHE:
		var evict_k: String = _sfx_cache_lru.pop_front()
		_sfx_cache.erase(evict_k)
	return wav


func play_cue(cue: String, pan: float = 0.0) -> void:
	if muted or players.is_empty():
		return
	var now_ms := Time.get_ticks_msec()
	if cue == "technique" and now_ms - _last_vfx_motif_ms < 180:
		return
	var min_gap := 0
	if cue.begins_with("step") or cue == "ui_click":
		min_gap = 35
	elif cue.begins_with("vfx_") or cue.begins_with("impact_"):
		min_gap = 45
	if min_gap > 0 and _cue_last_ms.has(cue) and now_ms - int(_cue_last_ms[cue]) < min_gap:
		return
	_cue_last_ms[cue] = now_ms

	var s := _get_synth_sim()
	if s == null:
		return
	var vcount := maxi(1, int(s.sfx_variant_count(cue)))
	var v := int(_variant_cursor.get(cue, 0)) % vcount
	_variant_cursor[cue] = (v + 1) % vcount
	var pan_bucket := _quantize_pan(pan)
	var wav := _ensure_sfx_wav(cue, v, pan_bucket)
	if wav == null:
		return
	var p := players[next_player % players.size()]
	next_player += 1
	p.stream = wav
	p.volume_db = _sfx_db()
	if cue.begins_with("step") or cue in ["hit", "blade_slash", "pickup", "craft", "potion", "door"]:
		p.pitch_scale = _rng.randf_range(0.97, 1.03)
	elif cue in ["coin", "ui_open", "scroll_read", "meditate", "array_hum", "quest_chime"] or cue.begins_with("vfx_"):
		p.pitch_scale = _rng.randf_range(0.985, 1.015)
	else:
		p.pitch_scale = 1.0
	p.play()


func play_vfx_events(events: Array, player_tile: Vector2i) -> void:
	if muted or events.is_empty():
		return
	var seen_motifs := {}
	var now_ms := Time.get_ticks_msec()
	for raw in events:
		if not (raw is Dictionary):
			continue
		var ev: Dictionary = raw
		var kind := str(ev.get("kind", ""))
		match kind:
			"beam", "cell_burst":
				var motif := str(ev.get("motif", ""))
				var cue := ""
				match motif:
					"sword_crescent", "sword_beam": cue = "vfx_sword_crescent"
					"jagged_lightning", "thunder_bolt": cue = "vfx_jagged_lightning"
					"flame_wave", "fire_burst": cue = "vfx_flame_wave"
					"frost_lance": cue = "vfx_frost_lance"
					"lotus_bloom", "petal_swirl": cue = "vfx_lotus_bloom"
					"blood_slash": cue = "vfx_blood_slash"
					"ink_seal": cue = "vfx_ink_seal"
					"phantom_dash": cue = "vfx_phantom_dash"
					"void_shockwave", "soul_ring": cue = "vfx_void_shockwave"
					"earth_crack": cue = "vfx_earth_crack"
					"water_splash": cue = "impact_water"
					"clapper_ripple": cue = "storyteller_clapper"
					"core_condense": cue = "core_condense"
					"biguan_chime": cue = "biguan_chime"
					"reverse_qi_surge": cue = "reverse_qi_surge"
					"face_glance": cue = "face_glance"
					"mask_shatter": cue = "mask_shatter"
					"blood_oath_bell": cue = "blood_oath_bell"
					"weiqi_stone_clack": cue = "weiqi_stone_clack"
					"guqin_moonlight_chord": cue = "guqin_moonlight_chord"
					"festival_lantern_chime": cue = "festival_lantern_chime"
				if cue != "" and not seen_motifs.has(cue):
					seen_motifs[cue] = true
					var tx := int(ev.get("cx", ev.get("to_x", player_tile.x)))
					var pan := clampf(float(tx - player_tile.x) / 6.0, -0.65, 0.65)
					if cue.begins_with("vfx_"):
						_last_vfx_motif_ms = now_ms
					play_cue(cue, pan)
			"afterimage":
				if not seen_motifs.has("vfx_phantom_dash"):
					seen_motifs["vfx_phantom_dash"] = true
					var tx := int(ev.get("to_x", player_tile.x))
					var pan := clampf(float(tx - player_tile.x) / 6.0, -0.65, 0.65)
					_last_vfx_motif_ms = now_ms
					play_cue("vfx_phantom_dash", pan)
			"slide":
				var imp := str(ev.get("impact", ""))
				if imp in ["jar_shatter", "stool_crash"]:
					var tx := int(ev.get("to_x", player_tile.x))
					var pan := clampf(float(tx - player_tile.x) / 6.0, -0.65, 0.65)
					play_cue(imp, pan)
				elif imp in ["door", "wall", "water", "fire"]:
					var tx := int(ev.get("to_x", player_tile.x))
					var pan := clampf(float(tx - player_tile.x) / 6.0, -0.65, 0.65)
					play_cue("impact_" + imp, pan)
			"tribulation_pillar":
				var px := int(ev.get("x", player_tile.x))
				var pan := clampf(float(px - player_tile.x) / 6.0, -0.65, 0.65)
				play_cue("tribulation", pan)
			"ink_slash_seal":
				var ix := int(ev.get("x", player_tile.x))
				var pan := clampf(float(ix - player_tile.x) / 6.0, -0.65, 0.65)
				play_cue("ink_finisher", pan)


func update_ambience(biome: String, weather_id: String, time_of_day: String, in_overworld: bool, is_playing: bool, tension: int = 0) -> void:
	if tension >= 3 and is_playing:
		_boss_hold_t = COMBAT_HOLD_SECS
		_combat_hold_t = COMBAT_HOLD_SECS
	elif tension >= 2 and is_playing:
		_combat_hold_t = COMBAT_HOLD_SECS
	var effective_boss := is_playing and (tension >= 3 or _boss_hold_t > 0.0)
	var effective_combat := is_playing and (tension >= 2 or _combat_hold_t > 0.0)
	var effective_inn := is_playing and not in_overworld and tension == -1 and not effective_combat
	var state_key := "%s|%s|%s|%d|%d|%d|%d|%d" % [biome, weather_id, time_of_day, int(in_overworld), int(is_playing), int(effective_combat), int(effective_boss), int(effective_inn)]
	if state_key == _last_amb_state:
		return
	_last_amb_state = state_key

	var low_b := biome.to_lower()
	var low_w := weather_id.to_lower()
	_active_biome = low_b
	_active_tod = time_of_day.to_lower()
	_active_in_ow = in_overworld
	var next_amb := "amb_wind"
	var next_mood := "wilderness"

	if not is_playing:
		next_amb = "amb_wind"
		next_mood = "title"
	elif low_b.contains("heaven") or low_b.contains("celestial") or low_b.contains("immortal") or low_b.contains("cloud_sea") or low_b.contains("peach"):
		next_amb = "amb_celestial"
		next_mood = "celestial"
	elif low_b.contains("diyu") or low_b.contains("dungeon") or low_b.contains("cave") or low_b.contains("crypt") or low_b.contains("tomb") or low_b.contains("ruin"):
		next_amb = "amb_cavern"
		next_mood = "dungeon"
	elif not in_overworld and (low_b.contains("sect") or low_b.contains("dongfu") or low_b.contains("monastery") or low_b.contains("temple")):
		next_amb = "amb_town"
		next_mood = "sect"
	elif not in_overworld and (low_b.contains("village") or low_b.contains("market") or low_b.contains("capital") or low_b.contains("town") or low_b.contains("palace") or low_b.contains("auction")):
		next_amb = "amb_town"
		next_mood = "peaceful"
	else:
		next_amb = "amb_wind"
		next_mood = "wilderness"

	if effective_boss:
		next_mood = "boss"
	elif effective_combat:
		next_mood = "combat"
	elif effective_inn:
		next_mood = "inn"
		next_amb = "amb_town"

	_active_amb_key = next_amb
	_active_mood = next_mood

	var next_weather := ""
	if is_playing and not in_overworld:
		if low_w in ["rainstorm", "thunderstorm", "blizzard", "sandstorm", "spirit_mist"]:
			next_weather = low_w
	elif is_playing and low_w in ["rainstorm", "thunderstorm", "blizzard", "sandstorm"]:
		next_weather = low_w
	_active_weather_key = next_weather

	if not force_muted and ambience_level > 0:
		_apply_amb_base(next_amb)
		_apply_amb_weather(next_weather)
	if not force_muted and music_level > 0:
		_begin_music_crossfade(_active_mood)


func _weather_vol_db(w_key: String) -> float:
	var base := _amb_db()
	if w_key == "spirit_mist":
		return base - 8.0
	if w_key == "thunderstorm":
		return base + 2.0
	return base


func _weather_pitch_base(w_key: String) -> float:
	if w_key == "blizzard":
		return 0.80
	if w_key == "sandstorm":
		return 0.72
	return 1.0


func _apply_amb_base(amb_key: String) -> void:
	if amb_base_player == null:
		return
	var target_stream: AudioStreamWAV = _ensure_amb_stream(amb_key)
	if target_stream == null:
		amb_base_player.stop()
		return
	amb_base_player.volume_db = _amb_db()
	if amb_base_player.stream != target_stream or not amb_base_player.playing:
		amb_base_player.stream = target_stream
		amb_base_player.play()


func _apply_amb_weather(w_key: String) -> void:
	if amb_weather_player == null:
		return
	if w_key == "":
		amb_weather_player.stop()
		return
	var target_stream: AudioStreamWAV = _ensure_amb_stream("amb_rain")
	if target_stream == null:
		amb_weather_player.stop()
		return
	amb_weather_player.volume_db = _weather_vol_db(w_key)
	if amb_weather_player.stream != target_stream or not amb_weather_player.playing:
		amb_weather_player.stream = target_stream
		amb_weather_player.pitch_scale = _weather_pitch_base(w_key)
		amb_weather_player.play()


func _process(delta: float) -> void:
	if force_muted or user_muted or focus_muted or master_pct <= 0:
		return
	if ambience_pct > 0:
		_amb_t += delta
		var swell := sin(_amb_t * 0.27) * 0.9 + sin(_amb_t * 0.13 + 1.1) * 0.5
		if amb_base_player != null and amb_base_player.playing:
			amb_base_player.volume_db = _amb_db() + swell
			amb_base_player.pitch_scale = 1.0 + sin(_amb_t * 0.19) * 0.025
		if amb_weather_player != null and amb_weather_player.playing:
			var gust := sin(_amb_t * 0.31 + 0.7) * 1.1 + sin(_amb_t * 0.17) * 0.5
			amb_weather_player.volume_db = _weather_vol_db(_active_weather_key) + gust
			amb_weather_player.pitch_scale = _weather_pitch_base(_active_weather_key) * (1.0 + sin(_amb_t * 0.23) * 0.02)
		if amb_accent_player != null and not amb_accent_player.playing and _active_amb_key != "":
			_accent_timer -= delta
			if _accent_timer <= 0.0:
				_play_ambient_accent(_active_amb_key)
				_accent_timer = _rng.randf_range(9.0, 18.0)

	if music_pct > 0 and music_player != null and music_player_alt != null:
		if _combat_hold_t > 0.0:
			_combat_hold_t = maxf(0.0, _combat_hold_t - delta)
		if _boss_hold_t > 0.0:
			_boss_hold_t = maxf(0.0, _boss_hold_t - delta)
		if _xfading:
			_xfade_t += delta
			var u := clampf(_xfade_t / CROSSFADE_SECS, 0.0, 1.0)
			var target_db := _music_db()
			var in_deck := music_player if _deck_idx == 0 else music_player_alt
			var out_deck := music_player_alt if _deck_idx == 0 else music_player
			# Smooth cosine-weighted crossfade curve (avoids mid-fade dip).
			in_deck.volume_db = lerpf(-48.0, target_db, sin(u * PI * 0.5))
			out_deck.volume_db = lerpf(_xfade_from_db, -48.0, 1.0 - cos(u * PI * 0.5))
			if u >= 1.0:
				out_deck.stop()
				out_deck.stream = null
				in_deck.volume_db = target_db
				_xfading = false
				_evict_unused_mood_tracks(_playing_mood)
		else:
			var cur_deck := music_player if _deck_idx == 0 else music_player_alt
			if _playing_mood != _active_mood:
				_begin_music_crossfade(_active_mood)
			elif _active_mood != "" and not cur_deck.playing:
				_begin_music_crossfade(_active_mood)


func _get_synth_sim() -> XianluSim:
	if sim != null:
		_owned_sim = null
		return sim
	if _owned_sim == null:
		_owned_sim = XianluSim.new()
	return _owned_sim


func _evict_unused_mood_tracks(keep_mood: String, also_keep := "") -> void:
	var drop_keys: Array[String] = []
	for k in mood_tracks.keys():
		var ks := str(k)
		if ks != keep_mood and ks != also_keep:
			drop_keys.append(ks)
	for dk in drop_keys:
		mood_tracks.erase(dk)


func _resolve_music_file(mood: String) -> String:
	if _music_path_cache.has(mood):
		return str(_music_path_cache[mood])
	var roots: Array[String] = []
	if mods_dir != "":
		roots.append(mods_dir)
	var res_root := ProjectSettings.globalize_path("res://")
	roots.append(res_root.path_join("mods").simplify_path())
	roots.append(OS.get_executable_path().get_base_dir().path_join("mods").simplify_path())
	roots.append(res_root.path_join("../../mods").simplify_path())

	var exts: Array[String] = ["ogg", "mp3", "wav"]
	var checked_roots: Array[String] = []
	for root_dir in roots:
		if root_dir == "" or checked_roots.has(root_dir) or not DirAccess.dir_exists_absolute(root_dir):
			continue
		checked_roots.append(root_dir)
		# Check user mod overrides first (sorted deterministically, skipping core).
		var d := DirAccess.open(root_dir)
		if d != null:
			var submods: Array[String] = []
			d.list_dir_begin()
			var entry: String = d.get_next()
			while entry != "":
				if d.current_is_dir() and not entry.begins_with(".") and entry != "core":
					submods.append(entry)
				entry = d.get_next()
			d.list_dir_end()
			submods.sort()
			for sub in submods:
				for ext in exts:
					var cand := root_dir.path_join(sub).path_join("music").path_join("%s.%s" % [mood, ext])
					if FileAccess.file_exists(cand):
						_music_path_cache[mood] = cand
						return cand
		# Fall back to base core music folder.
		for ext in exts:
			var core_cand := root_dir.path_join("core").path_join("music").path_join("%s.%s" % [mood, ext])
			if FileAccess.file_exists(core_cand):
				_music_path_cache[mood] = core_cand
				return core_cand
	_music_path_cache[mood] = ""
	return ""


func _load_external_music_stream(path: String) -> AudioStream:
	var lower := path.to_lower()
	if lower.ends_with(".ogg"):
		var ogg := AudioStreamOggVorbis.load_from_file(path)
		if ogg != null:
			ogg.loop = true
			return ogg
	elif lower.ends_with(".mp3"):
		var mp3 := AudioStreamMP3.load_from_file(path)
		if mp3 != null:
			mp3.loop = true
			return mp3
	elif lower.ends_with(".wav"):
		var wav := AudioStreamWAV.load_from_file(path)
		if wav != null:
			wav.loop_mode = AudioStreamWAV.LOOP_FORWARD
			return wav
	return null


func _ensure_mood_track(mood: String) -> AudioStream:
	if mood_tracks.has(mood):
		return mood_tracks[mood] as AudioStream
	var ext_path := _resolve_music_file(mood)
	if ext_path != "":
		var ext_stream := _load_external_music_stream(ext_path)
		if ext_stream != null:
			mood_tracks[mood] = ext_stream
			return ext_stream
	var s := _get_synth_sim()
	if s == null:
		return null
	var rate: int = s.music_sample_rate()
	var pcm: PackedByteArray = s.synth_music_track_pcm(mood)
	if pcm.size() < 4 or pcm.size() % 4 != 0:
		return null
	var frames := pcm.size() / 4
	var wav := AudioStreamWAV.new()
	wav.format = AudioStreamWAV.FORMAT_16_BITS
	wav.mix_rate = rate
	wav.stereo = true
	wav.data = pcm
	wav.loop_mode = AudioStreamWAV.LOOP_FORWARD
	wav.loop_begin = 0
	wav.loop_end = frames
	mood_tracks[mood] = wav
	return wav


func _begin_music_crossfade(mood: String) -> void:
	if music_player == null or music_player_alt == null or force_muted or music_level <= 0:
		return
	var target_stream := _ensure_mood_track(mood)
	if target_stream == null:
		return
	var cur_deck := music_player if _deck_idx == 0 else music_player_alt
	if _playing_mood == mood and cur_deck.stream == target_stream and cur_deck.playing:
		return
	var target_db := _music_db()
	if not cur_deck.playing:
		cur_deck.stream = target_stream
		cur_deck.volume_db = target_db
		cur_deck.play()
		_playing_mood = mood
		_xfading = false
		_evict_unused_mood_tracks(mood)
		return
	var prev_mood := _playing_mood
	_xfade_from_db = cur_deck.volume_db
	_deck_idx = 1 - _deck_idx
	var next_deck := music_player if _deck_idx == 0 else music_player_alt
	next_deck.stream = target_stream
	next_deck.volume_db = -48.0
	next_deck.play()
	_playing_mood = mood
	_xfade_t = 0.0
	_xfading = true
	_evict_unused_mood_tracks(mood, prev_mood)


func _choose_ambient_accent(amb_key: String, weather_key: String, mood: String, tod: String) -> String:
	if weather_key == "thunderstorm":
		return "acc_distant_thunder"
	if amb_key == "amb_cavern":
		return "acc_cavern_drip"
	if amb_key == "amb_celestial":
		return "acc_celestial_chime"
	if mood == "sect":
		return "acc_temple_bell" if (_accent_cursor % 2 == 0) else "acc_bamboo_chime"
	if mood == "peaceful":
		return "acc_hearth_crackle" if (tod == "night" or tod == "dusk") else "acc_bamboo_chime"
	return "acc_night_owl" if (tod == "night" or tod == "dusk") else "acc_crane_call"


func _play_ambient_accent(amb_key: String) -> void:
	var ak := _choose_ambient_accent(amb_key, _active_weather_key, _active_mood, _active_tod)
	var pan_bucket: int = PAN_ROTATION[_accent_cursor % PAN_ROTATION.size()]
	_accent_cursor += 1
	var wav := _ensure_sfx_wav(ak, 0, pan_bucket)
	if wav == null:
		return
	amb_accent_player.stream = wav
	amb_accent_player.volume_db = _amb_db() - 4.0 + _rng.randf_range(-2.0, 1.0)
	amb_accent_player.pitch_scale = _rng.randf_range(0.96, 1.04)
	amb_accent_player.play()


# ---------------------------------------------------------------------------
# Ambient bed stream builder (on-demand equal-power looping PCM)
# ---------------------------------------------------------------------------

func _ensure_amb_stream(key: String) -> AudioStreamWAV:
	if amb_streams.has(key):
		return amb_streams[key]
	var wav: AudioStreamWAV = null
	match key:
		"amb_wind":
			# Warm silky 2-pole low-pass mountain breeze (no drone)
			wav = _synth_loop_bed(4.5, 0.042, 0.028, 0.14, 0.0, 0.0, 0.0, 101, false)
		"amb_town":
			# Soft airy courtyard bed (zero buzzy sine drone)
			wav = _synth_loop_bed(4.5, 0.060, 0.038, 0.075, 0.0, 0.0, 0.0, 202, false)
		"amb_cavern":
			# Deep quiet subterranean air with whisper-soft sub warmth
			wav = _synth_loop_bed(4.5, 0.026, 0.018, 0.11, 55.0, 0.0, 0.010, 303, false)
		"amb_celestial":
			# Delicate cloud-sea air with exact-cycle crystalline fifth shimmer
			wav = _synth_loop_bed(4.5, 0.036, 0.024, 0.09, 293.66, 440.0, 0.014, 404, false)
		"amb_rain":
			# Smooth rain patter with scattered soft water-drop micro-transients
			wav = _synth_loop_bed(4.5, 0.105, 0.065, 0.34, 0.0, 0.0, 0.0, 505, true)
	if wav != null:
		amb_streams[key] = wav
	return wav


# ---------------------------------------------------------------------------
# Ambient bed loop primitives (pure deterministic PCM -> AudioStreamWAV)
# ---------------------------------------------------------------------------

func _pack_wav(samples: PackedFloat32Array, loop_on := false) -> AudioStreamWAV:
	var n := samples.size()
	var data := PackedByteArray()
	data.resize(n * 2)
	for i in n:
		var v := clampf(samples[i], -1.0, 1.0)
		var s := clampi(int(v * 32767.0), -32768, 32767)
		data[i * 2] = s & 0xff
		data[i * 2 + 1] = (s >> 8) & 0xff
	var wav := AudioStreamWAV.new()
	wav.format = AudioStreamWAV.FORMAT_16_BITS
	wav.mix_rate = MIX_RATE
	wav.stereo = false
	wav.data = data
	if loop_on:
		wav.loop_mode = AudioStreamWAV.LOOP_FORWARD
		wav.loop_begin = 0
		wav.loop_end = n
	return wav



func _synth_loop_bed(
	dur: float,
	lp1_alpha: float,
	lp2_alpha: float,
	noise_amp: float,
	drone_f1: float,
	drone_f2: float,
	drone_amp: float,
	seed_init: int,
	add_drops: bool
) -> AudioStreamWAV:
	var n := maxi(1024, int(MIX_RATE * dur))
	var xfade := mini(int(MIX_RATE * 0.60), n / 4)
	var total := n + xfade
	var raw := PackedFloat32Array()
	raw.resize(total)
	var sv := seed_init
	var lp1 := 0.0
	var lp2 := 0.0
	# Snap drone frequencies to exact integer cycles over `dur` so the loop phase never jumps.
	var cyc_f1 := (roundf(drone_f1 * dur) / dur) if drone_f1 > 0.0 else 0.0
	var cyc_f2 := (roundf(drone_f2 * dur) / dur) if drone_f2 > 0.0 else 0.0
	for i in total:
		var sec := float(i) / float(MIX_RATE)
		sv = (sv * 1103515245 + 12345) & 0x7fffffff
		var nz := (float(sv % 2000) / 1000.0) - 1.0
		lp1 = lerpf(lp1, nz, lp1_alpha)
		lp2 = lerpf(lp2, lp1, lp2_alpha)
		var s := lp2 * noise_amp
		if add_drops and (i % 733) < 28:
			var dt := float(i % 733) / 28.0
			var drop_gate := ((sv >> 8) % 100) < 35
			if drop_gate:
				s += nz * (1.0 - dt) * 0.032
		if cyc_f1 > 0.0 and drone_amp > 0.0:
			s += sin(TAU * cyc_f1 * sec) * drone_amp
		if cyc_f2 > 0.0 and drone_amp > 0.0:
			s += sin(TAU * cyc_f2 * sec) * (drone_amp * 0.72)
		raw[i] = s
	# Equal-power cosine/sine crossfade tail into head for flat RMS loudness across the seam.
	var looped := PackedFloat32Array()
	looped.resize(n)
	for i in n:
		looped[i] = raw[i]
	for k in xfade:
		var ang := (float(k) / float(xfade)) * (PI * 0.5)
		looped[k] = raw[n + k] * cos(ang) + raw[k] * sin(ang)
	return _pack_wav(looped, true)
