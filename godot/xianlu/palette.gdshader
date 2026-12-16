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
    if (v_modulate.r < 0.75) {
        int lum = (slot <= 7)
            ? (slot / 2)
            : ((slot <= 15) ? (slot - 8) : ((slot <= 23) ? (slot - 16) : min(slot - 24, 7)));
        slot = clamp(1 + (lum * 5) / 7, 1, 6);
    }
    COLOR = vec4(palette[slot].rgb, 1.0);
}
