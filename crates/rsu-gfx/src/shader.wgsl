// One pipeline draws everything: each instance is a quad whose fragment
// shader either evaluates a shape analytically or reads the atlas. Output
// is premultiplied alpha.

struct Globals {
    screen: vec2<f32>, // framebuffer size in pixels
    cursor: vec2<f32>, // late-latched cursor position in pixels
};

@group(0) @binding(0) var<uniform> g: Globals;
// One atlas holds every image: font glyphs and skin sprites.
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;
// The images of the menus, and the background of the selected beatmap.
@group(0) @binding(3) var ui_atlas: texture_2d<f32>;
@group(0) @binding(4) var background: texture_2d<f32>;

const KIND_RECT: u32 = 0u;
const KIND_DISC: u32 = 1u;
const KIND_RING: u32 = 2u;
const KIND_GLYPH: u32 = 3u;
// A line segment with round ends: half.x is half the length plus the
// radius, half.y the radius, p0 the direction in radians.
const KIND_CAPSULE: u32 = 4u;
// A piece of a texture, multiplied by the instance colour. p0 rotates it,
// p1 says which texture: 0 the atlas, 1 the menu atlas, 2 the background.
const KIND_SPRITE: u32 = 5u;
// A rectangle with round corners: p0 is the corner radius; p1, if not zero,
// makes it an outline that many sixteenths of a pixel thick.
const KIND_RRECT: u32 = 6u;
const KIND_SECTOR: u32 = 8u;
// Radial darkness mask (Flashlight): clear inside p0, smoothly darkening to
// full color.a over feather width p1 / 16.0.
const KIND_FLASHLIGHT: u32 = 9u;
// Flag: `center` is an offset from the latched cursor, not a screen position.
// The CPU never bakes the cursor into vertex data; it only updates the
// uniform right before submit.
const FLAG_AT_CURSOR: u32 = 256u;

struct VsIn {
    @builtin(vertex_index) vi: u32,
    @location(0) center: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) kind: u32,
    @location(4) p0: f32,
    @location(5) p1: u32,
    // Atlas rectangle: (u0, v0, u1, v1).
    @location(6) uv: vec4<f32>,
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
    @location(3) @interpolate(flat) half: vec2<f32>,
    @location(4) @interpolate(flat) p0: f32,
    @location(5) @interpolate(flat) p1: u32,
    @location(6) uv: vec2<f32>,
};

@vertex
fn vs(i: VsIn) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    );
    let c = corners[i.vi];
    var center = i.center;
    if ((i.kind & FLAG_AT_CURSOR) != 0u) {
        center = center + g.cursor;
    }
    var offset = c * i.half;
    let kind = i.kind & 255u;
    if (kind == KIND_CAPSULE || kind == KIND_SPRITE) {
        let cs = cos(i.p0);
        let sn = sin(i.p0);
        offset = vec2<f32>(offset.x * cs - offset.y * sn, offset.x * sn + offset.y * cs);
    }
    let p = center + offset;
    var o: VsOut;
    o.pos = vec4<f32>(p / g.screen * 2.0 - 1.0, 0.0, 1.0);
    o.local = c * i.half;
    o.color = i.color;
    o.kind = kind;
    o.half = i.half;
    o.p0 = i.p0;
    o.p1 = i.p1;
    o.uv = mix(i.uv.xy, i.uv.zw, c * 0.5 + 0.5);
    return o;
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    if (i.kind == KIND_SPRITE) {
        // No mip levels, so the level can be named and the lookup may sit
        // inside a branch: only the texture that is wanted gets read.
        var texel: vec4<f32>;
        if (i.p1 == 1u) {
            texel = textureSampleLevel(ui_atlas, atlas_sampler, i.uv, 0.0);
        } else if (i.p1 == 2u) {
            texel = textureSampleLevel(background, atlas_sampler, i.uv, 0.0);
        } else {
            texel = textureSampleLevel(atlas, atlas_sampler, i.uv, 0.0);
        }
        // The textures are stored premultiplied.
        return texel * vec4<f32>(i.color.rgb * i.color.a, i.color.a);
    }
    var a = 1.0;
    if (i.kind == KIND_DISC) {
        // half.x is the radius; one pixel of analytic edge coverage.
        a = clamp(i.half.x - length(i.local), 0.0, 1.0);
    } else if (i.kind == KIND_SECTOR) {
        let angle = (atan2(i.local.x, -i.local.y) + 6.28318530718) % 6.28318530718;
        a = clamp(i.half.x - length(i.local), 0.0, 1.0);
        if (i.p0 <= 0.0 || (i.p0 < 1.0 && angle >= i.p0 * 6.28318530718)) {
            a = 0.0;
        }
    } else if (i.kind == KIND_RING) {
        // p0 is the stroke width, measured inwards from the outer radius.
        let mid = i.half.x - i.p0 * 0.5;
        a = clamp(i.p0 * 0.5 - abs(length(i.local) - mid) + 0.5, 0.0, 1.0);
    } else if (i.kind == KIND_CAPSULE) {
        // Distance to the segment along the local x axis.
        let along = max(abs(i.local.x) - (i.half.x - i.half.y), 0.0);
        a = clamp(i.half.y - length(vec2<f32>(along, i.local.y)) + 0.5, 0.0, 1.0);
    } else if (i.kind == KIND_RRECT) {
        let q = abs(i.local) - (i.half - vec2<f32>(i.p0));
        let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - i.p0;
        a = clamp(0.5 - d, 0.0, 1.0);
        if (i.p1 != 0u) {
            a = a * clamp(d + f32(i.p1) / 16.0 + 0.5, 0.0, 1.0);
        }
    } else if (i.kind == KIND_GLYPH) {
        // p1 holds a 3x5 bitmap, bit (row * 3 + column), row 0 on top.
        let uv = i.local / i.half * 0.5 + 0.5;
        let cx = min(u32(uv.x * 3.0), 2u);
        let cy = min(u32(uv.y * 5.0), 4u);
        a = f32((i.p1 >> (cy * 3u + cx)) & 1u);
    } else if (i.kind == KIND_FLASHLIGHT) {
        let d = length(i.local);
        let feather = max(f32(i.p1) / 16.0, 1.0);
        a = smoothstep(i.p0, i.p0 + feather, d);
    }
    let alpha = i.color.a * a;
    return vec4<f32>(i.color.rgb * alpha, alpha);
}
