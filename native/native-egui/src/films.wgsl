// A video's picture, from its three planes.

struct Said {
    // How red, green and blue are made: how much of the brightness, of the blue and of the red, and what is added.
    rows: array<vec4f, 3>,
    // Where each corner of the place is in the picture as it was sent; the third says whether light is wanted as it is.
    corners: array<vec4f, 4>,
}

@group(0) @binding(0) var<uniform> said: Said;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var light: texture_2d<f32>;
@group(0) @binding(3) var blue: texture_2d<f32>;
@group(0) @binding(4) var red: texture_2d<f32>;

struct Corner {
    @builtin(position) place: vec4f,
    @location(0) at: vec2f,
}

// The four corners of the viewport: left and right of the top, then of the bottom.
@vertex
fn corner(@builtin(vertex_index) index: u32) -> Corner {
    let x = f32(index & 1u);
    let y = f32(index >> 1u);
    var corners = said.corners;
    return Corner(vec4f(2.0 * x - 1.0, 1.0 - 2.0 * y, 0.0, 1.0), corners[index].xy);
}

@fragment
fn color(corner: Corner) -> @location(0) vec4f {
    let sent = vec4f(
        textureSample(light, smooth_sampler, corner.at).r,
        textureSample(blue, smooth_sampler, corner.at).r,
        textureSample(red, smooth_sampler, corner.at).r,
        1.0,
    );
    let made = vec3f(dot(said.rows[0], sent), dot(said.rows[1], sent), dot(said.rows[2], sent));
    let shown = clamp(made, vec3f(0.0), vec3f(1.0));
    if said.corners[0].z == 0.0 {
        return vec4f(shown, 1.0);
    }
    let low = shown / 12.92;
    let high = pow((shown + 0.055) / 1.055, vec3f(2.4));
    return vec4f(select(high, low, shown <= vec3f(0.04045)), 1.0);
}
