// Dedicated slider body shader.
//
// Each slider body is tessellated once into a 2D mesh of segment quads, round
// joins, and end caps whose vertices carry their pixel distance from the
// centreline and a monotonically decreasing depth value (highest on the
// centreline, lowest at the outer rim).
//
// Two pipelines share this module:
//   1. Depth prepass (vertex shader only, no fragment shader, GREATER, depth
//      write on, colour writes off) resolves overlapping segments in hardware.
//   2. Colour pass (this fragment shader, GREATER_OR_EQUAL, depth write off,
//      premultiplied alpha blend) shades each visible pixel at most once with
//      full Early-Z enabled.

struct Globals {
    screen: vec2<f32>,
    cursor: vec2<f32>,
};

struct SliderPush {
    // rgb = track colour (0..1), a = fade (0..1)
    track: vec4<f32>,
    // rgb = border colour (0..1), a = hit circle radius in pixels
    border: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
var<push_constant> pc: SliderPush;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) dist: f32,
    @location(2) z: f32,
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) dist: f32,
};

@vertex
fn vs(i: VsIn) -> VsOut {
    var o: VsOut;
    o.pos = vec4<f32>(i.pos / g.screen * 2.0 - 1.0, i.z, 1.0);
    o.dist = i.dist;
    return o;
}

// osu!stable's slider body profile as a function of distance from the path.
const BODY_SHADOW: f32 = 0.078125; // 1 - 59/64
const BODY_BORDER: f32 = 0.1875;

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    let r = pc.border.a;
    let dist = i.dist;
    let pos = 1.0 - dist / r;
    let a = clamp(r * (1.0 - BODY_SHADOW) - dist + 0.5, 0.0, 1.0);
    let in_border = clamp(dist - r * (1.0 - BODY_BORDER) + 0.5, 0.0, 1.0);
    let track = pc.track.rgb;
    let outer = track / 1.1;
    let inner = min(track * 1.125 + vec3<f32>(0.25), vec3<f32>(1.0));
    let t = clamp((pos - BODY_BORDER) / (1.0 - BODY_BORDER), 0.0, 1.0);
    // Interpolate premultiplied track and border so the transition keeps the
    // right opacity and colour when the track is translucent.
    let rgb = mix(mix(outer, inner, t) * 0.7, pc.border.rgb, in_border);
    let opacity = mix(0.7, 1.0, in_border);
    let fade = a * clamp(pc.track.a, 0.0, 1.0);
    let alpha = opacity * fade;
    return vec4<f32>(rgb * fade, alpha);
}
