//! Notable comments:
//!
//! `disabled:` - features that have been implemented at some point, but are dormant for a later version. Usually for complex or optional features.
//!
//! `runtime:` - implementation relevant to runtimes (eg. animation logic, forward/inverse kinematics, etc).
//!
//! `iterable` - snippets that aren't automated/iterated, but probably should be.
//!
//! `todo:` - not important as of being written, but good to keep in mind.

use std::{
    io::{Result, Seek, Write},
    path::PathBuf,
    sync::Mutex,
};

use egui_wgpu::wgpu::ExperimentalFeatures;
use global_hotkey::HotKeyState;
use renderer::draw_armature;
use shared::*;
use wgpu::{util::DeviceExt, BindGroupLayout, Buffer, Features, FeaturesWGPU, InstanceDescriptor};

// native-only imports
#[cfg(not(target_arch = "wasm32"))]
mod native {
    pub use image::*;
    pub use std::fs;
    pub use std::io::Read;
    pub use std::process::{Command, Stdio};
    pub use std::time::Instant;
}
#[cfg(not(target_arch = "wasm32"))]
use native::*;
use zip::write::FullFileOptions;

#[cfg(target_arch = "wasm32")]
mod web {
    pub use wasm_bindgen::prelude::*;
    pub use web_sys::*;
    pub use web_time::Instant;
}
use std::sync::Arc;
#[cfg(target_arch = "wasm32")]
use web::*;

use image::GenericImageView;
use image::ImageEncoder;

use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    window::{Theme, Window},
};

pub mod armature_window;
pub mod atlas_modal;
pub mod backwards_compat;
pub mod bone_panel;
pub mod cutscene_armature_panel;
pub mod cutscene_camera_panel;
pub mod cutscene_hiearchy_panel;
pub mod cutscene_renderer;
pub mod editor;
pub mod export_modal;
pub mod file_reader;
pub mod keyframe_editor;
pub mod keyframe_panel;
pub mod modal;
pub mod renderer;
pub mod settings_modal;
pub mod shared;
pub mod startup_window;
pub mod style_panel;
pub mod ui;
pub mod utils;
pub mod warnings;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    pub fn getCanvasWidth() -> u32;
    pub fn getCanvasHeight() -> u32;
    pub fn getConfig() -> String;
    pub fn saveConfig(data_str: String);
    pub fn getUiSliderValue() -> f32;
    pub fn toggleElement(open: bool, id: String);
    pub fn isModalActive(id: String) -> bool;
    pub fn getEditInput() -> String;
    pub fn setEditInput(value: String);
    pub fn removeImage();
    pub fn getFile() -> Vec<u8>;
    pub fn getFileName() -> String;
    pub fn removeFile();
    pub fn loaded();
    pub fn focusEditInput();
    pub fn openDocumentation(docs_name: String, path: String);
    pub fn updateUiSlider();
    pub fn downloadSample(filename: String);
    pub fn openLink(url: &str);
    pub fn isMobile() -> bool;
    pub fn clickFileInput(isImage: bool);
    pub fn hasElement(id: &str) -> bool;
    pub fn getImgName(idx: usize) -> String;
    pub fn hasLoadedAllImages() -> bool;
    pub fn downloadZip(zip: Vec<u8>, saving: String);
    pub fn downloadMp4(data: Vec<u8>, resX: f32, resY: f32, name: &str, fps: i32);
    pub fn downloadGif(resX: f32, resY: f32, name: &str, fps: i32);
    pub fn addGifFrame(frame: Vec<u8>);
    pub fn changeLang(filename: String);
    pub fn getLang() -> Vec<u8>;
    pub fn clearLang();
    pub fn sendFeedback(content: &str);
    pub fn ensureFFmpeg();
    pub fn getLoadedImage(index: u32) -> Vec<u8>;
    pub fn getLoadedImageLen() -> usize;
}

#[derive(Default)]
pub struct App {
    window: Option<Arc<Window>>,
    renderer: Option<BackendRenderer>,
    gui_state: Option<egui_winit::State>,
    last_render_time: Option<Instant>,
    #[cfg(target_arch = "wasm32")]
    pub renderer_receiver: Option<futures::channel::oneshot::Receiver<BackendRenderer>>,
    pub shared: shared::Shared,
    pub last_action_time: Option<Instant>,
}

const IMG_FORMATS: [&str; 4] = ["webp", "png", "jpeg", "jpg"];

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        #[allow(unused_mut)]
        let mut attributes = Window::default_attributes();

        #[cfg(target_os = "windows")]
        {
            let file_bytes = include_bytes!("../assets/skf_icon.png");
            let diffuse_image = image::load_from_memory(file_bytes).unwrap();
            let rgba = diffuse_image.to_rgba8();
            let pixels = rgba.as_bytes().to_vec();

            let icon = winit::window::Icon::from_rgba(pixels, rgba.width(), rgba.height()).unwrap();
            attributes.window_icon = Some(icon);
        }

        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;
            #[rustfmt::skip]
            let canvas =
                window().unwrap().document().unwrap().get_element_by_id("canvas")
                .unwrap().dyn_into::<HtmlCanvasElement>().unwrap();

            for tab in &mut self.shared.tabs {
                tab.camera.window = Vec2::new(canvas.width() as f32, canvas.height() as f32);
            }
            attributes = attributes.with_canvas(Some(canvas));
        }

        if let Ok(window) = event_loop.create_window(attributes) {
            let first_window_handle = self.window.is_none();
            let window_handle = Arc::new(window);
            self.window = Some(window_handle.clone());

            if !first_window_handle {
                return;
            }

            let gui_context = egui::Context::default();

            // turn off egui kb zoom
            gui_context.options_mut(|op| {
                op.zoom_with_keyboard = false;
            });

            #[cfg(target_arch = "wasm32")]
            {
                gui_context.set_pixels_per_point(window_handle.scale_factor() as f32);
            }

            let viewport_id = gui_context.viewport_id();
            let factor = Some(window_handle.scale_factor() as f32);
            let theme = Some(Theme::Dark);
            let handle = &window_handle;
            let gui_state =
                egui_winit::State::new(gui_context, viewport_id, handle, factor, theme, None);

            #[cfg(not(target_arch = "wasm32"))]
            let (width, height) = (
                window_handle.inner_size().width,
                window_handle.inner_size().height,
            );

            #[cfg(not(target_arch = "wasm32"))]
            {
                let renderer = pollster::block_on(async move {
                    BackendRenderer::new(window_handle.clone(), width, height).await
                });
                self.renderer = Some(renderer);
            }

            #[cfg(target_arch = "wasm32")]
            {
                let (sender, receiver) = futures::channel::oneshot::channel();
                self.renderer_receiver = Some(receiver);
                let size = self.shared.sel_tab().camera.window.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let renderer =
                        BackendRenderer::new(window_handle.clone(), size.x as u32, size.y as u32)
                            .await;
                    if sender.send(renderer).is_err() {
                        log::error!("Failed to create and send renderer!");
                    }
                });
            }

            self.gui_state = Some(gui_state);
            self.last_render_time = Some(Instant::now());
        }
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        #[cfg(target_arch = "wasm32")]
        {
            let mut renderer_received = false;
            if let Some(receiver) = self.renderer_receiver.as_mut() {
                if let Ok(Some(renderer)) = receiver.try_recv() {
                    self.renderer = Some(renderer);
                    renderer_received = true;
                }
            }
            if renderer_received {
                self.renderer_receiver = None;
            }
        }

        // change lang if lang file detected (web only)
        #[cfg(target_arch = "wasm32")]
        {
            let file = crate::getLang();
            if file.len() != 0 {
                self.shared.ui.init_lang(&file, "");
                crate::clearLang();
            }
        }

        if self.renderer.is_some() {
            file_reader::read(
                &mut self.shared,
                &self.renderer,
                self.gui_state.as_ref().unwrap().egui_ctx(),
            );
        }

        if self.shared.ui.scale <= 0. {
            self.shared.ui.scale = 1.;
        }

        let (Some(gui_state), Some(renderer), Some(window), Some(last_render_time)) = (
            self.gui_state.as_mut(),
            self.renderer.as_mut(),
            self.window.as_ref(),
            self.last_render_time.as_mut(),
        ) else {
            return;
        };

        // Receive gui window event
        if gui_state.on_window_event(window, &event).consumed {
            //return;
        }

        // repeatedly redraw if any of the following are true
        let is_any_anim_playing = self.shared.sel_tab().armature.is_any_anim_playing()
            || self.shared.cutscene.animation.is_playing();
        let something_being_renamed = self.shared.ui.rename_id != "";
        let exporting = self.shared.ui.export_modal;
        if is_any_anim_playing || something_being_renamed || exporting {
            window.request_redraw();
        }

        // If the gui didn't consume the event, handle it
        match event {
            WindowEvent::HoveredFile(_) => {
                self.shared.events.open_modal("drop_file", true);
                self.last_action_time = Some(Instant::now());
                window.request_redraw();
            }
            WindowEvent::HoveredFileCancelled => {
                self.shared.ui.modal = false;
            }
            // process dragged and dropped files
            WindowEvent::DroppedFile(_path_buf) => {
                self.shared.ui.modal = false;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.shared.ui.file_paths.lock().unwrap().push(_path_buf);
                    self.shared.ui.file_elapsed = Some(Instant::now());
                }
            }
            WindowEvent::CloseRequested => {
                let sel_tab = self.shared.ui.sel_tab;
                utils::attempt_exit(
                    &self.shared.tabs[sel_tab].undo_states,
                    &self.shared.config,
                    &mut self.shared.ui,
                );
            }
            WindowEvent::Focused(is_focused) => {
                let manager = &mut self.shared.input.hotkey_manager;
                let mod_q = &mut self.shared.input.mod_q;
                let mod_w = &mut self.shared.input.mod_w;
                if is_focused {
                    _ = manager.as_mut().unwrap().register(mod_q.unwrap());
                    _ = manager.as_mut().unwrap().register(mod_w.unwrap());
                } else {
                    let manager = &mut self.shared.input.hotkey_manager;
                    _ = manager.as_mut().unwrap().unregister(mod_q.unwrap());
                    _ = manager.as_mut().unwrap().unregister(mod_w.unwrap());
                }
            }
            #[allow(unused_mut)]
            WindowEvent::Resized(PhysicalSize {
                mut width,
                mut height,
            }) => {
                if width == 0 || height == 0 {
                    return;
                }
                for tab in &mut self.shared.tabs {
                    tab.camera.window = Vec2::new(width as f32, height as f32);
                }
                self.shared.renderer.gridline_buffer.dirty = true;
                self.shared.renderer.kite_buffer.dirty = true;
                self.shared.renderer.point_buffer.dirty = true;
                renderer.resize(width as u32, height as u32);
            }

            // redraw window and reset action time if user input was detected
            WindowEvent::KeyboardInput { .. }
            | WindowEvent::CursorMoved { .. }
            | WindowEvent::MouseWheel { .. } => {
                self.last_action_time = Some(Instant::now());
                window.request_redraw();
            }

            WindowEvent::RedrawRequested => {
                *last_render_time = Instant::now();

                // keep cursor in place, while dragging input
                if self.shared.ui.edited_dragging {
                    let mouse = self.shared.input.mouse_init.unwrap();
                    let _ = window
                        .set_cursor_position(winit::dpi::PhysicalPosition::new(mouse.x, mouse.y));
                }

                // window name stuff
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let undo = &mut self.shared.sel_tab_mut().undo_states;

                    // mark window as unsaved if prev_undo_actions doesn't match
                    if undo.prev_undo_actions != undo.undo_actions.len() {
                        self.shared.ui.changed_window_name = false;
                        let undo = &mut self.shared.sel_tab_mut().undo_states;
                        undo.prev_undo_actions = undo.undo_actions.len();
                    }

                    if !self.shared.ui.changed_window_name {
                        let file = if self.shared.cutscene.open {
                            if self.shared.cutscene.path == None {
                                "New Cutscene".to_string()
                            } else {
                                self.shared.cutscene.filename()
                            }
                        } else {
                            if self.shared.sel_tab().armature.path == None {
                                "New Armature".to_string()
                            } else {
                                self.shared.sel_tab().armature.filename()
                            }
                        };

                        // show asterisk after name if unsaved
                        let undo = if self.shared.cutscene.open {
                            &self.shared.cutscene.undo_states
                        } else {
                            &self.shared.sel_tab().undo_states
                        };
                        self.shared.ui.is_unsaved =
                            undo.unsaved_undo_actions != undo.undo_actions.len();
                        let asterisk = if self.shared.ui.is_unsaved { " *" } else { "" };

                        let title =
                            file + " - v" + &env!("CARGO_PKG_VERSION").to_string() + asterisk;
                        window.set_title(&title);
                        self.shared.ui.changed_window_name = true;
                    }
                }

                let input = gui_state.take_egui_input(&window);
                gui_state.egui_ctx().begin_pass(input);

                // most keyboard inputs handled here
                let s = &mut self.shared;
                let sel_tab = s.ui.sel_tab;
                ui::process_inputs(
                    gui_state.egui_ctx(),
                    &mut s.input,
                    &mut s.ui,
                    &s.config,
                    &mut s.edit_mode,
                    &mut s.events,
                    &mut s.tabs[sel_tab],
                    &s.cutscene,
                );

                // ui logic handled in ui.rs
                ui::draw(
                    gui_state.egui_ctx(),
                    &mut s.ui,
                    &mut s.input,
                    &mut s.config,
                    &mut s.events,
                    &mut s.edit_mode,
                    &s.tabs,
                    &s.copy_buffer,
                    &s.renderer.temp_arm.bones,
                    &s.cutscene,
                );

                // backend egui stuff
                let egui_winit::egui::FullOutput {
                    textures_delta,
                    shapes,
                    pixels_per_point,
                    platform_output,
                    ..
                } = gui_state.egui_ctx().end_pass();
                gui_state.handle_platform_output(window, platform_output);
                let paint_jobs = gui_state.egui_ctx().tessellate(shapes, pixels_per_point);
                let size = window.inner_size();
                let config = &renderer.gpu.surface_config;
                let screen_descriptor = egui_wgpu::ScreenDescriptor {
                    size_in_pixels: [config.width, config.height],
                    pixels_per_point,
                };

                // make sure window is properly initialized at least once
                if !self.shared.renderer.initialized_window && size.width != 0 && size.height != 0 {
                    renderer.resize(size.width as u32, size.height as u32);
                    self.shared.renderer.initialized_window = true;
                }

                for tab in &mut self.shared.tabs {
                    tab.camera.window = Vec2::new(size.width as f32, size.height as f32);
                }
                let shared = &mut self.shared;
                renderer.render_frame(screen_descriptor, paint_jobs, textures_delta, shared);

                #[cfg(target_arch = "wasm32")]
                {
                    self.shared.ui.scale = getUiSliderValue() * window.scale_factor() as f32;
                    self.shared.ui.mobile = isMobile();
                    self.shared.renderer.mobile = isMobile();
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.shared.ui.scale =
                        self.shared.config.ui_scale * window.scale_factor() as f32;
                }
                gui_state
                    .egui_ctx()
                    .set_pixels_per_point(self.shared.ui.scale);

                // ANIMATED_BUFFERS: set some render buffers to dirty if animating
                if self.shared.sel_tab().armature.is_any_anim_playing() {
                    self.shared.renderer.point_buffer.dirty = true;
                    self.shared.renderer.kite_buffer.dirty = true;
                    self.shared.renderer.bone_buffer.dirty = true;
                }

                // set hovering bone to -1 if neither the renderer nor UI have it
                if !self.shared.renderer.is_hovering_bone && !self.shared.ui.is_hovering_bone {
                    self.shared.sel_tab_mut().selections.hovering_bone_id = -1;
                }

                // iterate and process all events for this frame
                while self.shared.events.events.len() > 0 {
                    // WGPU_EVENTS: these events are processed here due to using WGPU features
                    let ctx = Some(gui_state.egui_ctx());

                    let shared = &mut self.shared;

                    let render_ref = &self.renderer.as_ref();
                    if shared.events.events[0] == Events::CreateEmptyTexture {
                        let img = image::DynamicImage::new(1, 1, image::ColorType::Rgba8);
                        let style_id = shared.sel_tab_mut().selections.style_id;
                        let armature = &mut shared.sel_tab_mut().armature;
                        let dims = Vec2::new(1., 1.);
                        file_reader::add_texture(
                            img, style_id, dims, "", armature, render_ref, ctx,
                        );
                    } else if shared.events.events[0] == Events::TrimTexture {
                        for i in 0..shared.sel_tab().selections.tex_ids.len() {
                            // get texture data of this selected texture
                            let armature = &shared.tabs[shared.ui.sel_tab].armature;
                            let style = armature.sel_style(&shared.sel_tab().selections).unwrap();
                            let id = shared.sel_tab().selections.tex_ids[i] as usize;
                            let texture = style.textures[id].clone();
                            let armature = &mut shared.tabs[shared.ui.sel_tab].armature;
                            let tex_data = armature.tex_data_mut(&texture).unwrap();

                            // trim transparent edges off
                            let img = file_reader::trim_transparent(&tex_data.image);

                            // replace this texture data with new, trimmed img
                            let dims =
                                Vec2::new(img.dimensions().0 as f32, img.dimensions().1 as f32);
                            let (bind_group, ui_img) =
                                file_reader::create_texture(&img, dims, render_ref, ctx);
                            tex_data.image = img;
                            tex_data.bind_group = bind_group;
                            tex_data.ui_img = ui_img;

                            let id = shared.sel_tab().selections.tex_ids[i] as usize;
                            // update texture size in armature as well
                            let style = shared.tabs[shared.ui.sel_tab].sel_style_mut().unwrap();
                            style.textures[id].size = dims;
                        }
                    }

                    // all other events go here
                    let s = &mut self.shared;
                    #[rustfmt::skip]
                    editor::iterate_events(
                        &s.input, &mut s.config, &mut s.events, &mut s.edit_mode, &mut s.tabs, &mut s.psd_armature,
                        &mut s.copy_buffer, &mut s.ui, &mut s.renderer, &mut s.cutscene
                    );
                }

                // redraw repeatedly if these timers have not exceeded their limit
                if self.last_action_time.unwrap().elapsed().as_secs() < 1
                    || self.shared.edit_mode.edit_time < shared::PHYSICS_CUTOFF
                {
                    window.request_redraw();
                }
            }
            _ => (),
        }

        // read system shortcuts (defined in main.rs with global_hotkey)
        if let Ok(event) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
            let pressed = event.state() == HotKeyState::Pressed;
            let pressing_w = event.id() == self.shared.input.mod_w.unwrap().id() && pressed;
            let pressing_q = event.id() == self.shared.input.mod_q.unwrap().id() && pressed;
            let single_armature = self.shared.tabs.len() == 1;
            if ((pressing_w && single_armature) || pressing_q) && self.shared.ui.can_quit {
                let undo_states = &self.shared.tabs[self.shared.ui.sel_tab].undo_states;
                utils::attempt_exit(undo_states, &self.shared.config, &mut self.shared.ui);
            } else if !single_armature && pressing_w {
                let undo_states = &self.shared.tabs[self.shared.ui.sel_tab].undo_states;
                if undo_states.unsaved_undo_actions != undo_states.undo_actions.len() {
                    self.shared.ui.context_menu.id = format!("rm_{}", self.shared.ui.sel_tab);
                    let str = self.shared.ui.loc("armature_unsaved");
                    self.shared.events.open_polar_modal(PolarId::RemoveTab, str);
                } else {
                    self.shared.events.remove_tab(self.shared.ui.sel_tab);
                }
            }
        }

        // if an exit was attemped, first show unsaved changes modal if appropriate
        if self.shared.ui.exiting {
            let mut has_any_unsaved = false;
            for tab in &self.shared.tabs {
                let undo = &tab.undo_states;
                has_any_unsaved |= undo.unsaved_undo_actions != undo.undo_actions.len();
            }
            if has_any_unsaved {
                let str_del = self.shared.ui.loc("polar.unsaved").clone().to_string();
                let exiting = PolarId::Exiting;
                self.shared.events.open_polar_modal(exiting, str_del);
            } else {
                event_loop.exit();
            }
            self.shared.ui.exiting = false;
        }

        // exit has been confirmed - eviscerate and obliterate SkelForm
        if self.shared.ui.confirmed_exit {
            if self.shared.ui.never_donate {
                self.shared.config.ignore_donate = true;
                crate::utils::save_config(&self.shared.config);
            }
            event_loop.exit();
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct BlitUniforms {
    magnification: f32,
    _pad: [f32; 7], // std140 alignment (important!)
}

pub struct BackendRenderer {
    gpu: Gpu,
    egui_renderer: egui_wgpu::Renderer,
    scene: Scene,
    bind_group_layout: BindGroupLayout,
    blit_bind_group_layout: BindGroupLayout,
    blit_buffer: Buffer,
}

impl BackendRenderer {
    pub async fn new(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Self {
        let gpu = Gpu::new_async(window, width, height).await;

        let egui_renderer = egui_wgpu::Renderer::new(
            &gpu.device,
            gpu.surface_config.format,
            egui_wgpu::RendererOptions {
                depth_stencil_format: None,
                msaa_samples: 1,
                ..Default::default()
            },
        );

        let bind_group_layout =
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                multisampled: false,
                                view_dimension: wgpu::TextureViewDimension::D2,
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                    label: Some("texture_bind_group_layout"),
                });

        let blit_bind_group_layout =
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                multisampled: false,
                                view_dimension: wgpu::TextureViewDimension::D2,
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                    label: Some("texture_bind_group_layout"),
                });

        let scene = Scene::new(&gpu.device, gpu.surface_format, &bind_group_layout);

        let blit_uniforms = BlitUniforms {
            magnification: 1.0,
            _pad: [0.0; 7],
        };

        let blit_uniform_buffer =
            gpu.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Blit Uniform Buffer"),
                    contents: bytemuck::bytes_of(&blit_uniforms),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

        Self {
            gpu,
            egui_renderer,
            scene,
            bind_group_layout,
            blit_bind_group_layout,
            blit_buffer: blit_uniform_buffer,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.gpu.resize(width, height);
    }

    pub fn render_frame(
        &mut self,
        screen_descriptor: egui_wgpu::ScreenDescriptor,
        paint_jobs: Vec<egui::epaint::ClippedPrimitive>,
        textures_delta: egui::TexturesDelta,
        shared: &mut shared::Shared,
    ) {
        if shared.tabs[0].camera.window == Vec2::new(0., 0.) {
            return;
        }

        let clear_color = if shared.cutscene.stage {
            shared.cutscene.clear_color
        } else {
            shared.config.colors.background
        };

        let clear = wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color {
                r: clear_color.r as f64 / 255.,
                g: clear_color.g as f64 / 255.,
                b: clear_color.b as f64 / 255.,
                a: 1.0,
            }),
            store: wgpu::StoreOp::Store,
        };

        for (id, image_delta) in &textures_delta.set {
            self.egui_renderer
                .update_texture(&self.gpu.device, &self.gpu.queue, *id, image_delta);
        }
        for id in &textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        let desc = &wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder"),
        };
        let mut encoder = self.gpu.device.create_command_encoder(desc);
        encoder.insert_debug_marker("Render scene");

        #[rustfmt::skip]
        self.egui_renderer.update_buffers(&self.gpu.device, &self.gpu.queue, &mut encoder, &paint_jobs, &screen_descriptor);

        let surface_texture = self.gpu.surface.get_current_texture().unwrap();
        let surface_texture_view =
            surface_texture
                .texture
                .create_view(&wgpu::TextureViewDescriptor {
                    label: wgpu::Label::default(),
                    aspect: wgpu::TextureAspect::default(),
                    format: Some(self.gpu.surface_format),
                    dimension: None,
                    base_mip_level: 0,
                    mip_level_count: None,
                    base_array_layer: 0,
                    array_layer_count: None,
                    usage: None,
                });

        let uniforms = BlitUniforms {
            magnification: shared.config.pixel_magnification as f32,
            _pad: [0.0; 7],
        };
        let format;
        match self.gpu.surface_format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                format = wgpu::TextureFormat::Bgra8Unorm;
            }
            _ => format = self.gpu.surface_format,
        }
        let size = Vec2::new(
            (shared.tabs[0].camera.window.x as u32 / shared.config.pixel_magnification as u32)
                as f32,
            (shared.tabs[0].camera.window.y as u32 / shared.config.pixel_magnification as u32)
                as f32,
        );
        if size.x == 0. || size.y == 0. {
            return;
        }
        let blit_texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            size: wgpu::Extent3d {
                width: size.x as u32,
                height: size.y as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            label: Some("Pixel Texture"),
            view_formats: &[],
        });
        let blit_view = blit_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut blit_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &blit_view,
                resolve_target: None,
                ops: clear,
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        blit_pass.set_pipeline(&self.scene.pipeline);
        self.skf_render(shared, &mut blit_pass.forget_lifetime());

        let sampler = self.gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let blit_bind_group = self
            .gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                layout: &self.blit_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&blit_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.blit_buffer.as_entire_binding(),
                    },
                ],
                label: Some("LowRes Blit BindGroup"),
            });
        let mut final_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &surface_texture_view,
                resolve_target: None,
                ops: clear,
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        final_pass.set_pipeline(&self.scene.blit_pipeline);
        final_pass.set_bind_group(0, &blit_bind_group, &[]);
        final_pass.draw(0..3, 0..1);

        self.egui_renderer.render(
            &mut final_pass.forget_lifetime(),
            &paint_jobs,
            &screen_descriptor,
        );

        self.gpu
            .queue
            .write_buffer(&self.blit_buffer, 0, bytemuck::bytes_of(&uniforms));
        self.gpu.queue.submit(std::iter::once(encoder.finish()));
        surface_texture.present();
    }

    fn skf_render(&mut self, shared: &mut Shared, render_pass: &mut wgpu::RenderPass) {
        self.init_buffers_and_bindgroups(
            &mut shared.renderer,
            &mut shared.tabs,
            &mut shared.cutscene,
        );
        match self.check_export(shared) {
            Err(e) => shared.events.open_modal_raw(&e.to_string(), false),
            _ => {}
        }

        // import dropped files.
        // this uses file_elapsed since winit does not buffer multiple dropped files.
        if shared.ui.file_elapsed != None
            && shared.ui.file_elapsed.unwrap().elapsed().as_millis() > 150
        {
            let file_paths = shared.ui.file_paths.lock().unwrap();
            let filename = file_paths[0].as_path().file_name().unwrap();
            let name = filename.to_str().unwrap().to_string();
            let name_split = name.split('.').collect::<Vec<_>>();
            let ext = name_split.last().unwrap().to_string().to_lowercase();
            if IMG_FORMATS.contains(&ext.as_str()) {
                if shared.sel_tab().sel_style() != None {
                    *shared.ui.file_type.lock().unwrap() = ImportedFileType::Image;
                } else {
                    *shared.ui.file_paths.lock().unwrap() = vec![];
                    *shared.ui.file_type.lock().unwrap() = ImportedFileType::None;
                }
            } else if ext.contains("skf") || ext.contains("psd") {
                *shared.ui.file_type.lock().unwrap() = ImportedFileType::Other;
            }
            shared.ui.file_elapsed = None;
        }

        if *shared.ui.save_finished.lock().unwrap() {
            // stuff to do when saving has been completed
            shared.sel_tab_mut().undo_states.unsaved_undo_actions =
                shared.sel_tab().undo_states.undo_actions.len();
            shared.sel_tab_mut().undo_states.prev_undo_actions =
                shared.sel_tab().undo_states.undo_actions.len();
            shared.ui.changed_window_name = false;
            shared.ui.modal = false;
            shared.ui.can_quit = true;
            *shared.ui.save_finished.lock().unwrap() = false;
        } else if *shared.ui.export_finished.lock().unwrap() {
            // stuff to do when exporting has been completed
            shared.ui.modal = false;
            shared.ui.can_quit = true;
            *shared.ui.export_finished.lock().unwrap() = false;
        }

        let saving = shared.ui.saving.lock().unwrap().clone();
        let recording = saving == Saving::Spritesheet || saving == Saving::Video;
        if saving != Saving::None && !recording {
            // saving .skf or .skfe (exporting)
            if shared.cutscene.open {
                match self.save_cutscene(shared) {
                    Err(e) => shared.events.open_modal_raw(&e.to_string(), false),
                    _ => {}
                }
            } else {
                #[cfg(target_arch = "wasm32")]
                {
                    let saving_type = shared.ui.saving.lock().unwrap().clone();
                    if saving_type == Saving::CustomPath || saving_type == Saving::Exporting {
                        let tab = &shared.tabs[shared.ui.sel_tab];
                        utils::save_web(&tab.armature, &tab.camera, &shared.edit_mode, saving_type);
                    }
                }

                #[cfg(not(target_arch = "wasm32"))]
                self.save(shared);
            }
        } else if recording {
            // recording animations for images/videos
            shared.events.open_modal("exporting", true);
            if shared.cutscene.open {
                utils::render_cutscene_spritesheets(shared, self);
            } else {
                utils::render_spritesheets(shared, self);
            }
            *shared.ui.saving.lock().unwrap() = Saving::None;
            shared.ui.spritesheet_elapsed = Some(Instant::now());
            shared.ui.export_modal = false;
        }

        self.check_export_style(&shared.tabs[shared.ui.sel_tab].armature, &mut shared.ui);

        // animated bones will be used throughout the program
        let anim = shared.tabs[shared.ui.sel_tab].selections.anim;
        let frame = shared.tabs[shared.ui.sel_tab].selections.anim_frame;
        let tab = &mut shared.tabs[shared.ui.sel_tab].armature;
        tab.animate_bones(anim, frame, shared.edit_mode.anim_open);
        shared.renderer.temp_arm = Armature {
            bones: shared.sel_tab_mut().armature.try_anim_bones().clone(),
            ..Default::default()
        };

        shared.sel_tab_mut().armature.init_bone_verts();

        // disable physics if current edited bone has physics properties.
        // this prevents the bone from being uncontrollable.
        let mut physics_bone_edited = false;
        let mode = &shared.edit_mode;
        if mode.is_moving || mode.is_scaling || mode.is_rotating {
            let armature = &shared.sel_tab().armature;
            let bone = armature.sel_bone(&shared.sel_tab().selections).unwrap();
            physics_bone_edited = shared.sel_tab().armature.has_physics(bone.id);
        }

        if !physics_bone_edited {
            // apply runtime-based construction (including physics)
            renderer::runtime_construction(
                &mut shared.renderer.temp_arm.bones,
                &mut shared.tabs[shared.ui.sel_tab].armature.try_anim_bones_mut(),
            );

            // the construction above usually affects the physics of animated_bones
            // instead of actual, so keep them consistent
            if shared.sel_tab().armature.animated_bones != None {
                for b in 0..shared.sel_tab().armature.bones.len() {
                    let sel_tab = shared.ui.sel_tab;
                    let anim_bones = &shared.tabs[sel_tab].armature.animated_bones;
                    let anim_bone = anim_bones.as_ref().unwrap()[b].clone();
                    let bone = &mut shared.tabs[sel_tab].armature.bones[b];
                    bone.phys_global_pos = anim_bone.phys_global_pos;
                    bone.phys_global_rot = anim_bone.phys_global_rot;
                    bone.phys_global_scale = anim_bone.phys_global_scale;
                    bone.phys_global_orbit = anim_bone.phys_global_orbit;
                    bone.phys_global_orbit_diff = anim_bone.phys_global_orbit_diff;
                    bone.phys_global_orbit_vel = anim_bone.phys_global_orbit_vel;
                }
            }
        } else {
            renderer::construction(&mut shared.renderer.temp_arm.bones);
        }

        if shared.cutscene.open {
            // render cutscene
            shared.cutscene.editor_camera.window = shared.tabs[shared.ui.sel_tab].camera.window;
            shared.cutscene.animate(&shared.tabs);
            if shared.cutscene.stage {
                let window = shared.tabs[0].camera.window;
                cutscene_renderer::render_stage(
                    &mut shared.renderer,
                    &shared.cutscene,
                    &shared.config,
                    &self.gpu.queue,
                    render_pass,
                    &shared.tabs,
                    window,
                    false,
                );
            } else {
                cutscene_renderer::render(
                    &mut shared.renderer,
                    &shared.cutscene,
                    &shared.config,
                    &self.gpu.queue,
                    render_pass,
                    &shared.tabs,
                    &shared.input,
                    &mut shared.events,
                );
            }
        } else {
            // render armature
            self.render_other_armatures(0, shared.ui.sel_tab, render_pass, shared);
            renderer::render(
                render_pass,
                &self.gpu.queue,
                &shared.input,
                &shared.tabs[shared.ui.sel_tab],
                &shared.config,
                &shared.edit_mode,
                &shared.tabs[shared.ui.sel_tab].selections,
                &mut shared.renderer,
                &mut shared.events,
            );
            self.render_other_armatures(shared.ui.sel_tab, shared.tabs.len(), render_pass, shared);
        }
    }

    // Renders all armatures from a min and max range.
    fn render_other_armatures(
        &mut self,
        min: usize,
        max: usize,
        render_pass: &mut wgpu::RenderPass,
        shared: &mut shared::Shared,
    ) {
        let camera = shared.sel_tab().camera.clone();
        let queue = &self.gpu.queue;
        for t in min..max {
            if t == shared.ui.sel_tab || shared.tabs[t].armature.tab_opacity == 0. {
                continue;
            }
            let tab = &mut shared.tabs[t];
            let opacity = &tab.armature.tab_opacity;
            utils::render_armature(
                queue,
                render_pass,
                tab,
                &camera,
                &shared.config,
                *opacity,
                tab.armature.tab_pos,
                &tab.bone_buffer,
            );
        }
    }

    // processes style to export, if appropriate
    fn check_export_style(&self, armature: &Armature, shared_ui: &mut Ui) {
        let _path = shared_ui.export_style_path.lock().unwrap();
        let mut _web_buf: Vec<u8>;

        #[cfg(not(target_arch = "wasm32"))]
        let path_str = _path.to_str().unwrap().to_string();
        #[cfg(target_arch = "wasm32")]
        let path_str = " ";

        if shared_ui.export_style_id == usize::MAX || path_str == "" {
            return;
        }

        // initialize zip file (native/web)
        let mut zip;
        let options;
        #[cfg(not(target_arch = "wasm32"))]
        {
            zip = zip::ZipWriter::new(
                std::fs::File::create(_path.as_path().to_str().unwrap().to_string()).unwrap(),
            );
            options = zip::write::FullFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
        }
        #[cfg(target_arch = "wasm32")]
        {
            // create zip file
            _web_buf = vec![];
            let cursor = std::io::Cursor::new(&mut _web_buf);
            zip = zip::ZipWriter::new(cursor);
            options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
        }

        // go thru all textures of this style, and save them as png in the zip
        let style = &armature
            .styles
            .iter()
            .find(|s| s.id == shared_ui.export_style_id as i32)
            .unwrap();
        for tex in &style.textures {
            let tex_data = &armature.tex_data;
            let data = tex_data.iter().find(|t| t.id == tex.data_id);
            if data == None {
                continue;
            }

            // encode texture to png
            let img = &data.unwrap().image;
            let mut buf = vec![];
            let encoder = image::codecs::png::PngEncoder::new(&mut buf);
            let rgba8 = image::ExtendedColorType::Rgba8;
            encoder
                .write_image(&img.to_rgba8(), img.width(), img.height(), rgba8)
                .unwrap();

            // save texture into zip
            zip.start_file(format!("{}.png", tex.name), options.clone())
                .unwrap();
            zip.write(&buf).unwrap();
        }

        // save zip (native/web)
        #[cfg(not(target_arch = "wasm32"))]
        zip.finish().unwrap();
        #[cfg(target_arch = "wasm32")]
        {
            let bytes = zip.finish().unwrap().into_inner().to_vec();
            downloadZip(bytes, "Spritesheet".to_string());
        }

        // turn off exporting style
        shared_ui.export_style_id = usize::MAX;
    }

    fn check_export(&self, shared: &mut shared::Shared) -> Result<()> {
        // if the spritesheet timer has initiaed, wait a little for all buffers to complete before saving them
        let elapsed = &mut shared.ui.spritesheet_elapsed;
        let duration_in_millis = 250;

        // keep timer still until all frames have been mapped
        let mut total_frames = 0;
        for sheet in &shared.ui.rendered_spritesheets {
            total_frames += sheet.len();
        }
        if *shared.ui.mapped_frames.lock().unwrap() < total_frames {
            *elapsed = Some(Instant::now());
        }

        if *elapsed != None && elapsed.unwrap().elapsed().as_millis() > duration_in_millis {
            if shared.cutscene.open {
                let cutscene = &shared.cutscene;
                self.skf_pack_cutscene_video(cutscene, &mut shared.ui, &mut shared.events)?;
            } else {
                let sel_tab = shared.ui.sel_tab;
                if shared.ui.exporting_video_type != ExportVideoType::None {
                    let armature = &shared.tabs[sel_tab].armature;
                    self.skf_pack_videos(armature, &mut shared.ui, &mut shared.events)?;
                } else {
                    self.skf_spritesheet(&shared.tabs[sel_tab].armature, &mut shared.ui)?
                }
            }

            shared.ui.spritesheet_elapsed = None;
            shared.ui.modal = false;
            *shared.ui.mapped_frames.lock().unwrap() = 0;
        }

        Ok(())
    }

    fn skf_spritesheet(&self, armature: &Armature, shared_ui: &mut Ui) -> std::io::Result<()> {
        if cfg!(target_arch = "wasm32") {
            let mut buf: Vec<u8> = Vec::new();
            let cursor = std::io::Cursor::new(&mut buf);
            let mut zip = zip::ZipWriter::new(cursor);
            let options = zip::write::FullFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            self.skf_pack_sprites(armature, shared_ui, &mut zip, &options);
            let _bytes = zip.finish().unwrap().into_inner().to_vec();
            #[cfg(target_arch = "wasm32")]
            downloadZip(_bytes, Saving::Spritesheet.to_string());
        } else {
            let path = shared_ui.file_paths.lock().unwrap()[0].clone();
            let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
            let options = zip::write::FullFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            self.skf_pack_sprites(armature, shared_ui, &mut zip, &options);
            _ = zip.finish();
        }

        Ok(())
    }

    // sprite-packing stuff that applies to both native and web
    fn skf_pack_sprites<W: Write + Seek>(
        &self,
        armature: &Armature,
        shared_ui: &mut Ui,
        zip: &mut zip::ZipWriter<W>,
        options: &FullFileOptions,
    ) {
        if shared_ui.image_sequences {
            let bufs = utils::encode_sequence(
                &armature.animations,
                shared_ui,
                self,
                shared_ui.sprite_size,
            );

            let mut buf_idx = 0;
            for a in 0..shared_ui.exporting_anims.len() {
                if !shared_ui.exporting_anims[a] {
                    continue;
                }
                zip.add_directory(armature.animations[a].name.clone(), options.clone())
                    .unwrap();
                for b in 0..bufs[buf_idx].len() {
                    let png_name =
                        armature.animations[a].name.to_string() + "/" + &b.to_string() + ".png";
                    zip.start_file(png_name, options.clone()).unwrap();
                    zip.write(&bufs[buf_idx][b]).unwrap();
                }
                buf_idx += 1;
            }
        } else {
            let bufs = utils::encode_spritesheets(armature, shared_ui, self);
            for b in 0..bufs.len() {
                let png_name = b.to_string() + ".png";
                zip.start_file(png_name, options.clone()).unwrap();
                zip.write(&bufs[b]).unwrap();
            }
        }
    }

    fn skf_pack_videos(
        &self,
        armature: &Armature,
        shared_ui: &mut Ui,
        events: &mut EventState,
    ) -> Result<()> {
        let path;
        if cfg!(target_arch = "wasm32") {
            path = PathBuf::new()
        } else {
            path = shared_ui.file_paths.lock().unwrap()[0].clone();
            if std::fs::exists(&path)? {
                std::fs::remove_dir_all(&path)?;
            }
            std::fs::create_dir(&path)?;
        }

        let ffmpeg_bin = if shared_ui.use_system_ffmpeg {
            "ffmpeg".to_string()
        } else {
            let is_windows = cfg!(target_os = "windows");
            let ext = if is_windows { "ffmpeg.exe" } else { "ffmpeg" };
            utils::bin_path().join(ext).to_str().unwrap().to_string()
        };

        let bufs =
            utils::encode_sequence(&armature.animations, shared_ui, self, shared_ui.sprite_size);
        let mut buf_idx = 0;
        let size = shared_ui.sprite_size;
        for a in 0..armature.animations.len() {
            let mut base = path.clone();
            if !shared_ui.exporting_anims[a] {
                continue;
            }
            base = base.join(armature.animations[a].name.clone());
            let mut _path_str = &base.to_str().unwrap().to_string();
            let fps = armature.animations[a].fps;
            #[cfg(target_arch = "wasm32")]
            {
                _path_str = &armature.animations[a].name;
            }

            // encode and export videos via ffmpeg
            if shared_ui.exporting_video_type == ExportVideoType::Mp4 {
                match Self::encode_video(bufs[buf_idx].clone(), fps, size, _path_str, &ffmpeg_bin) {
                    Err(e) => events.open_modal_raw(&e.to_string(), false),
                    _ => {}
                };
            } else {
                match Self::encode_gif(bufs[buf_idx].clone(), fps, size, _path_str, &ffmpeg_bin) {
                    Err(e) => events.open_modal_raw(&e.to_string(), false),
                    _ => {}
                };
            };

            buf_idx += 1;
        }

        Ok(())
    }

    fn skf_pack_cutscene_video(
        &self,
        cutscene: &Cutscene,
        shared_ui: &mut Ui,
        events: &mut EventState,
    ) -> Result<()> {
        let path;
        if cfg!(target_arch = "wasm32") {
            path = PathBuf::new()
        } else {
            path = shared_ui.file_paths.lock().unwrap()[0].clone();
        }

        let ffmpeg_bin = if shared_ui.use_system_ffmpeg {
            "ffmpeg".to_string()
        } else {
            let is_windows = cfg!(target_os = "windows");
            let ext = if is_windows { "ffmpeg.exe" } else { "ffmpeg" };
            utils::bin_path().join(ext).to_str().unwrap().to_string()
        };

        let anim = &vec![cutscene.animation.clone()];
        let res = cutscene.cam().scale * shared_ui.scene_res_quality;
        shared_ui.exporting_anims = vec![true];
        let bufs = utils::encode_sequence(anim, shared_ui, self, res);

        let mut _path_str = &path.to_str().unwrap().to_string();
        let fps = cutscene.animation.fps;
        #[cfg(target_arch = "wasm32")]
        {
            _path_str = &cutscene.animation.name;
        }

        // encode and export videos via ffmpeg
        if shared_ui.exporting_video_type == ExportVideoType::Mp4 {
            match Self::encode_video(bufs[0].clone(), fps, res, _path_str, &ffmpeg_bin) {
                Err(e) => events.open_modal_raw(&e.to_string(), false),
                _ => {}
            };
        } else {
            match Self::encode_gif(bufs[0].clone(), fps, res, _path_str, &ffmpeg_bin) {
                Err(e) => events.open_modal_raw(&e.to_string(), false),
                _ => {}
            };
        };

        Ok(())
    }

    fn init_buffers_and_bindgroups(
        &self,
        renderer: &mut Renderer,
        tabs: &mut Vec<ArmatureTab>,
        cutscene: &mut Cutscene,
    ) {
        let max = 5000;
        if renderer.meshframe_buffer.index == None {
            renderer.bone_buffer.init(&self.gpu.device, max);
            renderer.prev_onion_buffer.init(&self.gpu.device, max);
            renderer.next_onion_buffer.init(&self.gpu.device, max);
            renderer.point_buffer.init(&self.gpu.device, max);
            renderer.kite_buffer.init(&self.gpu.device, max);
            renderer.sel_bone_buffer.init(&self.gpu.device, max);
            renderer.gridline_buffer.init(&self.gpu.device, max);
            renderer.meshframe_buffer.init(&self.gpu.device, max);
            renderer.ring_buffer.init(&self.gpu.device, 100);
            renderer.selected_ring_buffer.init(&self.gpu.device, 100);
            renderer.rect_buffer.init(&self.gpu.device, max);
            renderer.edit_mesh_buffer.init(&self.gpu.device, 1000);
        }
        for tab in tabs {
            if tab.bone_buffer.index == None {
                tab.bone_buffer.init(&self.gpu.device, max);
            }
        }
        for arm in &mut cutscene.armatures {
            if arm.bone_buffer.index == None {
                arm.bone_buffer.init(&self.gpu.device, max);
            }
        }
        let bytes = include_bytes!("../assets/flow-kite.png");
        self.load_bindgroup(&mut renderer.flow_kite_bindgroup, bytes);
        let bytes = include_bytes!("../assets/circle.png");
        self.load_bindgroup(&mut renderer.circle_bindgroup, bytes);
        let bytes = include_bytes!("../assets/transform-ring.png");
        self.load_bindgroup(&mut renderer.ring_bindgroup, bytes);
        let bytes = include_bytes!("../assets/selected-ring.png");
        self.load_bindgroup(&mut renderer.selected_ring_bindgroup, bytes);

        if renderer.generic_bindgroup == None {
            renderer.generic_bindgroup = Some(renderer::create_texture_bind_group(
                vec![255, 255, 255, 255],
                Vec2::new(1., 1.),
                &Some(self),
            ));
        }
    }

    fn load_bindgroup(&self, bindgroup: &mut Option<wgpu::BindGroup>, bytes: &[u8]) {
        if *bindgroup == None {
            let img = image::load_from_memory(bytes).unwrap();
            *bindgroup = Some(renderer::create_texture_bind_group(
                img.clone().into_rgba8().to_vec(),
                Vec2::new(img.width() as f32, img.height() as f32),
                &Some(self),
            ));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&self, shared: &mut Shared) {
        let mut save_path = PathBuf::new();
        let saving_type = shared.ui.saving.lock().unwrap().clone();
        match saving_type {
            Saving::CustomPath => {
                // saving to a path set by user file dialog
                save_path = shared.ui.file_paths.lock().unwrap()[0].clone();
                shared.ui.changed_window_name = false;
                shared.events.open_modal("saving", true);
                *shared.ui.save_finished.lock().unwrap() = false;

                shared.ui.add_to_recent_paths(&save_path);

                // user shouldn't be allowed to quit SkelForm until saving is done
                shared.ui.can_quit = false;

                // save this path
                shared.sel_tab_mut().armature.path = Some(save_path.clone());
            }
            Saving::Exporting => {
                save_path = shared.ui.file_paths.lock().unwrap()[0].clone();
                shared.events.open_modal("exporting", true);
                *shared.ui.export_finished.lock().unwrap() = false;
                shared.ui.can_quit = false;
            }
            Saving::Autosaving => {
                let dir_init = directories_next::ProjectDirs::from("com", "retropaint", "skelform");
                save_path = dir_init.unwrap().data_dir().to_path_buf();
                save_path.push("autosave.skf");
                let freq = shared.config.autosave_frequency as f32;
                let in_cooldown = shared.edit_mode.time - shared.last_autosave < freq;
                if in_cooldown {
                    *shared.ui.saving.lock().unwrap() = Saving::None;
                    return;
                }
                shared.ui.add_to_recent_paths(&save_path);
                shared.last_autosave = shared.edit_mode.time;
            }
            _ => {}
        }

        // take screenshot of armature, for thumbnail
        let mut frames = vec![];
        let camera = shared.tabs[shared.ui.sel_tab].camera.clone();
        self.take_screenshot(
            shared.screenshot_res,
            &mut shared.tabs[shared.ui.sel_tab].armature,
            &camera,
            &shared.config.colors.background,
            &mut frames,
            &mut shared.ui.mapped_frames,
            &shared.renderer,
        );
        let buffer = frames[0].buffer.clone();
        let screenshot_res = shared.screenshot_res;

        let mut armature = shared.sel_tab().armature.clone();
        let camera = shared.sel_tab().camera.clone();
        let edit_mode = shared.edit_mode.clone();

        // clear export options
        shared.edit_mode.export_bake_ik = false;
        shared.edit_mode.export_exclude_ik = false;
        shared.edit_mode.export_clear_color = Color::new(0, 0, 0, 0);
        shared.edit_mode.export_img_format = ExportImgFormat::PNG;

        let was_exporting = *shared.ui.saving.lock().unwrap() == Saving::Exporting;
        let autosaving = *shared.ui.saving.lock().unwrap() == Saving::Autosaving;
        *shared.ui.saving.lock().unwrap() = Saving::None;

        let save_finished = Arc::clone(&shared.ui.save_finished);
        let export_finished = Arc::clone(&shared.ui.export_finished);
        let device = self.gpu.device.clone();
        let surface_format = self.gpu.surface_format;
        std::thread::spawn(move || {
            let mut png_bufs = vec![];
            let mut sizes = vec![];

            if armature.styles.len() > 0 && armature.styles[0].textures.len() > 0 {
                (png_bufs, sizes) = utils::create_tex_sheet(&mut armature, &edit_mode);
            }

            let (armatures_json, editor_json) =
                utils::prepare_files(&armature, camera, sizes.clone(), &edit_mode);

            // create zip file
            let mut zip = zip::ZipWriter::new(std::fs::File::create(save_path.clone()).unwrap());

            let options = zip::write::FullFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);

            let thumb_buf = utils::process_screenshot(
                &buffer,
                &device,
                surface_format,
                screenshot_res,
                screenshot_res,
            );

            // save relevant files into the zip
            zip.start_file("armature.json", options.clone()).unwrap();
            zip.write(armatures_json.as_bytes()).unwrap();
            zip.start_file("editor.json", options.clone()).unwrap();
            zip.write(editor_json.as_bytes()).unwrap();
            zip.start_file("thumbnail.png", options.clone()).unwrap();
            zip.write(&thumb_buf).unwrap();
            zip.start_file("readme.md", options.clone()).unwrap();
            zip.write(include_bytes!("../assets/skf_readme.md"))
                .unwrap();
            let atlas_ext = match edit_mode.export_img_format {
                ExportImgFormat::PNG => ".png",
                ExportImgFormat::JPG => ".jpg",
            };
            for i in 0..png_bufs.len() {
                let atlas_name = format!("atlas{}{}", i.to_string(), atlas_ext);
                zip.start_file(atlas_name, options.clone()).unwrap();
                zip.write(&png_bufs[i]).unwrap();
            }

            zip.finish().unwrap();

            let path_str: &str = save_path.to_str().unwrap();
            let _ = std::fs::copy(save_path.clone(), path_str.to_owned() + "~");

            // trigger saving modal if manually saving
            if !autosaving {
                if was_exporting {
                    *export_finished.lock().unwrap() = true;
                } else {
                    *save_finished.lock().unwrap() = true;
                }
            }
        });
    }

    pub fn save_cutscene(&self, shared: &mut Shared) -> std::io::Result<()> {
        // saving to a path set by user file dialog
        let mut save_path = shared.ui.file_paths.lock().unwrap()[0].clone();
        save_path.set_extension("skfcs");
        shared.ui.changed_window_name = false;
        shared.events.open_modal("saving", true);
        *shared.ui.saving.lock().unwrap() = Saving::None;
        shared.cutscene.path = Some(save_path.clone());

        // take screenshot of armature, for thumbnail
        let mut frames = vec![];
        self.take_cutscene_screenshot(
            shared.cutscene.cam().scale * shared.ui.scene_res_quality,
            &shared.cutscene.clear_color.clone(),
            &mut frames,
            &mut shared.ui.mapped_frames,
            &shared.renderer,
            &mut shared.cutscene,
            &shared.config,
            &mut shared.tabs,
        );
        let buffer = frames[0].buffer.clone();
        let output_size = shared.screenshot_res;
        let thumb_buf = utils::process_screenshot(
            &buffer,
            &self.gpu.device,
            self.gpu.surface_format,
            shared.cutscene.cam().scale * shared.ui.scene_res_quality,
            output_size,
        );

        #[cfg(not(target_arch = "wasm32"))]
        shared.ui.add_to_recent_paths(&save_path);

        // user shouldn't be allowed to quit SkelForm until saving is done
        shared.ui.can_quit = false;

        // create zip file
        let mut zip = zip::ZipWriter::new(std::fs::File::create(save_path.clone())?);
        let options = zip::write::FullFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("cutscene.json", options.clone()).unwrap();
        zip.write(serde_json::to_string(&shared.cutscene)?.as_bytes())?;
        zip.start_file("thumbnail.png", options.clone()).unwrap();
        zip.write(&thumb_buf).unwrap();
        zip.finish()?;

        shared.cutscene.undo_states.unsaved_undo_actions =
            shared.cutscene.undo_states.undo_actions.len();

        *shared.ui.save_finished.lock().unwrap() = true;

        Ok(())
    }

    pub fn take_screenshot(
        &self,
        screenshot_res: Vec2,
        armature: &mut Armature,
        camera: &Camera,
        clear_color: &Color,
        rendered_frames: &mut Vec<RenderedFrame>,
        mapped_frames: &mut Arc<Mutex<usize>>,
        renderer: &Renderer,
    ) {
        let width = screenshot_res.x as u32;
        let height = screenshot_res.y as u32;

        let format;
        match self.gpu.surface_format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                format = wgpu::TextureFormat::Bgra8Unorm;
            }
            _ => format = self.gpu.surface_format,
        }
        let capture_texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            label: Some("Capture Texture"),
            view_formats: &[],
        });

        let capture_view = capture_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let device = &self.gpu.device;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        {
            let mut capture_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Capture Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &capture_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear_color.r as f64 / 255.,
                            g: clear_color.g as f64 / 255.,
                            b: clear_color.b as f64 / 255.,
                            a: 0.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            capture_pass.set_pipeline(&self.scene.pipeline);

            // render armature with for screenshot purposes
            let queue = &self.gpu.queue;
            renderer::render_screenshot(&mut capture_pass, armature, &camera, renderer, queue);
        }

        // pad screenshot width to a multiple of 256
        let bytes_per_pixel = 4;
        let unpadded_bytes_per_row = width * bytes_per_pixel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as u32;
        let padded_bytes_per_row = ((unpadded_bytes_per_row + align - 1) / align) * align;

        let buffer_size = (padded_bytes_per_row * height * 4) as u64;
        let output_buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Readback Buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &capture_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &output_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        rendered_frames.push(RenderedFrame {
            buffer: output_buffer.clone(),
            width,
            height,
        });

        let arc_mapped_frames = Arc::clone(mapped_frames);
        self.gpu.queue.submit(std::iter::once(encoder.finish()));
        let buffer_slice = output_buffer.slice(..);
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            if let Ok(()) = result {
                *arc_mapped_frames.lock().unwrap() += 1;
            } else {
                println!("Failed to map buffer for read.");
            }
        });
    }

    pub fn take_cutscene_screenshot(
        &self,
        screenshot_res: Vec2,
        clear_color: &Color,
        rendered_frames: &mut Vec<RenderedFrame>,
        mapped_frames: &mut Arc<Mutex<usize>>,
        renderer: &Renderer,
        cutscene: &mut Cutscene,
        config: &Config,
        tabs: &mut Vec<ArmatureTab>,
    ) {
        let width = screenshot_res.x as u32;
        let height = screenshot_res.y as u32;

        let format;
        match self.gpu.surface_format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                format = wgpu::TextureFormat::Bgra8Unorm;
            }
            _ => format = self.gpu.surface_format,
        }
        let capture_texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            label: Some("Capture Texture"),
            view_formats: &[],
        });

        let capture_view = capture_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let device = &self.gpu.device;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Capture Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &capture_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear_color.r as f64 / 255.,
                            g: clear_color.g as f64 / 255.,
                            b: clear_color.b as f64 / 255.,
                            a: 0.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            render_pass.set_pipeline(&self.scene.pipeline);

            // render armature with for screenshot purposes
            let rp = &mut render_pass;
            let queue = &self.gpu.queue;
            let window = tabs[0].camera.window;
            cutscene_renderer::render_stage(
                &renderer, cutscene, config, queue, rp, tabs, window, true,
            );
        }

        // pad screenshot width to a multiple of 256
        let bytes_per_pixel = 4;
        let unpadded_bytes_per_row = width * bytes_per_pixel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as u32;
        let padded_bytes_per_row = ((unpadded_bytes_per_row + align - 1) / align) * align;

        let buffer_size = (padded_bytes_per_row * height) as u64;
        let output_buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Readback Buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &capture_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &output_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        rendered_frames.push(RenderedFrame {
            buffer: output_buffer.clone(),
            width,
            height,
        });

        let arc_mapped_frames = Arc::clone(mapped_frames);
        self.gpu.queue.submit(std::iter::once(encoder.finish()));
        let buffer_slice = output_buffer.slice(..);
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            if let Ok(()) = result {
                *arc_mapped_frames.lock().unwrap() += 1;
            } else {
                println!("Failed to map buffer for read.");
            }
        });
    }

    fn encode_video(
        rendered_frames: Vec<Vec<u8>>,
        fps: i32,
        window: Vec2,
        path: &String,
        _ffmpeg_bin: &String,
    ) -> Result<()> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            #[rustfmt::skip]
            let mut child = Command::new(_ffmpeg_bin)
                .args(["-y", "-f", "rawvideo", "-pixel_format", "rgba", "-video_size", &format!("{}x{}", window.x, window.y), 
                    "-framerate", &fps.to_string(), "-i", "pipe:0", 
                    // disabled: manual encoder codec - not needed for now
                    // "-c:v", codec, 
                    "-pix_fmt", "yuv420p",
                    &format!("{}.mp4", path.to_string())])
                .stdin(Stdio::piped())
                .spawn()?;

            // process video frames
            let stdin = child.stdin.as_mut().unwrap();
            for frame in &rendered_frames {
                let rgb = image::load_from_memory(&frame).unwrap();
                stdin.write_all(&rgb.to_rgba8())?;
            }

            drop(child.stdin.take());
            child.wait().unwrap();
        }

        #[cfg(target_arch = "wasm32")]
        {
            let mut raw_video = vec![];
            for frame in rendered_frames {
                let rgb = image::load_from_memory(&frame).unwrap();
                for chunk in rgb.to_rgba8().chunks_exact(4) {
                    raw_video.push(chunk[0]);
                    raw_video.push(chunk[1]);
                    raw_video.push(chunk[2]);
                }
            }
            let split: Vec<&str> = path.split('/').collect();
            downloadMp4(raw_video, window.x, window.y, split.last().unwrap(), fps);
        }

        Ok(())
    }

    fn encode_gif(
        rendered_frames: Vec<Vec<u8>>,
        fps: i32,
        window: Vec2,
        path: &String,
        _ffmpeg_bin: &String,
    ) -> Result<()> {
        #[cfg(target_arch = "wasm32")]
        {
            let split: Vec<&str> = path.split('/').collect();
            for frame in rendered_frames {
                addGifFrame(frame);
            }
            downloadGif(window.x, window.y, split.last().unwrap(), fps);
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            #[rustfmt::skip]
            let mut child = Command::new(_ffmpeg_bin)
            .args(["-y", "-f", "rawvideo", "-pixel_format", "rgba", "-video_size", &format!("{}x{}", window.x, window.y), 
                "-framerate", &fps.to_string(), "-i", "pipe:0", "-filter_complex",
                "[0:v] fps=30,split [a][b]; \
                 [a] palettegen=stats_mode=diff [p]; \
                 [b][p] paletteuse=dither=sierra2_4a",
                "-loop", "0",
                &format!("{}.gif", path)
            ])
            .stdin(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;

            let stdin = child.stdin.as_mut().unwrap();
            for frame in &rendered_frames {
                let rgb = image::load_from_memory(&frame).unwrap();
                stdin.write_all(&rgb.to_rgba8())?;
            }

            child.wait().unwrap();
            let _ = std::fs::remove_file("palette.png");
        }

        Ok(())
    }
}

pub struct Gpu {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface_config: wgpu::SurfaceConfiguration,
    pub surface_format: wgpu::TextureFormat,
}

impl Gpu {
    pub fn resize(&mut self, width: u32, height: u32) {
        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface.configure(&self.device, &self.surface_config);
    }

    pub async fn new_async(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Self {
        let surface: wgpu::Surface;
        #[allow(unused_mut, unused_assignments)]
        let mut instance = wgpu::Instance::new(&InstanceDescriptor::default());

        // force DX12 on Windows
        #[cfg(target_os = "windows")]
        {
            let backends = wgpu::Backend::Dx12;
            instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends: backends.into(),
                ..Default::default()
            });
        }

        // force WebGL2 on web
        #[cfg(target_arch = "wasm32")]
        {
            instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends: wgpu::Backends::GL,
                ..Default::default()
            });
        }

        surface = instance.create_surface(window).unwrap();

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .unwrap();

        // set some WGPU/WebGPU features as optional, but use if adapter allows
        let adapter_features = adapter.features();
        let mut features_wgpu = FeaturesWGPU::default();
        if adapter_features.contains(Features::TEXTURE_FORMAT_16BIT_NORM) {
            features_wgpu.insert(FeaturesWGPU::TEXTURE_FORMAT_16BIT_NORM);
        }

        let (device, queue) = {
            adapter
                .request_device(&wgpu::DeviceDescriptor {
                    label: Some("WGPU Device"),
                    memory_hints: wgpu::MemoryHints::default(),
                    required_features: wgpu::Features {
                        features_wgpu,
                        features_webgpu: wgpu::FeaturesWebGPU::default(),
                    },
                    #[cfg(not(target_arch = "wasm32"))]
                    required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                    #[cfg(all(target_arch = "wasm32"))]
                    required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                        .using_resolution(adapter.limits()),
                    trace: wgpu::Trace::Off,
                    experimental_features: ExperimentalFeatures::disabled(),
                })
                .await
                .expect("Failed to request a device!")
        };

        let surface_capabilities = surface.get_capabilities(&adapter);

        let surface_format = surface_capabilities
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb()) // egui wants a non-srgb surface texture
            .unwrap_or(surface_capabilities.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: surface_capabilities.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        surface.configure(&device, &surface_config);

        Self {
            surface,
            device,
            queue,
            surface_config,
            surface_format,
        }
    }
}

struct Scene {
    pub pipeline: wgpu::RenderPipeline,
    pub blit_pipeline: wgpu::RenderPipeline,
}

impl Scene {
    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        bind_group_layout: &BindGroupLayout,
    ) -> Self {
        let pipeline = Self::create_pipeline(device, surface_format, &bind_group_layout);
        let blit_pipeline = Self::create_blit_pipeline(device, surface_format);

        Self {
            pipeline,
            blit_pipeline,
        }
    }

    fn create_blit_pipeline(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let blit_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Blit Bind Group Layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
        let blit_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Blit Pipeline Layout"),
            bind_group_layouts: &[&blit_bind_group_layout],
            push_constant_ranges: &[],
        });
        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Blit Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blit.wgsl").into()),
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Blit Pipeline"),
            layout: Some(&blit_pipeline_layout),

            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_main"),
                buffers: &[], // fullscreen triangle, no vertex buffer
                compilation_options: Default::default(),
            },

            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),

            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },

            depth_stencil: None,

            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },

            multiview: None,
            cache: None,
        })
    }

    fn create_pipeline(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        bind_group_layout: &BindGroupLayout,
    ) -> wgpu::RenderPipeline {
        let shader_str = &String::from_utf8(include_bytes!("shader.wgsl").to_vec())
            .unwrap()
            .to_string();
        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(shader_str)),
        });

        let attributes =
            wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4].to_vec();
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        };

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("test"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vertex_main"),
                buffers: &[vertex_layout],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Cw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
                unclipped_depth: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        })
    }
}

// #[cfg(test)]
// mod tests {
//     use crate::shared::{AnimElement, Shared, Vec2};
//     use crate::{armature_window, file_reader};

//     fn init_shared() -> Shared {
//         let mut shared = Shared::default();
//         shared.armature.new_bone(-1);
//         shared.armature.new_bone(-1);
//         shared.armature.new_bone(-1);
//         armature_window::drag_bone(&mut shared.armature, false, 2, 1);
//         armature_window::drag_bone(&mut shared.armature, false, 1, 0);
//         shared.ui.init_empty_loc();
//         shared
//     }

//     // todo: add headless wgpu and egui to test those that depend on it

//     #[test]
//     fn import_skf() {
//         let mut shared = init_shared();
//         *shared.ui.file_name.lock().unwrap() = "./samples/skellington.skf".to_string();
//         *shared.ui.import_contents.lock().unwrap() = vec![0];
//         file_reader::read_import(&mut shared, None, None, None, None);
//         assert_eq!(shared.armature.bones[0].name != "New Bone", true);
//         assert_eq!(shared.armature.styles.len() > 0, true);
//     }

//     // check if exported skf is same as imported
//     #[test]
//     fn export_skf() {
//         let mut shared = init_shared();
//         *shared.ui.file_name.lock().unwrap() = "./samples/skellington.skf".to_string();
//         *shared.ui.import_contents.lock().unwrap() = vec![0];
//         file_reader::read_import(&mut shared, None, None, None, None);
//         assert_eq!(shared.armature.bones[0].name != "New Bone", true);
//         assert_eq!(shared.armature.styles.len() > 0, true);
//     }

//     #[test]
//     fn import_psd() {
//         let mut shared = init_shared();
//         *shared.ui.file_name.lock().unwrap() = "./samples/skellington.psd".to_string();
//         *shared.ui.import_contents.lock().unwrap() = vec![0];
//         file_reader::read_import(&mut shared, None, None, None, None);
//         assert_eq!(shared.armature.bones[0].name != "New Bone", true);
//         assert_eq!(shared.armature.styles.len() > 0, true);
//     }

//     #[test]
//     fn drag_bone_above() {
//         let mut shared = init_shared();
//         shared.armature.bones[0].name = "Bone0".to_string();
//         shared.armature.bones[1].name = "Bone1".to_string();
//         shared.armature.bones[2].name = "Bone2".to_string();
//         armature_window::drag_bone(&mut shared, true, 2, 1);
//         assert_eq!(shared.armature.bones[1].name, "Bone2");
//     }

//     #[test]
//     fn drag_bone_directly() {
//         let mut shared = init_shared();
//         shared.armature.bones[0].name = "Bone0".to_string();
//         shared.armature.bones[1].name = "Bone1".to_string();
//         shared.armature.bones[2].name = "Bone2".to_string();
//         armature_window::drag_bone(&mut shared, false, 2, 1);
//         assert_eq!(shared.armature.bones[2].parent_id, 1);
//     }
// }
