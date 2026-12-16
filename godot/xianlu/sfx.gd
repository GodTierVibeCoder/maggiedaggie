extends Node
## Zero-bloat procedural synthesizer for Xianlu SFX (synthesizes short 16-bit PCM tones in RAM; 0 KB audio assets).

const MIX_RATE := 22050
const VOL_DB := [-80.0, -14.0, -6.0, 0.0]

var streams := {}
var players: Array[AudioStreamPlayer] = []
var volume_level := 2
var muted := false
var next_player := 0
var _built := false


func _ready() -> void:
	for i in 4:
		var p := AudioStreamPlayer.new()
		add_child(p)
		players.append(p)


func set_volume_level(level: int, force_mute := false) -> void:
	volume_level = clampi(level, 0, VOL_DB.size() - 1)
	muted = force_mute or volume_level == 0


func play_cue(cue: String) -> void:
	if muted or players.is_empty():
		return
	if not _built:
		_built = true
		_build_streams()
	if not streams.has(cue):
		return
	var p := players[next_player % players.size()]
	next_player += 1
	p.stream = streams[cue]
	p.volume_db = VOL_DB[volume_level]
	p.play()


func _build_streams() -> void:
	streams["step"] = _synth_tone(150.0, 110.0, 0.04, 0.18, "noise_mix")
	streams["ui_click"] = _synth_tone(640.0, 820.0, 0.04, 0.22, "sine")
	streams["ui_open"] = _synth_tone(420.0, 620.0, 0.07, 0.24, "sine")
	streams["coin"] = _synth_chime([980.0, 1320.0], 0.14, 0.30)
	streams["pickup"] = _synth_tone(520.0, 780.0, 0.08, 0.26, "sine")
	streams["hit"] = _synth_tone(190.0, 75.0, 0.10, 0.42, "square_noise")
	streams["technique"] = _synth_tone(320.0, 960.0, 0.18, 0.32, "sine")
	streams["meditate"] = _synth_chime([330.0, 495.0, 660.0], 0.26, 0.20)
	streams["breakthrough"] = _synth_chime([440.0, 660.0, 880.0, 1320.0], 0.42, 0.36)
	streams["tribulation"] = _synth_tone(140.0, 45.0, 0.38, 0.48, "square_noise")
	streams["danger"] = _synth_tone(260.0, 140.0, 0.22, 0.40, "square")


func _synth_tone(f0: float, f1: float, dur: float, amp: float, shape: String) -> AudioStreamWAV:
	var n := int(MIX_RATE * dur)
	var data := PackedByteArray()
	data.resize(n * 2)
	var phase := 0.0
	var seed_val := 1337
	for i in n:
		var t := float(i) / float(maxi(n, 1))
		var freq := lerpf(f0, f1, t)
		phase += TAU * freq / float(MIX_RATE)
		var env := (1.0 - t) * minf(t * 14.0, 1.0)
		var sample := 0.0
		if shape == "sine":
			sample = sin(phase)
		elif shape == "square":
			sample = 1.0 if sin(phase) >= 0.0 else -1.0
		else:
			seed_val = (seed_val * 1103515245 + 12345) & 0x7fffffff
			var noise := (float(seed_val % 2000) / 1000.0) - 1.0
			var tone := (1.0 if sin(phase) >= 0.0 else -1.0) if shape == "square_noise" else sin(phase)
			sample = tone * 0.55 + noise * 0.45
		var s := clampi(int(sample * env * amp * 32767.0), -32768, 32767)
		data[i * 2] = s & 0xff
		data[i * 2 + 1] = (s >> 8) & 0xff
	var wav := AudioStreamWAV.new()
	wav.format = AudioStreamWAV.FORMAT_16_BITS
	wav.mix_rate = MIX_RATE
	wav.stereo = false
	wav.data = data
	return wav


func _synth_chime(freqs: Array, dur: float, amp: float) -> AudioStreamWAV:
	var n := int(MIX_RATE * dur)
	var data := PackedByteArray()
	data.resize(n * 2)
	for i in n:
		var sec := float(i) / float(MIX_RATE)
		var t := float(i) / float(maxi(n, 1))
		var env := (1.0 - t) * minf(t * 18.0, 1.0)
		var sum := 0.0
		for f in freqs:
			sum += sin(TAU * float(f) * sec)
		var sample := sum / float(maxi(freqs.size(), 1))
		var s := clampi(int(sample * env * amp * 32767.0), -32768, 32767)
		data[i * 2] = s & 0xff
		data[i * 2 + 1] = (s >> 8) & 0xff
	var wav := AudioStreamWAV.new()
	wav.format = AudioStreamWAV.FORMAT_16_BITS
	wav.mix_rate = MIX_RATE
	wav.stereo = false
	wav.data = data
	return wav
