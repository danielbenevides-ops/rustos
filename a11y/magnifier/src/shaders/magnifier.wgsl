// Magnifier shader for wgpu

struct Uniforms {
    zoom: f32,
    source_region: vec4<f32>,  // x, y, width, height (normalized)
    dest_region: vec4<f32>,    // x, y, width, height (normalized)
    color_matrix: array<f32, 20>,  // 4x5 color matrix
    contrast: f32,
    brightness: f32,
    invert: u32,
    crosshair_pos: vec2<f32>,
    crosshair_size: f32,
    crosshair_color: vec4<f32>,
    show_crosshair: u32,
    border_width: f32,
    border_color: vec4<f32>,
    show_border: u32,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var source_texture: texture_2d<f32>;
@group(0) @binding(2) var sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) tex_coord: vec2<f32>,
    @location(1) screen_coord: vec2<f32>,
}

@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32
) -> VertexOutput {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
    );
    
    var tex_coords = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 0.0),
    );
    
    var output: VertexOutput;
    output.position = vec4<f32>(positions[vertex_index], 0.0, 1.0);
    output.tex_coord = tex_coords[vertex_index];
    output.screen_coord = (positions[vertex_index] + vec2<f32>(1.0, 1.0)) * 0.5;
    return output;
}

fn apply_color_matrix(color: vec4<f32>, matrix: array<f32, 20>) -> vec4<f32> {
    var r = color.r * matrix[0] + color.g * matrix[1] + color.b * matrix[2] + color.a * matrix[3] + matrix[4];
    var g = color.r * matrix[5] + color.g * matrix[6] + color.b * matrix[7] + color.a * matrix[8] + matrix[9];
    var b = color.r * matrix[10] + color.g * matrix[11] + color.b * matrix[12] + color.a * matrix[13] + matrix[14];
    var a = color.r * matrix[15] + color.g * matrix[16] + color.b * matrix[17] + color.a * matrix[18] + matrix[19];
    return vec4<f32>(r, g, b, a);
}

fn apply_contrast_brightness(color: vec4<f32>, contrast: f32, brightness: f32) -> vec4<f32> {
    var result = (color - vec4<f32>(0.5)) * contrast + vec4<f32>(0.5) + vec4<f32>(brightness - 1.0);
    return clamp(result, vec4<f32>(0.0), vec4<f32>(1.0));
}

fn draw_crosshair(coord: vec2<f32>, size: f32, color: vec4<f32>) -> vec4<f32> {
    var dist_x = abs(coord.x - 0.5);
    var dist_y = abs(coord.y - 0.5);
    var thickness = size * 0.1;
    
    if dist_x < thickness || dist_y < thickness {
        return color;
    }
    return vec4<f32>(0.0, 0.0, 0.0, 0.0);
}

fn draw_border(coord: vec2<f32>, width: f32, color: vec4<f32>) -> vec4<f32> {
    var dist = min(
        min(coord.x, 1.0 - coord.x),
        min(coord.y, 1.0 - coord.y)
    );
    
    if dist < width {
        return color;
    }
    return vec4<f32>(0.0, 0.0, 0.0, 0.0);
}

@fragment
fn fs_main(@location(0) tex_coord: vec2<f32>, @location(1) screen_coord: vec2<f32>) -> @location(0) vec4<f32> {
    // Calculate source texture coordinates with zoom
    var src_x = uniforms.source_region.x + tex_coord.x * uniforms.source_region.z / uniforms.zoom;
    var src_y = uniforms.source_region.y + tex_coord.y * uniforms.source_region.w / uniforms.zoom;
    
    // Clamp to source region
    src_x = clamp(src_x, uniforms.source_region.x, uniforms.source_region.x + uniforms.source_region.z);
    src_y = clamp(src_y, uniforms.source_region.y, uniforms.source_region.y + uniforms.source_region.w);
    
    // Sample source texture
    var color = textureSample(source_texture, sampler, vec2<f32>(src_x, src_y));
    
    // Apply color matrix
    color = apply_color_matrix(color, uniforms.color_matrix);
    
    // Apply contrast and brightness
    color = apply_contrast_brightness(color, uniforms.contrast, uniforms.brightness);
    
    // Apply invert if needed
    if uniforms.invert == 1u {
        color.rgb = vec3<f32>(1.0) - color.rgb;
    }
    
    // Draw crosshair
    if uniforms.show_crosshair == 1u {
        var crosshair = draw_crosshair(screen_coord, uniforms.crosshair_size, uniforms.crosshair_color);
        if crosshair.a > 0.0 {
            color = mix(color, crosshair, crosshair.a);
        }
    }
    
    // Draw border
    if uniforms.show_border == 1u {
        var border = draw_border(screen_coord, uniforms.border_width, uniforms.border_color);
        if border.a > 0.0 {
            color = mix(color, border, border.a);
        }
    }
    
    return color;
}