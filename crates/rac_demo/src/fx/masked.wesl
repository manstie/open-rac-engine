// A masked strip of the Holo Shield's wall (0x37AD80; `panel.rs`): the game writes its
// mask's alpha alone into the frame's alpha (ALPHA 0x6A, the test failing to the frame
// buffer only), then adds its light, its UVs turned and scaled about their middle,
// weighted by that alpha (0x58: Cs·Ad + Cd). Both draws take the panel's colour.

import bevy_pbr::render::forward_io::VertexOutput;

struct MaskLook {
    colour: vec4<f32>,
    turn: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: MaskLook;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var mask_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var mask_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var light_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var light_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    @if(VERTEX_UVS_A)
    {
        let through = textureSample(mask_texture, mask_sampler, in.uv).a;
        let from_middle = in.uv - vec2(0.5);
        let turned = vec2(
            from_middle.x * look.turn.x - from_middle.y * look.turn.y,
            from_middle.y * look.turn.x + from_middle.x * look.turn.y,
        ) * look.turn.z + vec2(0.5);
        let light = textureSample(light_texture, light_sampler, turned);
        // The frame's alpha holds 0xFF at most: 255/128 of whole.
        let weight = min(through * look.colour.a, 255.0 / 128.0);
        // Added: nothing in alpha, so what is behind keeps all of its own.
        return vec4(look.colour.rgb * light.rgb * weight, 0.0);
    }
    return vec4(0.0);
}
