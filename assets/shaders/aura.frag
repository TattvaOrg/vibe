#version 330 core

in vec2 v_uv;
out vec4 frag_color;

uniform vec2 u_resolution;
uniform float u_time;
uniform float u_thickness;
uniform float u_glow_spread;
uniform float u_intensity;
uniform float u_idle_opacity;
uniform vec3 u_color_primary;
uniform vec3 u_color_secondary;
uniform float u_color_weight;
uniform float u_corner_radius;
uniform float u_screen_inset;
uniform int u_tracer_enabled;
uniform float u_tracer_position;
uniform float u_tracer_tail;
uniform float u_beat_intensity;
uniform int u_mode;

// Uniforms for direction, width, and glow
uniform int u_tracer_direction; // 0 = Clockwise, 1 = CounterClockwise
uniform float u_tracer_width;   // Moving line width (e.g. 1.0 - 24.0)
uniform float u_tracer_glow;    // Line glow / bloom intensity (0.0 - 1.0)

#define PI 3.14159265359
#define TWO_PI 6.28318530718

// Signed distance to a rounded box / squircle
float rounded_box_sdf(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

// Convert angle [-PI, PI] to normalized perimeter coordinate [0, 1]
float angle_to_t(vec2 p) {
    float angle = atan(p.y, p.x);
    if (angle < 0.0) angle += TWO_PI;
    return angle / TWO_PI;
}

void main() {
    vec2 pixel_pos = v_uv * u_resolution;
    vec2 half_res = u_resolution * 0.5;
    vec2 centered = pixel_pos - half_res;

    // Define outer squircle boundary with inset
    vec2 box_extents = half_res - vec2(u_screen_inset);
    float corner_r = min(u_corner_radius, min(box_extents.x, box_extents.y));

    // Distance from the display perimeter border
    // Negative inside the screen, positive outside
    float d = rounded_box_sdf(centered, box_extents, corner_r);
    float dist_from_edge = abs(d);

    // Dynamic beat expansion
    float beat_boost = u_beat_intensity * 0.35;
    float current_thickness = u_thickness * (1.0 + beat_boost);
    float current_intensity = u_intensity * u_idle_opacity * (1.0 + beat_boost * 0.5);

    // Compute perimeter angular coordinate for color gradients & wave
    float t_param = angle_to_t(centered);

    // Mode-specific color motion
    vec3 base_color;
    if (u_mode == 2) {
        // Fluid Wave: color ribbon flows around perimeter
        float wave = sin((t_param + u_time * 0.15) * TWO_PI) * 0.5 + 0.5;
        base_color = mix(u_color_primary, u_color_secondary, wave);
    } else if (u_mode == 3) {
        // Ambient Breathe: gentle tempo-synced breathing luminescence
        float breathe = sin(u_time * 1.5) * 0.5 + 0.5;
        current_intensity *= (0.7 + 0.3 * breathe);
        base_color = mix(u_color_primary, u_color_secondary, u_color_weight);
    } else {
        // Standard primary/secondary gradient blend along display with subtle organic flow
        float flow = sin((t_param + u_time * 0.05) * TWO_PI) * 0.5 + 0.5;
        base_color = mix(u_color_primary, u_color_secondary, mix(flow, u_color_weight, 0.4));
    }

    // Volumetric Ambient Aura (Gaussian falloff inward from the edge)
    float diffusion_factor = max(u_glow_spread * current_thickness * 1.8, 1.0);
    float aura_alpha = exp(-dist_from_edge / diffusion_factor) * current_intensity;
    
    // Mask out outside screen boundary
    if (d > 0.0) {
        aura_alpha *= exp(-d * 0.5);
    }

    vec3 final_rgb = base_color * aura_alpha;
    float final_alpha = aura_alpha;

    // Moving Tracer Line (Orbit Beam with custom Direction, Width, Glow & Styles)
    if (u_tracer_enabled == 1 && (u_mode == 0 || u_mode == 1)) {
        // Direction handling: Clockwise (0) vs Counter-Clockwise (1)
        float dt = (u_tracer_direction == 1) 
            ? fract(t_param - u_tracer_position)
            : fract(u_tracer_position - t_param);

        float tail_len = max(u_tracer_tail, 0.05);

        if (dt <= tail_len) {
            float tail_progress = dt / tail_len; // 0.0 at head, 1.0 at tail end
            float tail_falloff = pow(1.0 - tail_progress, 1.9);

            // Baseline half-width with audio transient pulse
            float base_half_w = max(u_tracer_width * 0.5, 0.75);
            float active_half_w = base_half_w * (1.0 + u_beat_intensity * 0.45);
            float active_glow = max(u_tracer_glow, 0.05) * (1.0 + u_beat_intensity * 0.6);

            float core = smoothstep(active_half_w, 0.2, dist_from_edge) * 1.9;
            float bloom = exp(-dist_from_edge / (active_half_w * 2.6 + 5.0)) * active_glow * 1.5;

            // Dynamic perimeter beam gradient using album-art or custom primary/secondary colors
            vec3 beam_tint = mix(u_color_primary, u_color_secondary, smoothstep(0.0, 0.85, tail_progress));
            vec3 tracer_color = mix(beam_tint, vec3(1.0), clamp(core * 0.65 * (1.0 - tail_progress * 0.5), 0.0, 1.0));
            float tracer_alpha = clamp((core + bloom) * tail_falloff * u_idle_opacity, 0.0, 1.0);

            // Premultiplied additive composite over the ambient edge aura
            final_rgb += tracer_color * tracer_alpha;
            final_alpha = max(final_alpha, tracer_alpha);
        }
    }

    // Output premultiplied alpha for Wayland transparent layer-shell compositing
    float out_alpha = clamp(final_alpha, 0.0, 1.0);
    frag_color = vec4(clamp(final_rgb, 0.0, 1.0), out_alpha);
}
