shader_type canvas_item;

uniform vec4 palette[32];
varying vec4 v_modulate;

void vertex() {
    v_modulate = COLOR;
}

void fragment() {
    vec4 idx = texture(TEXTURE, UV);
    if (idx.a < 0.5) {
        discard;
    }
    int slot = clamp(int(round(idx.r * 255.0)), 0, 31);
    vec3 rgb = palette[slot].rgb;
    if (v_modulate.r < 0.75) {
        int lum = (slot <= 7)
            ? (slot / 2)
            : ((slot <= 15) ? (slot - 8) : ((slot <= 23) ? (slot - 16) : min(slot - 24, 7)));
        slot = clamp(1 + (lum * 5) / 7, 1, 6);
        rgb = palette[slot].rgb;
    } else if (v_modulate.g < 0.99) {
        float flash = clamp((1.0 - v_modulate.g) * 2.0, 0.0, 1.0);
        rgb = mix(rgb, vec3(1.0, 0.96, 0.86), flash);
    }
    COLOR = vec4(rgb, v_modulate.a);
}
