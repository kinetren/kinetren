//! Note that this file contains code very similar to [`super::glow_integration`].
//! When making changes to one you often also want to apply it to the other.
//!
//! This is also very complex code, and not very pretty.
//! There is a bunch of improvements we could do,
//! like removing a bunch of `unwraps`.

use std::{cell::RefCell, num::NonZeroU32, rc::Rc, sync::Arc, time::Instant};

use egui_winit::ActionRequested;
use parking_lot::Mutex;
use raw_window_handle::{HasDisplayHandle as _, HasWindowHandle as _};
use winit::{
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

use ahash::HashMap;
use egui::{
    DeferredViewportUiCallback, FullOutput, ImmediateViewport, OrderedViewportIdMap, TexturesDelta,
    ViewportBuilder, ViewportClass, ViewportId, ViewportIdPair, ViewportIdSet, ViewportInfo,
    ViewportOutput,
};
#[cfg(feature = "accesskit")]
use egui_winit::accesskit_winit;
use log::warn;
use winit_integration::UserEvent;

use crate::{
    App, AppCreator, CreationContext, NativeOptions, Result, Storage,
    native::{
        epi_integration::EpiIntegration,
        winit_integration::{EventResult, sleep_if_invisible_or_minimized},
    },
};

use super::{epi_integration, event_loop_context, winit_integration, winit_integration::WinitApp};

// ----------------------------------------------------------------------------
// Types:

pub struct WgpuWinitApp<'app> {
    repaint_proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>,
    app_name: String,
    native_options: NativeOptions,

    /// Set at initialization, then taken and set to `None` in `init_run_state`.
    app_creator: Option<AppCreator<'app>>,

    /// Set when we are actually up and running.
    running: Option<WgpuWinitRunning<'app>>,

    /// An optional pre-existing egui context. If `Some`, it is used instead of
    /// creating a new one via [`winit_integration::create_egui_context`]. Taken during initialization.
    egui_ctx: Option<egui::Context>,
}

/// State that is initialized when the application is first starts running via
/// a Resumed event. On Android this ensures that any graphics state is only
/// initialized once the application has an associated `SurfaceView`.
struct WgpuWinitRunning<'app> {
    integration: EpiIntegration,

    /// The users application.
    app: Box<dyn 'app + App>,

    /// Wrapped in an `Rc<RefCell<…>>` so it can be re-entrantly shared via a weak-pointer.
    shared: Rc<RefCell<SharedState>>,

    pending_deltas: TexturesDelta,
}

impl Drop for WgpuWinitRunning<'_> {
    fn drop(&mut self) {
        // Avoid debug panic when dropping unapplied deltas on teardown
        self.pending_deltas.clear();
    }
}

/// Everything needed by the immediate viewport renderer.\
///
/// This is shared by all viewports.
///
/// Wrapped in an `Rc<RefCell<…>>` so it can be re-entrantly shared via a weak-pointer.
pub struct SharedState {
    egui_ctx: egui::Context,
    viewports: Viewports,
    painter: egui_wgpu::winit::Painter,
    viewport_from_window: HashMap<WindowId, ViewportId>,
    focused_viewport: Option<ViewportId>,
    resized_viewport: Option<ViewportId>,
}

pub type Viewports = egui::OrderedViewportIdMap<Viewport>;

pub struct Viewport {
    ids: ViewportIdPair,
    class: ViewportClass,
    builder: ViewportBuilder,
    deferred_commands: Vec<egui::viewport::ViewportCommand>,
    info: ViewportInfo,
    actions_requested: Vec<ActionRequested>,

    /// Any not yet applied deltas for this viewport.
    pending_delta: TexturesDelta,

    /// `None` for sync viewports.
    viewport_ui_cb: Option<Arc<DeferredViewportUiCallback>>,

    /// Window surface state that's initialized when the app starts running via a Resumed event
    /// and on Android will also be destroyed if the application is paused.
    window: Option<Arc<Window>>,

    /// `window` and `egui_winit` are initialized together.
    egui_winit: Option<egui_winit::State>,
}

impl Drop for Viewport {
    fn drop(&mut self) {
        // Avoid debug panic when dropping unapplied deltas on teardown
        self.pending_delta.clear();
    }
}

// ----------------------------------------------------------------------------

impl<'app> WgpuWinitApp<'app> {
    pub fn new(
        event_loop: &EventLoop<UserEvent>,
        app_name: &str,
        native_options: NativeOptions,
        egui_ctx: Option<egui::Context>,
        app_creator: AppCreator<'app>,
    ) -> Self {
        profiling::function_scope!();

        #[cfg(feature = "__screenshot")]
        assert!(
            std::env::var("EFRAME_SCREENSHOT_TO").is_err(),
            "EFRAME_SCREENSHOT_TO not yet implemented for wgpu backend"
        );

        Self {
            repaint_proxy: Arc::new(Mutex::new(event_loop.create_proxy())),
            app_name: app_name.to_owned(),
            native_options,
            running: None,
            app_creator: Some(app_creator),
            egui_ctx,
        }
    }

    /// Create a window for all viewports lacking one.
    fn initialized_all_windows(&mut self, event_loop: &ActiveEventLoop) {
        let Some(running) = &mut self.running else {
            return;
        };
        let mut shared = running.shared.borrow_mut();
        let SharedState {
            viewports,
            painter,
            viewport_from_window,
            ..
        } = &mut *shared;

        for viewport in viewports.values_mut() {
            viewport.initialize_window(
                event_loop,
                &running.integration.egui_ctx,
                viewport_from_window,
                painter,
            );
        }
    }

    #[cfg(target_os = "android")]
    fn recreate_window(&self, event_loop: &ActiveEventLoop, running: &WgpuWinitRunning<'app>) {
        let SharedState {
            egui_ctx,
            viewports,
            viewport_from_window,
            painter,
            ..
        } = &mut *running.shared.borrow_mut();

        initialize_or_update_viewport(
            viewports,
            ViewportIdPair::ROOT,
            ViewportClass::Root,
            self.native_options.viewport.clone(),
            None,
            painter,
        )
        .initialize_window(event_loop, egui_ctx, viewport_from_window, painter);
    }

    #[cfg(target_os = "android")]
    fn drop_window(&mut self) -> Result<(), egui_wgpu::WgpuError> {
        if let Some(running) = &mut self.running {
            let mut shared = running.shared.borrow_mut();
            shared.viewports.remove(&ViewportId::ROOT);
            pollster::block_on(shared.painter.set_window(ViewportId::ROOT, None))?;
        }
        Ok(())
    }

    fn init_run_state(
        &mut self,
        egui_ctx: egui::Context,
        event_loop: &ActiveEventLoop,
        storage: Option<Box<dyn Storage>>,
        window: Window,
        builder: ViewportBuilder,
    ) -> crate::Result<&mut WgpuWinitRunning<'app>> {
        profiling::function_scope!();
        // Inject the display handle into the wgpu setup so that wgpu can create
        // surfaces on platforms that require it (e.g. GLES on Wayland).
        let mut wgpu_options = self.native_options.wgpu_options.clone();
        // kinetren patch (partial-repaint D2, D3): a failed acquire owes a present; the path's preconditions
        crate::native::partial::watch_status(&mut wgpu_options);
        crate::native::partial::allow(
            self.native_options.multisampling.into(),
            self.native_options.depth_buffer > 0 || self.native_options.stencil_buffer > 0,
            self.native_options.viewport.transparent.unwrap_or(false),
        );
        if let egui_wgpu::WgpuSetup::CreateNew(ref mut create_new) = wgpu_options.wgpu_setup
            && create_new.display_handle.is_none()
        {
            create_new.display_handle = Some(Box::new(event_loop.owned_display_handle()));
        }
        let mut painter = pollster::block_on(egui_wgpu::winit::Painter::new(
            egui_ctx.clone(),
            wgpu_options,
            self.native_options.viewport.transparent.unwrap_or(false),
            egui_wgpu::RendererOptions {
                msaa_samples: self.native_options.multisampling as _,
                depth_stencil_format: egui_wgpu::depth_format_from_bits(
                    self.native_options.depth_buffer,
                    self.native_options.stencil_buffer,
                ),
                dithering: self.native_options.dithering,
                ..Default::default()
            },
        ));

        let mut viewport_info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut viewport_info, &egui_ctx, &window, true);

        {
            // Tell egui right away about native_pixels_per_point etc,
            // so that the app knows about it during app creation:
            let pixels_per_point = egui_winit::pixels_per_point(&egui_ctx, &window);

            egui_ctx.input_mut(|i| {
                i.raw
                    .viewports
                    .insert(ViewportId::ROOT, viewport_info.clone());
                i.pixels_per_point = pixels_per_point;
            });
        }

        let window = Arc::new(window);

        {
            profiling::scope!("set_window");
            pollster::block_on(painter.set_window(ViewportId::ROOT, Some(Arc::clone(&window))))?;
        }

        let wgpu_render_state = painter.render_state();

        let integration = EpiIntegration::new(
            egui_ctx.clone(),
            &window,
            &self.app_name,
            &self.native_options,
            storage,
            #[cfg(feature = "glow")]
            None,
            #[cfg(feature = "glow")]
            None,
            wgpu_render_state.clone(),
        );

        {
            let event_loop_proxy = Arc::clone(&self.repaint_proxy);

            egui_ctx.set_request_repaint_callback(move |info| {
                log::trace!("request_repaint_callback: {info:?}");
                // kinetren patch: no earlier than the app's floor after the last frame (`pace`)
                let when = super::pace::due(Instant::now(), info.delay);
                let cumulative_pass_nr = info.current_cumulative_pass_nr;

                event_loop_proxy
                    .lock()
                    .send_event(UserEvent::RequestRepaint {
                        when,
                        cumulative_pass_nr,
                        viewport_id: info.viewport_id,
                    })
                    .ok();
            });
        }

        #[allow(clippy::allow_attributes, unused_mut)] // used for accesskit
        let mut egui_winit = egui_winit::State::new(
            egui_ctx.clone(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            event_loop.system_theme(),
            painter.max_texture_side(),
        );

        #[cfg(feature = "accesskit")]
        {
            let event_loop_proxy = self.repaint_proxy.lock().clone();
            egui_winit.init_accesskit(event_loop, &window, event_loop_proxy);
        }

        let app_creator = std::mem::take(&mut self.app_creator)
            .expect("Single-use AppCreator has unexpectedly already been taken");

        crate::maybe_attach_inspection_plugin(&egui_ctx, Some(self.app_name.clone()));

        let cc = CreationContext {
            egui_ctx: egui_ctx.clone(),
            integration_info: integration.frame.info().clone(),
            storage: integration.frame.storage(),
            #[cfg(feature = "glow")]
            gl: None,
            #[cfg(feature = "glow")]
            get_proc_address: None,
            wgpu_render_state,
            window: Some(Arc::clone(&window)),
            raw_display_handle: window.display_handle().map(|h| h.as_raw()),
            raw_window_handle: window.window_handle().map(|h| h.as_raw()),
        };
        let app = {
            profiling::scope!("user_app_creator");
            app_creator(&cc).map_err(crate::Error::AppCreation)?
        };

        let mut viewport_from_window = HashMap::default();
        viewport_from_window.insert(window.id(), ViewportId::ROOT);

        let mut viewports = Viewports::default();
        viewports.insert(
            ViewportId::ROOT,
            Viewport {
                ids: ViewportIdPair::ROOT,
                class: ViewportClass::Root,
                builder,
                deferred_commands: vec![],
                info: viewport_info,
                actions_requested: Default::default(),
                viewport_ui_cb: None,
                window: Some(window),
                egui_winit: Some(egui_winit),
                pending_delta: Default::default(),
            },
        );

        let shared = Rc::new(RefCell::new(SharedState {
            egui_ctx,
            viewport_from_window,
            viewports,
            painter,
            focused_viewport: Some(ViewportId::ROOT),
            resized_viewport: None,
        }));

        {
            // Create a weak pointer so that we don't keep state alive for too long.
            let shared = Rc::downgrade(&shared);
            let beginning = integration.beginning;

            egui::Context::set_immediate_viewport_renderer(move |_egui_ctx, immediate_viewport| {
                if let Some(shared) = shared.upgrade() {
                    render_immediate_viewport(beginning, &shared, immediate_viewport);
                } else {
                    log::warn!("render_sync_callback called after window closed");
                }
            });
        }

        Ok(self.running.insert(WgpuWinitRunning {
            integration,
            app,
            shared,
            pending_deltas: Default::default(),
        }))
    }
}

impl WinitApp for WgpuWinitApp<'_> {
    fn egui_ctx(&self) -> Option<&egui::Context> {
        self.running.as_ref().map(|r| &r.integration.egui_ctx)
    }

    fn window(&self, window_id: WindowId) -> Option<Arc<Window>> {
        self.running
            .as_ref()
            .and_then(|r| {
                let shared = r.shared.borrow();
                let id = shared.viewport_from_window.get(&window_id)?;
                shared.viewports.get(id).map(|v| v.window.clone())
            })
            .flatten()
    }

    fn window_id_from_viewport_id(&self, id: ViewportId) -> Option<WindowId> {
        Some(
            self.running
                .as_ref()?
                .shared
                .borrow()
                .viewports
                .get(&id)?
                .window
                .as_ref()?
                .id(),
        )
    }

    fn save(&mut self) {
        log::debug!("WinitApp::save called");
        if let Some(running) = self.running.as_mut() {
            running.save();
        }
    }

    fn save_and_destroy(&mut self) {
        if let Some(mut running) = self.running.take() {
            running.save_and_destroy();
        }
    }

    fn run_ui_and_paint(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
    ) -> Result<EventResult> {
        self.initialized_all_windows(event_loop);

        if let Some(running) = &mut self.running {
            running.run_ui_and_paint(window_id, event_loop)
        } else {
            Ok(EventResult::Wait)
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) -> crate::Result<EventResult> {
        log::debug!("Event::Resumed");

        let running = if let Some(running) = &self.running {
            #[cfg(target_os = "android")]
            self.recreate_window(event_loop, running);
            running
        } else {
            let storage = if let Some(file) = &self.native_options.persistence_path {
                epi_integration::create_storage_with_file(file)
            } else {
                epi_integration::create_storage(
                    self.native_options
                        .viewport
                        .app_id
                        .as_ref()
                        .unwrap_or(&self.app_name),
                )
            };
            let egui_ctx = self
                .egui_ctx
                .take()
                .unwrap_or_else(|| winit_integration::create_egui_context(storage.as_deref()));
            let (window, builder) = create_window(
                &egui_ctx,
                event_loop,
                storage.as_deref(),
                &mut self.native_options,
            )?;
            self.init_run_state(egui_ctx, event_loop, storage, window, builder)?
        };

        let viewport = &running.shared.borrow().viewports[&ViewportId::ROOT];
        if let Some(window) = &viewport.window {
            Ok(EventResult::RepaintNow(window.id()))
        } else {
            Ok(EventResult::Wait)
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) -> crate::Result<EventResult> {
        #[cfg(target_os = "android")]
        self.drop_window()?;
        Ok(EventResult::Save)
    }

    fn device_event(
        &mut self,
        _: &ActiveEventLoop,
        _: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) -> crate::Result<EventResult> {
        if let winit::event::DeviceEvent::MouseMotion { delta } = event
            && let Some(running) = &mut self.running
        {
            let mut shared = running.shared.borrow_mut();
            if let Some(viewport) = shared
                .focused_viewport
                .and_then(|viewport| shared.viewports.get_mut(&viewport))
                && let Some(window) = viewport.window.as_ref()
            {
                if !window.has_focus()
                    && !viewport
                        .egui_winit
                        .as_ref()
                        .map(|state| state.is_any_pointer_button_down())
                        .unwrap_or(false)
                {
                    return Ok(EventResult::Wait);
                }

                if let Some(egui_winit) = viewport.egui_winit.as_mut()
                    && egui_winit.on_mouse_motion(delta)
                {
                    return Ok(EventResult::RepaintNext(window.id()));
                }
            }
        }

        Ok(EventResult::Wait)
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: winit::event::WindowEvent,
    ) -> crate::Result<EventResult> {
        self.initialized_all_windows(event_loop);

        if let Some(running) = &mut self.running {
            Ok(running.on_window_event(window_id, &event))
        } else {
            // running is removed to get ready for exiting
            Ok(EventResult::Exit)
        }
    }

    #[cfg(feature = "accesskit")]
    fn on_accesskit_event(&mut self, event: accesskit_winit::Event) -> crate::Result<EventResult> {
        if let Some(running) = &mut self.running {
            let mut shared_lock = running.shared.borrow_mut();
            let SharedState {
                viewport_from_window,
                viewports,
                ..
            } = &mut *shared_lock;
            if let Some(viewport) = viewport_from_window
                .get(&event.window_id)
                .and_then(|id| viewports.get_mut(id))
                && let Some(egui_winit) = &mut viewport.egui_winit
            {
                return Ok(winit_integration::on_accesskit_window_event(
                    egui_winit,
                    event.window_id,
                    &event.window_event,
                ));
            }
        }

        Ok(EventResult::Wait)
    }
}

impl WgpuWinitRunning<'_> {
    /// Saves the application state
    fn save(&mut self) {
        let shared = self.shared.borrow();
        // This is done because of the "save on suspend" logic on Android. Once the application is suspended, there is no window associated to it.
        let window = if let Some(Viewport { window, .. }) = shared.viewports.get(&ViewportId::ROOT)
        {
            window.as_deref()
        } else {
            None
        };
        self.integration.save(self.app.as_mut(), window);
    }

    fn save_and_destroy(&mut self) {
        profiling::function_scope!();

        self.save();

        #[cfg(feature = "glow")]
        self.app.on_exit(None);

        #[cfg(not(feature = "glow"))]
        self.app.on_exit();

        let mut shared = self.shared.borrow_mut();
        shared.painter.destroy();
    }

    /// This is called both for the root viewport, and all deferred viewports
    fn run_ui_and_paint(
        &mut self,
        window_id: WindowId,
        event_loop: &ActiveEventLoop,
    ) -> Result<EventResult> {
        profiling::function_scope!();

        let Some(viewport_id) = self
            .shared
            .borrow()
            .viewport_from_window
            .get(&window_id)
            .copied()
        else {
            return Ok(EventResult::Wait);
        };

        profiling::finish_frame!();

        let Self {
            app,
            integration,
            shared,
            pending_deltas,
        } = self;

        let mut frame_timer = crate::stopwatch::Stopwatch::new();
        frame_timer.start();

        let (viewport_ui_cb, raw_input, is_visible, show_ui) = {
            profiling::scope!("Prepare");
            let mut shared_lock = shared.borrow_mut();

            let SharedState {
                viewports, painter, ..
            } = &mut *shared_lock;

            if viewport_id != ViewportId::ROOT {
                let Some(viewport) = viewports.get(&viewport_id) else {
                    return Ok(EventResult::Wait);
                };

                if viewport.viewport_ui_cb.is_none() {
                    // This will only happen if this is an immediate viewport.
                    // That means that the viewport cannot be rendered by itself and needs his parent to be rendered.
                    if let Some(viewport) = viewports.get(&viewport.ids.parent)
                        && let Some(window) = viewport.window.as_ref()
                    {
                        return Ok(EventResult::RepaintNext(window.id()));
                    }
                    return Ok(EventResult::Wait);
                }
            }

            let Some(viewport) = viewports.get_mut(&viewport_id) else {
                return Ok(EventResult::Wait);
            };

            let Viewport {
                viewport_ui_cb,
                window,
                egui_winit,
                info,
                ..
            } = viewport;

            let viewport_ui_cb = viewport_ui_cb.clone();

            let Some(window) = window else {
                return Ok(EventResult::Wait);
            };
            egui_winit::update_viewport_info(info, &integration.egui_ctx, window, false);

            let is_visible = viewport.info.visible().unwrap_or(true);

            {
                profiling::scope!("set_window");
                pollster::block_on(painter.set_window(viewport_id, Some(Arc::clone(window))))?;
            }

            let Some(egui_winit) = egui_winit.as_mut() else {
                return Ok(EventResult::Wait);
            };
            let mut raw_input = egui_winit.take_egui_input(window);

            let show_ui = is_visible || is_viewport_or_descendant_visible(viewports, viewport_id);

            integration.pre_update();

            raw_input.time = Some(integration.beginning.elapsed().as_secs_f64());
            raw_input.viewports = viewports
                .iter()
                .map(|(id, viewport)| (*id, viewport.info.clone()))
                .collect();

            painter.handle_screenshots(&mut raw_input.events);

            (viewport_ui_cb, raw_input, is_visible, show_ui)
        };
        // kinetren patch: what started this frame (see `unchanged_frame`)
        let started_by = still_frame::Start::of(&raw_input);

        if !show_ui {
            // Nothing will be shown, so we run no egui pass at all.
            // That way all ui state is left untouched, and is still there
            // when this viewport becomes visible again.
            let is_root_viewport = viewport_ui_cb.is_none();
            if is_root_viewport {
                // The app logic keeps ticking, so it can e.g. ask to be shown again:
                let egui::LogicOutput {
                    platform_output,
                    viewport_commands,
                } = integration.update_logic_only(app.as_mut(), raw_input);

                let mut shared_mut = shared.borrow_mut();
                let SharedState { viewports, .. } = &mut *shared_mut;

                if let Some(viewport) = viewports.get_mut(&viewport_id) {
                    viewport.info.events.clear(); // they should have been processed
                    if let Viewport {
                        window: Some(window),
                        egui_winit: Some(egui_winit),
                        ..
                    } = viewport
                    {
                        egui_winit.handle_platform_output_with_event_loop(
                            window,
                            event_loop,
                            platform_output,
                        );
                    }
                }

                for (id, commands) in viewport_commands {
                    if let Some(viewport) = viewports.get_mut(&id) {
                        viewport.process_commands(&integration.egui_ctx, commands);
                    }
                }
            }

            sleep_if_invisible_or_minimized(
                shared
                    .borrow()
                    .viewports
                    .get(&viewport_id)
                    .and_then(|viewport| viewport.window.as_deref()),
            );

            return Ok(if integration.should_close() {
                EventResult::CloseRequested
            } else {
                EventResult::Wait
            });
        }

        // ------------------------------------------------------------

        // Runs the update, which could call immediate viewports,
        // so make sure we hold no locks here!
        let full_output = integration.update(app.as_mut(), viewport_ui_cb.as_deref(), raw_input);

        // ------------------------------------------------------------

        let mut shared_mut = shared.borrow_mut();

        let SharedState {
            egui_ctx,
            viewports,
            painter,
            viewport_from_window,
            ..
        } = &mut *shared_mut;

        let FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            viewport_output,
        } = full_output;

        pending_deltas.append(textures_delta);

        remove_viewports_not_in(viewports, painter, viewport_from_window, &viewport_output);

        let Some(viewport) = viewports.get_mut(&viewport_id) else {
            return Ok(EventResult::Wait);
        };

        viewport.info.events.clear(); // they should have been processed

        let Viewport {
            window: Some(window),
            egui_winit: Some(egui_winit),
            ..
        } = viewport
        else {
            return Ok(EventResult::Wait);
        };

        egui_winit.handle_platform_output_with_event_loop(window, event_loop, platform_output);

        let vsync_secs = if is_visible {
            let mut screenshot_commands = vec![];
            viewport.actions_requested.retain(|cmd| {
                if let ActionRequested::Screenshot(info) = cmd {
                    screenshot_commands.push(info.clone());
                    false
                } else {
                    true
                }
            });
            let clear_color = app.clear_color(&egui_ctx.global_style().visuals);
            // kinetren patch: a pointer move (or egui's empty frame after one) that drew exactly what is on screen
            // is neither tessellated nor painted again; a frame that paints draws only its damage into the
            // viewport's kept target and presents it whole (partial-repaint)
            let size = {
                let size = window.inner_size();
                [size.width, size.height]
            };
            let decision = still_frame::frame(
                viewport_id,
                started_by,
                std::time::Instant::now(),
                size,
                pixels_per_point,
                clear_color,
                egui_ctx.tessellation_options(|o| *o),
                &shapes,
                pending_deltas,
                !screenshot_commands.is_empty(),
                crate::native::partial::owed(viewport_id),
            );
            let partial_on = painter
                .render_state()
                .is_some_and(|rs| crate::native::partial::on(rs.target_format, clear_color));
            let vsync_secs = match decision {
                None => 0.0,
                Some(damage) if partial_on => crate::native::partial::paint(
                    painter,
                    viewport_id,
                    egui_ctx,
                    shapes,
                    damage,
                    pixels_per_point,
                    clear_color,
                    pending_deltas,
                    screenshot_commands,
                    window,
                    size,
                ),
                Some(_) => {
                    let clipped_primitives = egui_ctx.tessellate(shapes, pixels_per_point);
                    crate::native::partial::presenting(viewport_id, || {
                        painter.paint_and_update_textures(
                            viewport_id,
                            pixels_per_point,
                            clear_color,
                            &clipped_primitives,
                            pending_deltas,
                            screenshot_commands,
                            window,
                        )
                    })
                }
            };

            for action in viewport.actions_requested.drain(..) {
                match action {
                    ActionRequested::Screenshot { .. } => {
                        // already handled above
                    }
                    ActionRequested::Cut => {
                        egui_winit.egui_input_mut().events.push(egui::Event::Cut);
                    }
                    ActionRequested::Copy => {
                        egui_winit.egui_input_mut().events.push(egui::Event::Copy);
                    }
                    ActionRequested::Paste => {
                        if let Some(contents) = egui_winit.clipboard_text() {
                            let contents = contents.replace("\r\n", "\n");
                            if !contents.is_empty() {
                                egui_winit
                                    .egui_input_mut()
                                    .events
                                    .push(egui::Event::Paste(contents));
                            }
                        }
                    }
                }
            }

            integration.post_rendering(window);

            vsync_secs
        } else {
            0.0
        };

        let active_viewports_ids: ViewportIdSet = viewport_output.keys().copied().collect();

        handle_viewport_output(
            &integration.egui_ctx,
            &viewport_output,
            viewports,
            painter,
            viewport_from_window,
        );

        // Prune dead viewports:
        viewports.retain(|id, _| active_viewports_ids.contains(id));
        viewport_from_window.retain(|_, id| active_viewports_ids.contains(id));
        painter.gc_viewports(&active_viewports_ids);
        if let Some(rs) = painter.render_state() {
            crate::native::partial::gc(&mut rs.renderer.write(), &rs.device, &active_viewports_ids);
        }

        let window = viewport_from_window
            .get(&window_id)
            .and_then(|id| viewports.get(id))
            .and_then(|vp| vp.window.as_ref());

        integration.report_frame_time(frame_timer.total_time_sec() - vsync_secs); // don't count auto-save time as part of regular frame time

        integration.maybe_autosave(app.as_mut(), window.map(|w| w.as_ref()));

        sleep_if_invisible_or_minimized(window.map(|window| window.as_ref()));

        if integration.should_close() {
            Ok(EventResult::CloseRequested)
        } else {
            Ok(EventResult::Wait)
        }
    }

    fn on_window_event(
        &mut self,
        window_id: WindowId,
        event: &winit::event::WindowEvent,
    ) -> EventResult {
        let Self {
            integration,
            shared,
            ..
        } = self;
        let mut shared = shared.borrow_mut();

        let viewport_id = shared.viewport_from_window.get(&window_id).copied();

        // On Windows, if a window is resized by the user, it should repaint synchronously, inside the
        // event handler. If this is not done, the compositor will assume that the window does not want
        // to redraw and continue ahead.
        //
        // In eframe's case, that causes the window to rapidly flicker, as it struggles to deliver
        // new frames to the compositor in time. The flickering is technically glutin or glow's fault, but we should be responding properly
        // to resizes anyway, as doing so avoids dropping frames.
        //
        // See: https://github.com/emilk/egui/issues/903
        let mut repaint_asap = false;

        // On MacOS the asap repaint is not enough. The drawn frames must be synchronized with
        // the CoreAnimation transactions driving the window resize process.
        //
        // Thus, Painter, responsible for wgpu surfaces and their resize, has to be notified of the
        // resize lifecycle, yet winit does not provide any events for that. To work around,
        // the last resized viewport is tracked until a later event outside the live resize stream
        // is received.
        //
        // AppKit can emit `Moved` events during top/left live resize because the window origin
        // changes along with the content size. Treat those as part of live resize on macOS.
        //
        // See: https://github.com/emilk/egui/issues/903
        let event_keeps_resize_active = matches!(event, winit::event::WindowEvent::Resized(_))
            || (cfg!(target_os = "macos") && matches!(event, winit::event::WindowEvent::Moved(_)));

        if !event_keeps_resize_active
            && let Some(id) = viewport_id
            && shared.resized_viewport == viewport_id
        {
            shared.painter.on_window_resize_state_change(id, false);
            shared.resized_viewport = None;
        }

        match event {
            winit::event::WindowEvent::Focused(focused) => {
                let focused = if cfg!(target_os = "macos")
                    && let Some(viewport_id) = viewport_id
                    && let Some(viewport) = shared.viewports.get(&viewport_id)
                    && let Some(window) = &viewport.window
                {
                    // TODO(emilk): remove this work-around once we update winit
                    // https://github.com/rust-windowing/winit/issues/4371
                    // https://github.com/emilk/egui/issues/7588
                    window.has_focus()
                } else {
                    *focused
                };

                shared.focused_viewport = focused.then_some(viewport_id).flatten();
            }

            winit::event::WindowEvent::Resized(physical_size) => {
                // Resize with 0 width and height is used by winit to signal a minimize event on Windows.
                // See: https://github.com/rust-windowing/winit/issues/208
                // This solves an issue where the app would panic when minimizing on Windows.
                if let Some(id) = viewport_id
                    && let (Some(width), Some(height)) = (
                        NonZeroU32::new(physical_size.width),
                        NonZeroU32::new(physical_size.height),
                    )
                {
                    if shared.resized_viewport != viewport_id {
                        shared.resized_viewport = viewport_id;
                        shared.painter.on_window_resize_state_change(id, true);
                    }
                    shared.painter.on_window_resized(id, width, height);
                    repaint_asap = true;
                }
            }

            winit::event::WindowEvent::Occluded(is_occluded) => {
                if let Some(viewport_id) = viewport_id
                    && let Some(viewport) = shared.viewports.get_mut(&viewport_id)
                {
                    viewport.info.occluded = Some(*is_occluded);
                }
            }

            winit::event::WindowEvent::CloseRequested => {
                if viewport_id == Some(ViewportId::ROOT) && integration.should_close() {
                    log::debug!(
                        "Received WindowEvent::CloseRequested for main viewport - shutting down."
                    );
                    return EventResult::CloseRequested;
                }

                log::debug!("Received WindowEvent::CloseRequested for viewport {viewport_id:?}");

                if let Some(viewport_id) = viewport_id
                    && let Some(viewport) = shared.viewports.get_mut(&viewport_id)
                {
                    // Tell viewport it should close:
                    viewport.info.events.push(egui::ViewportEvent::Close);

                    // We may need to repaint both us and our parent to close the window,
                    // and perhaps twice (once to notice the close-event, once again to enforce it).
                    // `request_repaint_of` does a double-repaint though:
                    integration.egui_ctx.request_repaint_of(viewport_id);
                    integration.egui_ctx.request_repaint_of(viewport.ids.parent);
                }
            }

            _ => {}
        }

        let event_response = viewport_id
            .and_then(|viewport_id| {
                let viewport = shared.viewports.get_mut(&viewport_id)?;
                Some(integration.on_window_event(
                    viewport.window.as_deref()?,
                    viewport.egui_winit.as_mut()?,
                    event,
                ))
            })
            .unwrap_or_default();

        if integration.should_close() {
            EventResult::CloseRequested
        } else if event_response.repaint {
            if repaint_asap {
                EventResult::RepaintNow(window_id)
            } else {
                EventResult::RepaintNext(window_id)
            }
        } else {
            EventResult::Wait
        }
    }
}

impl Viewport {
    /// Apply the commands, or defer them until we have a window.
    fn process_commands(
        &mut self,
        egui_ctx: &egui::Context,
        mut commands: Vec<egui::ViewportCommand>,
    ) {
        self.deferred_commands.append(&mut commands);

        if let Some(window) = self.window.as_ref() {
            egui_winit::process_viewport_commands(
                egui_ctx,
                &mut self.info,
                std::mem::take(&mut self.deferred_commands),
                window,
                &mut self.actions_requested,
            );
        }
    }

    /// Create winit window, if needed.
    fn initialize_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        egui_ctx: &egui::Context,
        windows_id: &mut HashMap<WindowId, ViewportId>,
        painter: &mut egui_wgpu::winit::Painter,
    ) {
        if self.window.is_some() {
            return; // we already have one
        }

        profiling::function_scope!();

        let viewport_id = self.ids.this;

        match egui_winit::create_window(egui_ctx, event_loop, &self.builder) {
            Ok(window) => {
                windows_id.insert(window.id(), viewport_id);

                let window = Arc::new(window);

                if let Err(err) =
                    pollster::block_on(painter.set_window(viewport_id, Some(Arc::clone(&window))))
                {
                    log::error!("on set_window: viewport_id {viewport_id:?} {err}");
                }

                self.egui_winit = Some(egui_winit::State::new(
                    egui_ctx.clone(),
                    viewport_id,
                    event_loop,
                    Some(window.scale_factor() as f32),
                    event_loop.system_theme(),
                    painter.max_texture_side(),
                ));

                egui_winit::update_viewport_info(&mut self.info, egui_ctx, &window, true);
                self.window = Some(window);
            }
            Err(err) => {
                log::error!("Failed to create window: {err}");
            }
        }
    }
}

fn create_window(
    egui_ctx: &egui::Context,
    event_loop: &ActiveEventLoop,
    storage: Option<&dyn Storage>,
    native_options: &mut NativeOptions,
) -> Result<(Window, ViewportBuilder), winit::error::OsError> {
    profiling::function_scope!();

    let window_settings = epi_integration::load_window_settings(storage);
    let viewport_builder = epi_integration::viewport_builder(
        egui_ctx.zoom_factor(),
        event_loop,
        native_options,
        window_settings,
    )
    .with_visible(false); // Start hidden until we render the first frame to fix white flash on startup (https://github.com/emilk/egui/pull/3631)

    let window = egui_winit::create_window(egui_ctx, event_loop, &viewport_builder)?;
    epi_integration::apply_window_settings(&window, window_settings);
    Ok((window, viewport_builder))
}

/// Is this viewport, or any of its (transitive) descendant viewports, visible?
///
/// Immediate viewports are rendered inline while their parent's UI runs, so even
/// if this viewport's window is occluded or minimized we must still run its UI to
/// give any visible descendant a chance to be painted.
fn is_viewport_or_descendant_visible(viewports: &Viewports, viewport_id: ViewportId) -> bool {
    let Some(viewport) = viewports.get(&viewport_id) else {
        return false;
    };
    if viewport.info.visible().unwrap_or(true) {
        return true;
    }
    viewports.values().any(|child| {
        child.ids.parent == viewport_id
            && child.ids.this != viewport_id
            && is_viewport_or_descendant_visible(viewports, child.ids.this)
    })
}

fn render_immediate_viewport(
    beginning: Instant,
    shared: &RefCell<SharedState>,
    immediate_viewport: ImmediateViewport<'_>,
) {
    profiling::function_scope!();

    let ImmediateViewport {
        ids,
        builder,
        mut viewport_ui_cb,
    } = immediate_viewport;

    let input = {
        let SharedState {
            egui_ctx,
            viewports,
            painter,
            viewport_from_window,
            ..
        } = &mut *shared.borrow_mut();

        let viewport = initialize_or_update_viewport(
            viewports,
            ids,
            ViewportClass::Immediate,
            builder,
            None,
            painter,
        );
        if viewport.window.is_none() {
            event_loop_context::with_current_event_loop(|event_loop| {
                viewport.initialize_window(event_loop, egui_ctx, viewport_from_window, painter);
            });
        }

        let (Some(window), Some(egui_winit)) = (&viewport.window, &mut viewport.egui_winit) else {
            return;
        };
        egui_winit::update_viewport_info(&mut viewport.info, egui_ctx, window, false);

        let mut input = egui_winit.take_egui_input(window);
        input.viewports = viewports
            .iter()
            .map(|(id, viewport)| (*id, viewport.info.clone()))
            .collect();
        input.time = Some(beginning.elapsed().as_secs_f64());
        input
    };

    let egui_ctx = shared.borrow().egui_ctx.clone();

    // ------------------------------------------

    // Run the user code, which could re-entrantly call this function again (!).
    // Make sure no locks are held during this call.
    let egui::FullOutput {
        platform_output,
        textures_delta,
        shapes,
        pixels_per_point,
        viewport_output,
    } = egui_ctx.run_ui(input, |ui| {
        viewport_ui_cb(ui);
    });

    // ------------------------------------------

    let mut shared_mut = shared.borrow_mut();
    let SharedState {
        viewports,
        painter,
        viewport_from_window,
        ..
    } = &mut *shared_mut;

    let Some(viewport) = viewports.get_mut(&ids.this) else {
        warn!("Viewport disappeared unexpectedly!");
        return;
    };
    viewport.pending_delta.append(textures_delta);

    viewport.info.events.clear(); // they should have been processed
    let (Some(egui_winit), Some(window)) = (&mut viewport.egui_winit, &viewport.window) else {
        return;
    };

    {
        profiling::scope!("set_window");
        if let Err(err) = pollster::block_on(painter.set_window(ids.this, Some(Arc::clone(window))))
        {
            log::error!(
                "when rendering viewport_id={:?}, set_window Error {err}",
                ids.this
            );
        }
    }

    let clipped_primitives = egui_ctx.tessellate(shapes, pixels_per_point);
    painter.paint_and_update_textures(
        ids.this,
        pixels_per_point,
        [0.0, 0.0, 0.0, 0.0],
        &clipped_primitives,
        &mut viewport.pending_delta,
        vec![],
        window,
    );

    egui_winit.handle_platform_output(window, platform_output);

    handle_viewport_output(
        &egui_ctx,
        &viewport_output,
        viewports,
        painter,
        viewport_from_window,
    );
}

pub(crate) fn remove_viewports_not_in(
    viewports: &mut Viewports,
    painter: &mut egui_wgpu::winit::Painter,
    viewport_from_window: &mut HashMap<WindowId, ViewportId>,
    viewport_output: &OrderedViewportIdMap<ViewportOutput>,
) {
    let active_viewports_ids: ViewportIdSet = viewport_output.keys().copied().collect();

    // Prune dead viewports:
    viewports.retain(|id, _| active_viewports_ids.contains(id));
    viewport_from_window.retain(|_, id| active_viewports_ids.contains(id));
    painter.gc_viewports(&active_viewports_ids);
    if let Some(rs) = painter.render_state() {
        crate::native::partial::gc(&mut rs.renderer.write(), &rs.device, &active_viewports_ids);
    }
}

/// Add new viewports, and update existing ones:
fn handle_viewport_output(
    egui_ctx: &egui::Context,
    viewport_output: &OrderedViewportIdMap<ViewportOutput>,
    viewports: &mut Viewports,
    painter: &mut egui_wgpu::winit::Painter,
    viewport_from_window: &mut HashMap<WindowId, ViewportId>,
) {
    for (
        viewport_id,
        ViewportOutput {
            parent,
            class,
            builder,
            viewport_ui_cb,
            commands,
            repaint_delay: _, // ignored - we listened to the repaint callback instead
        },
    ) in viewport_output.clone()
    {
        let ids = ViewportIdPair::from_self_and_parent(viewport_id, parent);

        let viewport =
            initialize_or_update_viewport(viewports, ids, class, builder, viewport_ui_cb, painter);

        let old_inner_size = viewport.window.as_ref().map(|window| window.inner_size());

        viewport.process_commands(egui_ctx, commands);

        // For Wayland : https://github.com/emilk/egui/issues/4196
        if cfg!(target_os = "linux")
            && let Some(window) = viewport.window.as_ref()
            && let Some(old_inner_size) = old_inner_size
        {
            let new_inner_size = window.inner_size();
            if new_inner_size != old_inner_size
                && let (Some(width), Some(height)) = (
                    NonZeroU32::new(new_inner_size.width),
                    NonZeroU32::new(new_inner_size.height),
                )
            {
                painter.on_window_resized(viewport_id, width, height);
            }
        }
    }

    remove_viewports_not_in(viewports, painter, viewport_from_window, viewport_output);
}

fn initialize_or_update_viewport<'a>(
    viewports: &'a mut Viewports,
    ids: ViewportIdPair,
    class: ViewportClass,
    mut builder: ViewportBuilder,
    viewport_ui_cb: Option<Arc<dyn Fn(&mut egui::Ui) + Send + Sync>>,
    painter: &mut egui_wgpu::winit::Painter,
) -> &'a mut Viewport {
    use std::collections::btree_map::Entry;

    profiling::function_scope!();

    if builder.icon.is_none() {
        // Inherit icon from parent
        builder.icon = viewports
            .get_mut(&ids.parent)
            .and_then(|vp| vp.builder.icon.clone());
    }

    match viewports.entry(ids.this) {
        Entry::Vacant(entry) => {
            // New viewport:
            log::debug!("Creating new viewport {:?} ({:?})", ids.this, builder.title);
            entry.insert(Viewport {
                ids,
                class,
                builder,
                deferred_commands: vec![],
                info: Default::default(),
                actions_requested: Vec::new(),
                viewport_ui_cb,
                window: None,
                egui_winit: None,
                pending_delta: Default::default(),
            })
        }

        Entry::Occupied(mut entry) => {
            // Patch an existing viewport:
            let viewport = entry.get_mut();

            viewport.class = class;
            viewport.ids.parent = ids.parent;
            viewport.viewport_ui_cb = viewport_ui_cb;

            let (mut delta_commands, recreate) = viewport.builder.patch(builder);

            if recreate {
                log::debug!(
                    "Recreating window for viewport {:?} ({:?})",
                    ids.this,
                    viewport.builder.title
                );
                viewport.window = None;
                viewport.egui_winit = None;
                if let Err(err) = pollster::block_on(painter.set_window(viewport.ids.this, None)) {
                    log::error!(
                        "when rendering viewport_id={:?}, set_window Error {err}",
                        viewport.ids.this
                    );
                }
            }

            viewport.deferred_commands.append(&mut delta_commands);

            entry.into_mut()
        }
    }
}

/// kinetren patch (see `KINETREN.md`): a frame whose input was only pointer moves, or an empty frame within
/// `AFTER_MOVE` of one (egui's follow-up, a windowing event of the same move), and whose tessellated output, textures, size, scale and clear colour equal the frame painted before, is
/// not painted: the window already shows it. Every other frame paints, so an exposure, a resize, a texture change, a
/// screenshot or any other input always reaches the surface.
pub mod still_frame {
    use egui::epaint::{ClippedShape, Shape};
    use std::sync::Arc;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// What a frame's input was.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Start {
        /// Pointer moves only.
        Moves,
        /// No input at all.
        Empty,
        /// Anything else.
        Other,
    }

    impl Start {
        /// What `raw` holds.
        pub fn of(raw: &egui::RawInput) -> Start {
            if raw.events.is_empty() {
                Start::Empty
            } else if raw.events.iter().all(|e| matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_))) {
                Start::Moves
            } else {
                Start::Other
            }
        }
    }

    /// How long after a pointer move an empty frame still belongs to it: egui's follow-up and the frames the
    /// windowing system's events of the same move start come within a few milliseconds.
    pub const AFTER_MOVE: std::time::Duration = std::time::Duration::from_millis(50);

    #[derive(Default)]
    struct Last {
        /// The frame last painted: its size, scale, clear colour, tessellation options and shapes (`None` — unknown, the
        /// next paints).
        painted: Option<([u32; 2], f32, [f32; 4], egui::epaint::TessellationOptions, Vec<ClippedShape>)>,
        /// When the last frame of pointer moves ran: an empty frame soon after belongs to it.
        moved_at: Option<std::time::Instant>,
    }

    /// A user texture's content changed with no texture delta (a native texture the app draws into): the next frame
    /// paints whatever its primitives are.
    static TOUCHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Say that a texture the app registered itself (`register_native_texture`) holds a new picture: the next frame
    /// of every viewport paints in full. Prefer [`touch_texture`], which damages only what draws that texture.
    pub fn touch() {
        TOUCHED.store(true, std::sync::atomic::Ordering::Release);
    }

    /// The native textures said to hold new pictures (partial-repaint D4), until a frame that draws them takes them.
    static TOUCHED_TEXTURES: std::sync::Mutex<Vec<egui::TextureId>> = std::sync::Mutex::new(Vec::new());

    /// Say that native texture `id` holds a new picture: the next frame that draws it damages the shapes naming it,
    /// and only those. A detached window that does not draw it does not take the touch from the window that does.
    pub fn touch_texture(id: egui::TextureId) {
        let mut t = TOUCHED_TEXTURES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !t.contains(&id) {
            t.push(id);
        }
    }

    /// The touched ids this frame's shapes draw, taken off the list.
    fn take_touched(shapes: &[ClippedShape]) -> Vec<egui::TextureId> {
        let mut t = TOUCHED_TEXTURES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if t.is_empty() {
            return Vec::new();
        }
        let (mine, rest): (Vec<_>, Vec<_>) = t.iter().partition(|id| shapes.iter().any(|s| names(&s.shape, **id)));
        *t = rest;
        mine
    }

    thread_local! {
        static LAST: RefCell<HashMap<egui::ViewportId, Last>> = RefCell::new(HashMap::new());
    }

    /// The frames not painted, in the process.
    static SKIPPED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    /// How many frames were not painted (a test's and a live check's view).
    pub fn skipped() -> u64 {
        SKIPPED.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The comparisons made and their time, in the process (ns): what the check costs.
    static COMPARED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static COMPARE_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    static WHY: [std::sync::atomic::AtomicU64; 5] = [const { std::sync::atomic::AtomicU64::new(0) }; 5];

    /// Why the frames that painted painted: [other input, an empty frame past the window, a texture delta or a
    /// screenshot, a touch or a paint callback, other shapes]. A live check reads them to find what keeps a hover
    /// painting.
    pub fn paint_reasons() -> [u64; 5] {
        WHY.each_ref().map(|a| a.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn why(k: usize) {
        WHY[k].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// (comparisons made, their total ns).
    pub fn check_cost() -> (u64, u64) {
        (COMPARED.load(std::sync::atomic::Ordering::Relaxed), COMPARE_NS.load(std::sync::atomic::Ordering::Relaxed))
    }

    /// Whether this frame may stand unpainted — then it is not tessellated either. A wrapper of [`frame`] for a
    /// frame whose only other asks are "something else" (`!nothing_else` paints it in full).
    #[allow(clippy::too_many_arguments)]
    pub fn unchanged(
        viewport: egui::ViewportId,
        start: Start,
        now: std::time::Instant,
        size: [u32; 2],
        pixels_per_point: f32,
        clear: [f32; 4],
        tess: egui::epaint::TessellationOptions,
        shapes: &[ClippedShape],
        nothing_else: bool,
    ) -> bool {
        let none = egui::TexturesDelta::default();
        frame(viewport, start, now, size, pixels_per_point, clear, tess, shapes, &none, !nothing_else, false).is_none()
    }

    /// What this frame does (partial-repaint D1): `None` — it stands unpainted (a pointer move, or the empty frame
    /// after one, that damages nothing, carries no texture delta or screenshot and owes no present); else the damage
    /// to draw, `Damage::None` meaning the kept target presents alone. Every painted frame keeps its shapes for the
    /// next one's damage. `now` is the frame's time (eframe passes `Instant::now()`, a test its own instants);
    /// `owed`: a present failed after the last painted frame (D3).
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        viewport: egui::ViewportId,
        start: Start,
        now: std::time::Instant,
        size: [u32; 2],
        pixels_per_point: f32,
        clear: [f32; 4],
        tess: egui::epaint::TessellationOptions,
        shapes: &[ClippedShape],
        deltas: &egui::TexturesDelta,
        screenshot: bool,
        owed: bool,
    ) -> Option<Damage> {
        let touched = TOUCHED.swap(false, std::sync::atomic::Ordering::AcqRel);
        let touched_textures = take_touched(shapes);
        LAST.with(|m| {
            let mut m = m.borrow_mut();
            let last = m.entry(viewport).or_default();
            let eligible = match start {
                Start::Moves => true,
                Start::Empty => last.moved_at.is_some_and(|t| now.duration_since(t) <= AFTER_MOVE),
                Start::Other => false,
            };
            match start {
                Start::Moves => last.moved_at = Some(now),
                Start::Other => last.moved_at = None,
                Start::Empty => {}
            }
            let t0 = std::time::Instant::now();
            let cur = Frame { size, ppp: pixels_per_point, clear, tess, shapes };
            let prev = last.painted.as_ref().map(|(sz, ppp, cl, opts, prev)| Frame { size: *sz, ppp: *ppp, clear: *cl, tess: *opts, shapes: prev });
            let asks = Asks { deltas, touched, touched_textures: &touched_textures, screenshot };
            let d = damage(prev.as_ref(), &cur, &asks);
            COMPARED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            COMPARE_NS.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            let quiet = deltas.is_empty() && !screenshot;
            if eligible && quiet && !owed && d == Damage::None {
                SKIPPED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return None;
            }
            let callback = shapes.iter().any(|s| has_callback(&s.shape));
            why(if !eligible {
                if start == Start::Other { 0 } else { 1 }
            } else if !quiet {
                2
            } else if touched || callback || !touched_textures.is_empty() {
                3
            } else {
                4
            });
            last.painted = Some((size, pixels_per_point, clear, tess, shapes.to_vec()));
            Some(d)
        })
    }

    /// What a painted frame must draw (partial-repaint D1): nothing new (the kept target presents alone), these
    /// disjoint rectangles in whole pixels (at most four), or the whole window.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Damage {
        /// Nothing differs.
        None,
        /// The rectangles to draw, disjoint, in physical pixels.
        Rects(Vec<egui::Rect>),
        /// Everything.
        Full,
    }

    /// One frame as the damage reads it.
    pub struct Frame<'a> {
        /// The surface's size in pixels.
        pub size: [u32; 2],
        /// Points per pixel.
        pub ppp: f32,
        /// The clear colour.
        pub clear: [f32; 4],
        /// `ctx.tessellation_options()`.
        pub tess: egui::epaint::TessellationOptions,
        /// The frame's shapes.
        pub shapes: &'a [ClippedShape],
    }

    /// What else a frame carries that can change pixels.
    pub struct Asks<'a> {
        /// The frame's texture deltas.
        pub deltas: &'a egui::TexturesDelta,
        /// Plain `touch()`: every native texture may have changed.
        pub touched: bool,
        /// `touch_texture(id)`: these native textures hold new pictures.
        pub touched_textures: &'a [egui::TextureId],
        /// A screenshot is asked.
        pub screenshot: bool,
    }

    /// Why damages were `Full`, in the process: [no last frame, a new size/scale/clear/options, a touch, a screenshot,
    /// a paint callback, a whole atlas upload, the sum past `FULL_SHARE`].
    static FULL_WHY: [std::sync::atomic::AtomicU64; 7] = [const { std::sync::atomic::AtomicU64::new(0) }; 7];

    /// [no last frame, new size/scale/clear/options, touch, screenshot, callback, whole atlas, sum past the share].
    pub fn full_reasons() -> [u64; 7] {
        FULL_WHY.each_ref().map(|a| a.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn full(k: usize) -> Damage {
        FULL_WHY[k].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Damage::Full
    }

    /// The sum of the damage's areas past this share of the window paints it all.
    pub const FULL_SHARE: f32 = 0.6;
    /// How far ahead the damage's walk looks for a shape inserted or removed.
    const LOOK: usize = 32;
    /// The most rectangles a damage keeps before their overlaps are cut away.
    pub const MAX_RECTS: usize = 4;

    /// The damage of `cur` over the frame last painted, `prev` (D1): a pure function of the two frames and the
    /// frame's other asks. Shapes: the differing middle of both lists past their common prefix and suffix, each
    /// shape's grown rectangle; textures: a managed texture's delta damages the shapes naming it, a whole atlas
    /// upload paints everything; then merged disjoint, to four, and a sum past `FULL_SHARE` of the window is `Full`.
    pub fn damage(prev: Option<&Frame<'_>>, cur: &Frame<'_>, asks: &Asks<'_>) -> Damage {
        let Some(prev) = prev else { return full(0) };
        if prev.size != cur.size || prev.ppp != cur.ppp || prev.clear != cur.clear || prev.tess != cur.tess {
            return full(1);
        }
        if asks.touched {
            return full(2);
        }
        if asks.screenshot {
            return full(3);
        }
        if cur.shapes.iter().any(|s| has_callback(&s.shape)) {
            return full(4);
        }
        let atlas = egui::TextureId::default();
        if asks.deltas.set.get(&atlas).is_some_and(|d| d.iter().any(|d| d.pos.is_none())) {
            return full(5);
        }
        let feather = cur.tess.feathering_size_in_pixels;
        let mut rects = Vec::new();
        let (a, b) = (prev.shapes, cur.shapes);
        let same = |x: &ClippedShape, y: &ClippedShape| x.clip_rect == y.clip_rect && same_shape(&x.shape, &y.shape);
        let pre = a.iter().zip(b).take_while(|(x, y)| same(x, y)).count();
        let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| same(x, y)).count();
        // the middle by a greedy walk: a shape equal on both sides at the walk's place is kept; a block inserted or
        // removed within `LOOK` shapes is damaged alone. A change early and one late in the list (the timeline's row
        // count and the meters, during play) no longer damage every panel between them
        let (am, bm) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
        let mut grow = |s: &ClippedShape| rects.extend(crate::native::partial::grown(s, feather, cur.ppp));
        let (mut i, mut j) = (0, 0);
        while i < am.len() && j < bm.len() {
            if same(&am[i], &bm[j]) {
                i += 1;
                j += 1;
            } else if let Some(k) = (i + 1..(i + LOOK).min(am.len())).find(|&k| same(&am[k], &bm[j])) {
                am[i..k].iter().for_each(&mut grow);
                i = k;
            } else if let Some(k) = (j + 1..(j + LOOK).min(bm.len())).find(|&k| same(&am[i], &bm[k])) {
                bm[j..k].iter().for_each(&mut grow);
                j = k;
            } else {
                grow(&am[i]);
                grow(&bm[j]);
                i += 1;
                j += 1;
            }
        }
        am[i..].iter().chain(&bm[j..]).for_each(&mut grow);
        let changed: Vec<egui::TextureId> = asks
            .deltas
            .set
            .keys()
            .copied()
            .filter(|id| *id != atlas)
            .chain(asks.touched_textures.iter().copied())
            .collect();
        if !changed.is_empty() {
            for s in b {
                if changed.iter().any(|id| names(&s.shape, *id)) {
                    rects.extend(crate::native::partial::grown(s, feather, cur.ppp));
                }
            }
        }
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(cur.size[0] as f32, cur.size[1] as f32));
        rects.retain_mut(|r| {
            *r = r.intersect(window);
            r.is_positive()
        });
        if rects.is_empty() {
            return Damage::None;
        }
        // a rectangle inside another adds nothing
        let mut k = 0;
        while k < rects.len() {
            let r = rects[k];
            if rects.iter().enumerate().any(|(m, o)| m != k && o.contains_rect(r) && (*o != r || m < k)) {
                rects.swap_remove(k);
            } else {
                k += 1;
            }
        }
        while rects.len() > MAX_RECTS {
            let mut best = (0, 1, f32::INFINITY);
            for i in 0..rects.len() {
                for j in i + 1..rects.len() {
                    let added = rects[i].union(rects[j]).area() - rects[i].area() - rects[j].area();
                    if added < best.2 {
                        best = (i, j, added);
                    }
                }
            }
            let u = rects[best.0].union(rects[best.1]);
            rects[best.0] = u;
            rects.swap_remove(best.1);
            rects.retain(|r| r == &u || !u.contains_rect(*r));
        }
        // then cut each rectangle's overlap with those before it away: disjoint, so no pixel is blended twice
        crate::native::partial::disjoint(&mut rects);
        if rects.iter().map(|r| r.area()).sum::<f32>() > FULL_SHARE * window.area() {
            return full(6);
        }
        Damage::Rects(rects)
    }

    /// Whether a shape draws texture `id` (a mesh's, a rectangle's brush), looking into `Shape::Vec`.
    fn names(s: &Shape, id: egui::TextureId) -> bool {
        match s {
            Shape::Vec(v) => v.iter().any(|s| names(s, id)),
            Shape::Mesh(m) => m.texture_id == id,
            Shape::Rect(r) => r.fill_texture_id() == id,
            _ => false,
        }
    }

    fn has_callback(s: &Shape) -> bool {
        match s {
            Shape::Callback(_) => true,
            Shape::Vec(v) => v.iter().any(has_callback),
            _ => false,
        }
    }

    /// Two shapes are the same drawing: equal shapes, a text's galley or a mesh the same `Arc` or an equal value (egui's
    /// layout cache hands the same `Arc` back for an unchanged text, so a still frame compares pointers, not glyphs).
    /// Equal shapes tessellate to equal primitives: the tessellator reads only them, the scale, the options and the
    /// font atlas, and an atlas change comes as a texture delta.
    fn same_shape(a: &Shape, b: &Shape) -> bool {
        match (a, b) {
            (Shape::Vec(x), Shape::Vec(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_shape(p, q)),
            (Shape::Text(x), Shape::Text(y)) => {
                // every field named: an upgrade that adds one does not compile until it is compared
                let egui::epaint::TextShape { pos, galley, underline, fallback_color, override_text_color, opacity_factor, angle } = x;
                (Arc::ptr_eq(galley, &y.galley) || **galley == *y.galley)
                    && *pos == y.pos
                    && *underline == y.underline
                    && *fallback_color == y.fallback_color
                    && *override_text_color == y.override_text_color
                    && *opacity_factor == y.opacity_factor
                    && *angle == y.angle
            }
            (Shape::Mesh(x), Shape::Mesh(y)) => Arc::ptr_eq(x, y) || **x == **y,
            (Shape::Callback(_), _) | (_, Shape::Callback(_)) => false,
            _ => a == b,
        }
    }
}
