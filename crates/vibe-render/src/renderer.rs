use std::time::Instant;

use anyhow::{Context, Result};
use glow::HasContext;
use vibe_core::config::VibConfig;
use vibe_core::types::{AnimationMode, AudioState, Palette, TracerDirection};

use crate::shader::{compile_shader, link_program, FRAGMENT_SHADER_SRC, VERTEX_SHADER_SRC};

/// Kinetic motion phase for periodic intermittent movement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MotionPhase {
    Moving { distance_traveled: f32 },
    Paused { elapsed_secs: f32, duration_secs: f32 },
}

/// Fullscreen GPU overlay renderer using OpenGL / GLSL.
pub struct OverlayRenderer {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
    tracer_position: f32,
    motion_phase: MotionPhase,
    last_frame: Instant,
    start_time: Instant,
    current_primary: [f32; 3],
    current_secondary: [f32; 3],
    idle_opacity: f32,
    silence_secs: f32,
}

impl OverlayRenderer {
    pub fn new(gl: glow::Context) -> Result<Self> {
        unsafe {
            let vs = compile_shader(&gl, glow::VERTEX_SHADER, VERTEX_SHADER_SRC)
                .context("Compiling aura vertex shader")?;
            let fs = compile_shader(&gl, glow::FRAGMENT_SHADER, FRAGMENT_SHADER_SRC)
                .context("Compiling aura fragment shader")?;
            let program = link_program(&gl, vs, fs).context("Linking aura shader program")?;

            gl.delete_shader(vs);
            gl.delete_shader(fs);

            // Fullscreen quad vertices (-1.0 to 1.0)
            let quad_vertices: [f32; 12] = [
                -1.0, -1.0,
                 1.0, -1.0,
                -1.0,  1.0,
                -1.0,  1.0,
                 1.0, -1.0,
                 1.0,  1.0,
            ];

            let vao = gl.create_vertex_array().map_err(|e| anyhow::anyhow!("{}", e))?;
            let vbo = gl.create_buffer().map_err(|e| anyhow::anyhow!("{}", e))?;

            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck_cast_slice(&quad_vertices),
                glow::STATIC_DRAW,
            );

            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 2 * std::mem::size_of::<f32>() as i32, 0);

            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_vertex_array(None);

            // Output premultiplied alpha directly to the Wayland transparent surface
            gl.disable(glow::BLEND);

            Ok(Self {
                gl,
                program,
                vao,
                _vbo: vbo,
                tracer_position: 0.0,
                motion_phase: MotionPhase::Moving { distance_traveled: 0.0 },
                last_frame: Instant::now(),
                start_time: Instant::now(),
                current_primary: [0.22, 0.74, 0.97],
                current_secondary: [0.39, 0.40, 0.95],
                idle_opacity: 1.0,
                silence_secs: 0.0,
            })
        }
    }

    /// Returns true when the glow has completely faded out due to idle silence.
    pub fn is_idle_blackout(&self) -> bool {
        self.idle_opacity <= 0.001
    }

    /// Render one frame of the ambient aura and tracer beam.
    pub fn render(
        &mut self,
        config: &VibConfig,
        audio: &AudioState,
        palette: &Palette,
        width: u32,
        height: u32,
    ) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.0, 0.1);
        self.last_frame = now;
        let elapsed = now.duration_since(self.start_time).as_secs_f32();

        // Smooth 500ms color transition (lerp) on track / config changes
        let (target_primary, target_secondary) = if let Some((p, s)) = config.resolved_override_colors() {
            (p, s)
        } else {
            (palette.primary.to_array(), palette.secondary.to_array())
        };
        let target_secondary = if config.gradient_colors <= 1 {
            target_primary
        } else {
            target_secondary
        };

        let color_lerp = (dt / 0.5).clamp(0.0, 1.0);
        for i in 0..3 {
            self.current_primary[i] += (target_primary[i] - self.current_primary[i]) * color_lerp;
            self.current_secondary[i] += (target_secondary[i] - self.current_secondary[i]) * color_lerp;
        }

        // Idle fade-out when audio is silent or paused (in music_sync mode)
        let is_silent = audio.energy < 0.005 && audio.bass_energy < 0.005 && !audio.beat;
        if config.is_static_mode() || !is_silent {
            self.silence_secs = 0.0;
            self.idle_opacity = (self.idle_opacity + dt * 3.0).min(1.0);
        } else {
            self.silence_secs += dt;
            if self.silence_secs > 1.0 {
                self.idle_opacity = (self.idle_opacity - dt * 1.5).max(0.0);
            }
        }

        // Advance tracer beam along the perimeter according to direction and pause mode
        let beat_multiplier = 1.0 + (audio.bass_energy * 1.5);
        let base_speed = (config.tracer_speed * 0.25) * beat_multiplier;

        let mut pause_glow_boost = 0.0f32;
        let mut pause_width_boost = 0.0f32;

        if config.tracer_pause_enabled {
            let run_target = config.tracer_run_length.max(0.05);
            let pause_duration = (config.tracer_pause_duration_ms as f32 / 1000.0).max(0.1);

            match self.motion_phase {
                MotionPhase::Moving { ref mut distance_traveled } => {
                    let progress = (*distance_traveled / run_target).clamp(0.0, 1.0);

                    // Smooth kinetic easing: gentle acceleration on start, deceleration before pause
                    let accel = (progress / 0.15).clamp(0.12, 1.0);
                    let decel = ((1.0 - progress) / 0.15).clamp(0.08, 1.0);
                    let speed_factor = accel.min(decel);

                    let effective_speed = base_speed * speed_factor;
                    let step = effective_speed * dt;
                    *distance_traveled += step;

                    match config.tracer_direction {
                        TracerDirection::Clockwise => {
                            self.tracer_position = (self.tracer_position + step).fract();
                        }
                        TracerDirection::CounterClockwise => {
                            self.tracer_position = (self.tracer_position - step).rem_euclid(1.0);
                        }
                    }

                    if *distance_traveled >= run_target {
                        self.motion_phase = MotionPhase::Paused {
                            elapsed_secs: 0.0,
                            duration_secs: pause_duration,
                        };
                    }
                }
                MotionPhase::Paused { ref mut elapsed_secs, duration_secs } => {
                    // Position is frozen in place; tracer stays fully visible and breathes!
                    // Check Audio Bass Breakout: strong bass transient can trigger breakout
                    if config.tracer_pause_beat_breakout && audio.beat && audio.bass_energy > 0.40 {
                        *elapsed_secs += 0.4;
                    }

                    *elapsed_secs += dt;
                    let pause_progress = (*elapsed_secs / duration_secs).clamp(0.0, 1.0);

                    // Glow surge charge-up: subtle swelling breath while waiting
                    if config.tracer_pause_charge_up {
                        let pulse = (pause_progress * std::f32::consts::PI).sin();
                        pause_glow_boost = pulse * 0.35;
                        pause_width_boost = pulse * 3.0;
                    }

                    if *elapsed_secs >= duration_secs {
                        self.motion_phase = MotionPhase::Moving { distance_traveled: 0.0 };
                    }
                }
            }
        } else {
            // Normal continuous movement
            let step = base_speed * dt;
            match config.tracer_direction {
                TracerDirection::Clockwise => {
                    self.tracer_position = (self.tracer_position + step).fract();
                }
                TracerDirection::CounterClockwise => {
                    self.tracer_position = (self.tracer_position - step).rem_euclid(1.0);
                }
            }
            self.motion_phase = MotionPhase::Moving { distance_traveled: 0.0 };
        }

        unsafe {
            self.gl.viewport(0, 0, width as i32, height as i32);
            self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);

            self.gl.use_program(Some(self.program));

            // Set uniforms
            self.set_uniform_2f("u_resolution", width as f32, height as f32);
            self.set_uniform_1f("u_time", elapsed);
            self.set_uniform_1f(
                "u_thickness",
                config.effective_thickness_px(width.min(height) as f32),
            );
            self.set_uniform_1f("u_glow_spread", config.effective_glow_spread());
            self.set_uniform_1f("u_intensity", config.glow_intensity);
            self.set_uniform_1f("u_idle_opacity", self.idle_opacity);

            self.set_uniform_3f(
                "u_color_primary",
                self.current_primary[0],
                self.current_primary[1],
                self.current_primary[2],
            );
            self.set_uniform_3f(
                "u_color_secondary",
                self.current_secondary[0],
                self.current_secondary[1],
                self.current_secondary[2],
            );
            self.set_uniform_1f("u_color_weight", config.color_weight);
            self.set_uniform_1f("u_corner_radius", config.corner_radius);
            self.set_uniform_1f("u_screen_inset", config.screen_inset);

            self.set_uniform_1i("u_tracer_enabled", if config.tracer_enabled { 1 } else { 0 });
            self.set_uniform_1f("u_tracer_position", self.tracer_position);
            self.set_uniform_1f("u_tracer_tail", config.tracer_tail_length);
            self.set_uniform_1f(
                "u_beat_intensity",
                if audio.beat { 1.0 } else { audio.bass_energy },
            );

            let dir_val = match config.tracer_direction {
                TracerDirection::Clockwise => 0,
                TracerDirection::CounterClockwise => 1,
            };
            self.set_uniform_1i("u_tracer_direction", dir_val);

            let effective_width = (config.tracer_width + pause_width_boost).clamp(1.0, 32.0);
            let effective_glow = (config.tracer_glow + pause_glow_boost).clamp(0.0, 1.5);
            self.set_uniform_1f("u_tracer_width", effective_width);
            self.set_uniform_1f("u_tracer_glow", effective_glow);

            let mode_val = match config.animation_mode {
                AnimationMode::OrbitTracer => 0,
                AnimationMode::BeatPulse => 1,
                AnimationMode::FluidWave => 2,
                AnimationMode::AmbientBreathe => 3,
                AnimationMode::SteadyGlow => 4,
            };
            self.set_uniform_1i("u_mode", mode_val);

            // Draw quad
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.draw_arrays(glow::TRIANGLES, 0, 6);
            self.gl.bind_vertex_array(None);
            self.gl.use_program(None);
        }
    }

    unsafe fn set_uniform_1f(&self, name: &str, v: f32) {
        unsafe {
            if let Some(loc) = self.gl.get_uniform_location(self.program, name) {
                self.gl.uniform_1_f32(Some(&loc), v);
            }
        }
    }

    unsafe fn set_uniform_2f(&self, name: &str, v0: f32, v1: f32) {
        unsafe {
            if let Some(loc) = self.gl.get_uniform_location(self.program, name) {
                self.gl.uniform_2_f32(Some(&loc), v0, v1);
            }
        }
    }

    unsafe fn set_uniform_3f(&self, name: &str, v0: f32, v1: f32, v2: f32) {
        unsafe {
            if let Some(loc) = self.gl.get_uniform_location(self.program, name) {
                self.gl.uniform_3_f32(Some(&loc), v0, v1, v2);
            }
        }
    }

    unsafe fn set_uniform_1i(&self, name: &str, v: i32) {
        unsafe {
            if let Some(loc) = self.gl.get_uniform_location(self.program, name) {
                self.gl.uniform_1_i32(Some(&loc), v);
            }
        }
    }
}

impl Drop for OverlayRenderer {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_program(self.program);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_buffer(self._vbo);
        }
    }
}

fn bytemuck_cast_slice(slice: &[f32]) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts(
            slice.as_ptr() as *const u8,
            slice.len() * std::mem::size_of::<f32>(),
        )
    }
}
