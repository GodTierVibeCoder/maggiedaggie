shader_type canvas_item;

uniform vec4 palette[32];

void fragment() {
    vec4 idx = texture(TEXTURE, UV);
    if (idx.a < 0.5) {
        discard;
    }
    int slot = clamp(int(round(idx.r * 255.0)), 0, 31);
    COLOR = vec4(palette[slot].rgb, 1.0);
}
