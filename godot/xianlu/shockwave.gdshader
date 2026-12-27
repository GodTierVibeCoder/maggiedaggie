shader_type canvas_item;

// Subtle 2D annular distortion rings for high-tier skills, breakthroughs, and tribulations.
// Runs strictly below UiLayer on a full-rect ColorRect that stays hidden when ring_count == 0.
uniform sampler2D screen_texture : hint_screen_texture, filter_nearest;
uniform int ring_count = 0;
uniform vec4 rings[4];       // xy = center UV, z = current radius, w = distortion strength
uniform vec4 ring_tints[4];  // rgb = accent tint, a = ring glow alpha
uniform vec2 aspect = vec2(1.7777778, 1.0);

void fragment() {
	vec2 uv = SCREEN_UV;
	vec2 total_offset = vec2(0.0);
	vec3 total_glow = vec3(0.0);
	float max_glow = 0.0;

	for (int i = 0; i < 4; i++) {
		if (i >= ring_count) {
			break;
		}
		vec2 delta = (uv - rings[i].xy) * aspect;
		float dist = length(delta);
		float radius = rings[i].z;
		float strength = rings[i].w;
		float band = 0.032;
		float diff = dist - radius;
		float wave = exp(-(diff * diff) / (band * band * 0.35));
		if (wave > 0.01 && dist > 0.0005) {
			vec2 dir = normalize(delta) / aspect;
			float crest = -diff / band;
			total_offset += dir * crest * wave * strength;
			float edge = exp(-(diff * diff) / (band * band * 0.08));
			float g = edge * ring_tints[i].a;
			total_glow += ring_tints[i].rgb * g;
			max_glow = max(max_glow, g);
		}
	}

	vec2 sample_uv = clamp(uv + total_offset, vec2(0.001), vec2(0.999));
	vec4 base_col = texture(screen_texture, sample_uv);
	vec3 final_rgb = clamp(base_col.rgb + total_glow * 0.36, vec3(0.0), vec3(1.0));
	COLOR = vec4(final_rgb, 1.0);
}
