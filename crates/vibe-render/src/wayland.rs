use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use khronos_egl as egl;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use vibe_core::config::VibConfig;
use vibe_core::types::{AudioState, Palette};
use wayland_client::backend::ObjectId;
use wayland_client::protocol::{wl_output, wl_region, wl_surface};
use wayland_client::{Connection, Proxy, QueueHandle};
use wayland_egl::WlEglSurface;

use crate::renderer::OverlayRenderer;

/// Internal event state for Smithay Client Toolkit.
pub struct VibeWaylandState {
    pub registry_state: RegistryState,
    pub output_state: OutputState,
    pub exit: bool,
    pub pending_sizes: HashMap<ObjectId, (u32, u32)>,
    pub outputs_dirty: bool,
}

impl ProvidesRegistryState for VibeWaylandState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    smithay_client_toolkit::registry_handlers![OutputState];
}

impl OutputHandler for VibeWaylandState {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.outputs_dirty = true;
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.outputs_dirty = true;
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.outputs_dirty = true;
    }
}

impl CompositorHandler for VibeWaylandState {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_scale: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl LayerShellHandler for VibeWaylandState {
    fn closed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
    ) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if configure.new_size.0 > 0 && configure.new_size.1 > 0 {
            self.pending_sizes.insert(
                layer.wl_surface().id(),
                (configure.new_size.0, configure.new_size.1),
            );
        }
    }
}

impl wayland_client::Dispatch<wl_region::WlRegion, ()> for VibeWaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_region::WlRegion,
        _event: wl_region::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

smithay_client_toolkit::delegate_compositor!(VibeWaylandState);
smithay_client_toolkit::delegate_output!(VibeWaylandState);
smithay_client_toolkit::delegate_layer!(VibeWaylandState);
smithay_client_toolkit::delegate_registry!(VibeWaylandState);

struct OutputSurface {
    output_name: Option<String>,
    layer_surface: LayerSurface,
    wl_egl_surface: WlEglSurface,
    egl_surface: egl::Surface,
    width: u32,
    height: u32,
}

/// Manages the Wayland display, multi-monitor layer-shell surfaces, and EGL context.
pub struct WaylandOverlay {
    egl_instance: Arc<egl::DynamicInstance<egl::EGL1_4>>,
    egl_display: egl::Display,
    egl_config: egl::Config,
    egl_context: egl::Context,
    fallback_pbuffer: Option<egl::Surface>,
    surfaces: Vec<OutputSurface>,
    compositor: Option<CompositorState>,
    layer_shell: Option<LayerShell>,
    event_queue: Option<wayland_client::EventQueue<VibeWaylandState>>,
    wayland_state: Option<VibeWaylandState>,
    renderer: OverlayRenderer,
    target_monitor: String,
    default_width: u32,
    default_height: u32,
}

impl WaylandOverlay {
    /// Initialize a standalone or multi-monitor layer-shell connected EGL/OpenGL rendering surface.
    pub fn new(width: u32, height: u32) -> Result<Self> {
        let egl_instance = unsafe {
            egl::DynamicInstance::<egl::EGL1_4>::load_required()
                .map_err(|e| anyhow::anyhow!("Failed to load EGL library: {:?}", e))?
        };
        let egl_instance = Arc::new(egl_instance);

        let conn_opt = Connection::connect_to_env().ok();

        let egl_display = if let Some(ref conn) = conn_opt {
            let ptr = conn.backend().display_ptr() as *mut std::ffi::c_void;
            unsafe { egl_instance.get_display(ptr) }
                .context("Failed to get EGL display for Wayland")?
        } else {
            unsafe { egl_instance.get_display(egl::DEFAULT_DISPLAY) }
                .context("Failed to get default EGL display")?
        };

        let (major, minor) = egl_instance
            .initialize(egl_display)
            .map_err(|e| anyhow::anyhow!("Failed to initialize EGL: {:?}", e))?;

        log::info!("Initialized EGL version {}.{}", major, minor);

        let config_attribs = [
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT | egl::PBUFFER_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::NONE,
        ];

        let egl_config = egl_instance
            .choose_first_config(egl_display, &config_attribs)
            .map_err(|e| anyhow::anyhow!("Failed to choose EGL config: {:?}", e))?
            .context("No matching EGL config found")?;

        egl_instance
            .bind_api(egl::OPENGL_API)
            .map_err(|e| anyhow::anyhow!("Failed to bind OpenGL API: {:?}", e))?;

        let context_attribs = [
            egl::CONTEXT_MAJOR_VERSION,
            3,
            egl::CONTEXT_MINOR_VERSION,
            3,
            egl::CONTEXT_OPENGL_PROFILE_MASK,
            egl::CONTEXT_OPENGL_CORE_PROFILE_BIT,
            egl::NONE,
        ];

        let egl_context = egl_instance
            .create_context(egl_display, egl_config, None, &context_attribs)
            .map_err(|e| anyhow::anyhow!("Failed to create EGL context: {:?}", e))?;

        let mut compositor_opt = None;
        let mut layer_shell_opt = None;
        let mut event_queue_opt = None;
        let mut wayland_state_opt = None;

        if let Some(conn) = conn_opt {
            let (globals, mut event_queue) =
                wayland_client::globals::registry_queue_init::<VibeWaylandState>(&conn)
                    .map_err(|e| anyhow::anyhow!("Wayland registry init failed: {:?}", e))?;

            let qh = event_queue.handle();
            if let (Ok(compositor), Ok(layer_shell)) = (
                CompositorState::bind(&globals, &qh),
                LayerShell::bind(&globals, &qh),
            ) {
                let mut state = VibeWaylandState {
                    registry_state: RegistryState::new(&globals),
                    output_state: OutputState::new(&globals, &qh),
                    exit: false,
                    pending_sizes: HashMap::new(),
                    outputs_dirty: true,
                };
                // Roundtrip to enumerate all wl_output globals and their connector names
                let _ = event_queue.roundtrip(&mut state);

                compositor_opt = Some(compositor);
                layer_shell_opt = Some(layer_shell);
                event_queue_opt = Some(event_queue);
                wayland_state_opt = Some(state);
            }
        }

        // Create a fallback pbuffer so we can always initialize the GL context & shader program
        let pbuffer_attribs = [
            egl::WIDTH,
            width as i32,
            egl::HEIGHT,
            height as i32,
            egl::NONE,
        ];
        let fallback_pbuffer = egl_instance
            .create_pbuffer_surface(egl_display, egl_config, &pbuffer_attribs)
            .map_err(|e| anyhow::anyhow!("Failed to create EGL pbuffer surface: {:?}", e))?;

        egl_instance
            .make_current(
                egl_display,
                Some(fallback_pbuffer),
                Some(fallback_pbuffer),
                Some(egl_context),
            )
            .map_err(|e| anyhow::anyhow!("Failed to make EGL context current: {:?}", e))?;

        let _ = egl_instance.swap_interval(egl_display, 0);

        let gl = unsafe {
            let instance_clone = egl_instance.clone();
            glow::Context::from_loader_function(move |s| {
                instance_clone
                    .get_proc_address(s)
                    .map(|p| p as *const _)
                    .unwrap_or(std::ptr::null())
            })
        };

        log::info!("Initialized OpenGL 3.3 Core shader pipeline");
        let renderer = OverlayRenderer::new(gl)?;

        let mut overlay = Self {
            egl_instance,
            egl_display,
            egl_config,
            egl_context,
            fallback_pbuffer: Some(fallback_pbuffer),
            surfaces: Vec::new(),
            compositor: compositor_opt,
            layer_shell: layer_shell_opt,
            event_queue: event_queue_opt,
            wayland_state: wayland_state_opt,
            renderer,
            target_monitor: "all".to_string(),
            default_width: width,
            default_height: height,
        };

        overlay.rebuild_surfaces();
        Ok(overlay)
    }

    fn create_output_surface(
        egl_instance: &egl::DynamicInstance<egl::EGL1_4>,
        egl_display: egl::Display,
        egl_config: egl::Config,
        compositor: &CompositorState,
        layer_shell: &LayerShell,
        qh: &QueueHandle<VibeWaylandState>,
        output: Option<&wl_output::WlOutput>,
        output_name: Option<String>,
        init_w: u32,
        init_h: u32,
    ) -> Option<OutputSurface> {
        let surface = compositor.create_surface(qh);
        let layer_surface = layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some("vibe-overlay"),
            output,
        );

        layer_surface.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer_surface.set_exclusive_zone(-1);
        layer_surface.set_keyboard_interactivity(KeyboardInteractivity::None);

        // Empty wl_region for full click-through input passthrough
        let region = compositor.wl_compositor().create_region(qh, ());
        layer_surface.wl_surface().set_input_region(Some(&region));
        layer_surface.commit();

        let wl_surface_id = layer_surface.wl_surface().id();
        let wl_egl_surface = WlEglSurface::new(wl_surface_id, init_w as i32, init_h as i32).ok()?;
        let egl_surface = unsafe {
            egl_instance.create_window_surface(
                egl_display,
                egl_config,
                wl_egl_surface.ptr() as *mut _,
                None,
            )
        }
        .ok()?;

        log::info!(
            "Created Wayland layer-shell EGL surface for output {:?} ({}x{})",
            output_name.as_deref().unwrap_or("default"),
            init_w,
            init_h
        );

        Some(OutputSurface {
            output_name,
            layer_surface,
            wl_egl_surface,
            egl_surface,
            width: init_w,
            height: init_h,
        })
    }

    fn rebuild_surfaces(&mut self) {
        let (Some(compositor), Some(layer_shell), Some(queue), Some(state)) = (
            self.compositor.as_ref(),
            self.layer_shell.as_ref(),
            self.event_queue.as_mut(),
            self.wayland_state.as_mut(),
        ) else {
            return;
        };

        // Destroy existing EGL window surfaces cleanly
        for surf in self.surfaces.drain(..) {
            let _ = self.egl_instance.destroy_surface(self.egl_display, surf.egl_surface);
            drop(surf.layer_surface);
        }

        let qh = queue.handle();
        let target = self.target_monitor.trim();

        let mut matched = Vec::new();
        for output in state.output_state.outputs() {
            let info = state.output_state.info(&output);
            let name = info.as_ref().and_then(|i| i.name.clone());
            let (w, h) = info
                .as_ref()
                .and_then(|i| i.logical_size)
                .map(|(w, h)| (w.max(1) as u32, h.max(1) as u32))
                .unwrap_or((self.default_width, self.default_height));

            let include = target.eq_ignore_ascii_case("all")
                || name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(target));

            if include {
                matched.push((Some(output), name, w, h));
            }
        }

        // Fallback to compositor default output if none matched or none enumerated yet
        if matched.is_empty() && target.eq_ignore_ascii_case("all") {
            matched.push((None, None, self.default_width, self.default_height));
        }

        for (out_opt, name, w, h) in matched {
            if let Some(s) = Self::create_output_surface(
                &self.egl_instance,
                self.egl_display,
                self.egl_config,
                compositor,
                layer_shell,
                &qh,
                out_opt.as_ref(),
                name,
                w,
                h,
            ) {
                self.surfaces.push(s);
            }
        }

        let _ = queue.roundtrip(state);
        state.outputs_dirty = false;
    }

    /// Render one frame across all targeted Wayland outputs.
    pub fn render_frame(&mut self, config: &VibConfig, audio: &AudioState, palette: &Palette) {
        if config.target_monitor != self.target_monitor {
            self.target_monitor = config.target_monitor.clone();
            self.rebuild_surfaces();
        }

        let mut outputs_dirty = false;
        if let (Some(queue), Some(state)) = (&mut self.event_queue, &mut self.wayland_state) {
            let _ = queue.dispatch_pending(state);
            let _ = queue.flush();
            outputs_dirty = state.outputs_dirty;

            for surf in &mut self.surfaces {
                let id = surf.layer_surface.wl_surface().id();
                if let Some((w, h)) = state.pending_sizes.remove(&id) {
                    if w != surf.width || h != surf.height {
                        surf.width = w;
                        surf.height = h;
                        surf.wl_egl_surface.resize(w as i32, h as i32, 0, 0);
                    }
                }
            }
        }

        if outputs_dirty {
            self.rebuild_surfaces();
        }

        if self.surfaces.is_empty() {
            if let Some(pbuf) = self.fallback_pbuffer {
                let _ = self.egl_instance.make_current(
                    self.egl_display,
                    Some(pbuf),
                    Some(pbuf),
                    Some(self.egl_context),
                );
                self.renderer
                    .render(config, audio, palette, self.default_width, self.default_height);
                let _ = self.egl_instance.swap_buffers(self.egl_display, pbuf);
            }
            return;
        }

        for surf in &self.surfaces {
            let _ = self.egl_instance.make_current(
                self.egl_display,
                Some(surf.egl_surface),
                Some(surf.egl_surface),
                Some(self.egl_context),
            );
            self.renderer
                .render(config, audio, palette, surf.width, surf.height);
            let _ = self
                .egl_instance
                .swap_buffers(self.egl_display, surf.egl_surface);
        }
    }

    /// Returns true when the renderer has faded out to 0 opacity due to idle silence.
    pub fn is_idle_blackout(&self) -> bool {
        self.renderer.is_idle_blackout()
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.surfaces
            .first()
            .map(|s| (s.width, s.height))
            .unwrap_or((self.default_width, self.default_height))
    }
}

impl Drop for WaylandOverlay {
    fn drop(&mut self) {
        let _ = self
            .egl_instance
            .make_current(self.egl_display, None, None, None);
        for surf in self.surfaces.drain(..) {
            let _ = self
                .egl_instance
                .destroy_surface(self.egl_display, surf.egl_surface);
        }
        if let Some(pbuf) = self.fallback_pbuffer.take() {
            let _ = self.egl_instance.destroy_surface(self.egl_display, pbuf);
        }
        let _ = self
            .egl_instance
            .destroy_context(self.egl_display, self.egl_context);
        let _ = self.egl_instance.terminate(self.egl_display);
    }
}
