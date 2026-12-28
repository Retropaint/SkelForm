//! Easily-accessible and frequently-shared data.

use crate::*;

use std::{
    fmt,
    ops::{DivAssign, MulAssign},
    path::PathBuf,
    str::FromStr,
};

use std::sync::Mutex;
use wgpu::BindGroup;

use strum::{EnumString, FromRepr};

use serde::{Deserialize, Serialize};

#[rustfmt::skip]
#[repr(C)]
#[derive(Debug,Serialize,Deserialize,Default,Copy,Clone,bytemuck::Pod,bytemuck::Zeroable)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl From<egui::Pos2> for Vec2 {
    fn from(pos: egui::Pos2) -> Vec2 {
        Vec2::new(pos.x, pos.y)
    }
}

impl From<egui::Vec2> for Vec2 {
    fn from(pos: egui::Vec2) -> Vec2 {
        Vec2::new(pos.x, pos.y)
    }
}

impl From<(u32, u32)> for Vec2 {
    fn from(pos: (u32, u32)) -> Vec2 {
        Vec2::new(pos.0 as f32, pos.1 as f32)
    }
}

impl Into<egui::Pos2> for Vec2 {
    fn into(self) -> egui::Pos2 {
        egui::Pos2::new(self.x, self.y)
    }
}

impl Into<egui::Vec2> for Vec2 {
    fn into(self) -> egui::Vec2 {
        egui::Vec2::new(self.x, self.y)
    }
}

impl Vec2 {
    pub const ZERO: Self = Self::new(0., 0.);

    pub const fn new(x: f32, y: f32) -> Vec2 {
        Vec2 { x, y }
    }

    pub fn mag(&self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn normalize(&self) -> Vec2 {
        let mag = self.mag();
        if mag == 0. {
            return Vec2::default();
        }
        Vec2::new(self.x / mag, self.y / mag)
    }

    pub fn floor(&self) -> Self {
        Vec2::new(self.x.floor(), self.y.floor())
    }
}

impl MulAssign<f32> for Vec2 {
    fn mul_assign(&mut self, other: f32) {
        self.x *= other;
        self.y *= other;
    }
}

impl DivAssign<f32> for Vec2 {
    fn div_assign(&mut self, other: f32) {
        self.x /= other;
        self.y /= other;
    }
}

macro_rules! impl_assign_for_vec2 {
    ($trait:ident, $method:ident, $op:tt) => {
        impl std::ops::$trait for Vec2 {
            fn $method(&mut self, other: Vec2) {
                self.x $op other.x;
                self.y $op other.y;
            }
        }
    };
}

impl_assign_for_vec2!(AddAssign, add_assign, +=);
impl_assign_for_vec2!(SubAssign, sub_assign, -=);
impl_assign_for_vec2!(DivAssign, div_assign, /=);
impl_assign_for_vec2!(MulAssign, mul_assign, *=);

macro_rules! impl_for_vec2 {
    ($trait:ident, $method:ident, $op:tt) => {
        impl std::ops::$trait for Vec2 {
            type Output = Self;

            #[inline(always)]
            fn $method(self, rhs: Self) -> Self {
                Self {
                    x: self.x $op rhs.x,
                    y: self.y $op rhs.y,
                }
            }
        }
    };
}

impl_for_vec2!(Add, add, +);
impl_for_vec2!(Sub, sub, -);
impl_for_vec2!(Mul, mul, *);
impl_for_vec2!(Div, div, /);

macro_rules! impl_f32_for_vec2 {
    ($trait:ident, $method:ident, $op:tt) => {
        impl std::ops::$trait<f32> for Vec2 {
            type Output = Self;

            #[inline(always)]
            fn $method(self, rhs: f32) -> Self {
                Self {
                    x: self.x $op rhs,
                    y: self.y $op rhs,
                }
            }
        }
    };
}

impl_f32_for_vec2!(Sub, sub, -);
impl_f32_for_vec2!(Mul, mul, *);
impl_f32_for_vec2!(Div, div, /);

impl PartialEq for Vec2 {
    fn eq(&self, other: &Vec2) -> bool {
        return self.x == other.x && self.y == other.y;
    }
}
impl fmt::Display for Vec2 {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let decimal_places = 3;
        let mut p = 0;
        let mut dp = 1.;
        while p < decimal_places {
            dp *= 10.;
            p += 1;
        }

        let x = (self.x * dp).trunc() / dp;
        let y = (self.y * dp).trunc() / dp;
        write!(f, "{}, {}", x, y)
    }
}

/// enable enum names to be cast to string
macro_rules! enum_string {
    ($type:ty) => {
        impl fmt::Display for $type {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "{:?}", self)
            }
        }
    };
}

// Higher-level vertex data, used for the SkF format.
// See GpuVertex for actual vertex data supplied to wgpu
#[rustfmt::skip]
#[repr(C)]
#[derive(PartialEq,serde::Serialize,serde::Deserialize,Copy,Clone,bytemuck::Pod,bytemuck::Zeroable,Debug)]
#[serde(default)]
pub struct Vertex {
    pub id: u32,
    pub pos: Vec2,
    pub uv: Vec2,
    pub init_pos: Vec2,
    #[serde(skip)]
    pub color: Color,
    #[serde(skip)]
    pub add_color: Color,
    #[serde(skip)]
    pub tint: TintColor,
    #[serde(skip)]
    pub offset_rot: f32,
}

// The vertex data supplied to wgpu.
#[rustfmt::skip]
#[repr(C)]
#[derive(PartialEq,serde::Serialize,serde::Deserialize,Copy,Clone,bytemuck::Pod,bytemuck::Zeroable,Debug,Default)]
#[serde(default)]
pub struct GpuVertex {
    pub pos: Vec2,
    pub uv: Vec2,
    #[serde(skip)]
    pub color: VertexColor,
    #[serde(skip)]
    pub add_color: VertexColor,
    #[serde(skip)]
    pub tint: TintColor,
}

impl Default for Vertex {
    fn default() -> Self {
        Vertex {
            id: 0,
            pos: Vec2::default(),
            uv: Vec2::default(),
            init_pos: Vec2::default(),
            color: Color::default(),
            add_color: Color::new(0, 0, 0, 0),
            tint: TintColor::new(1., 1., 1., 1.),
            offset_rot: 0.,
        }
    }
}

impl From<Vertex> for GpuVertex {
    fn from(vert: Vertex) -> GpuVertex {
        GpuVertex {
            pos: vert.pos,
            uv: vert.uv,
            color: vert.color.as_f32(),
            add_color: vert.add_color.as_f32(),
            tint: vert.tint,
        }
    }
}

#[repr(C)]
#[derive(PartialEq, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable, Debug, Default)]
pub struct VertexColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[rustfmt::skip]
#[repr(C)]
#[derive(PartialEq,Copy,Clone,bytemuck::Pod,bytemuck::Zeroable,Debug,serde::Deserialize,serde::Serialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r, g, b, a }
    }

    pub fn egui_rgba(self) -> egui::Color32 {
        egui::Color32::from_rgba_premultiplied(self.r, self.g, self.b, self.a)
    }

    pub fn from_egui_rgba(&mut self, rhs: egui::Color32) {
        self.r = rhs.r();
        self.g = rhs.g();
        self.b = rhs.b();
        self.a = rhs.a();
    }

    pub fn as_f32(&self) -> VertexColor {
        VertexColor {
            r: self.r as f32 / 255.,
            g: self.g as f32 / 255.,
            b: self.b as f32 / 255.,
            a: self.a as f32 / 255.,
        }
    }
}

impl std::ops::AddAssign for Color {
    fn add_assign(&mut self, other: Color) {
        macro_rules! add {
            ($col:expr, $other_col:expr) => {
                $col = if let Some(col) = $col.checked_add($other_col) {
                    col
                } else {
                    255
                }
            };
        }
        add!(self.r, other.r);
        add!(self.g, other.g);
        add!(self.b, other.b);
        add!(self.a, other.a);
    }
}

impl std::ops::SubAssign for Color {
    fn sub_assign(&mut self, rhs: Color) {
        self.r = self.r.saturating_sub(rhs.r);
        self.g = self.g.saturating_sub(rhs.g);
        self.b = self.b.saturating_sub(rhs.b);
        self.a = self.a.saturating_sub(rhs.a);
    }
}

impl std::ops::Add for Color {
    type Output = Self;

    #[inline(always)]
    fn add(self, rhs: Self) -> Self {
        Self {
            r: self.r.saturating_add(rhs.r),
            g: self.g.saturating_add(rhs.g),
            b: self.b.saturating_add(rhs.b),
            a: self.a.saturating_add(rhs.a),
        }
    }
}

impl From<egui::Color32> for Color {
    fn from(col: egui::Color32) -> Color {
        Color::new(col.r(), col.g(), col.b(), col.a())
    }
}

impl Into<egui::Color32> for Color {
    fn into(self) -> egui::Color32 {
        egui::Color32::from_rgb(self.r, self.g, self.b)
    }
}

#[rustfmt::skip]
impl Default for Color {
    fn default() -> Self {
        Color {  r: 0, g: 0, b: 0, a: 255 }
    }
}

#[rustfmt::skip]
#[repr(C)]
#[derive(PartialEq, Copy, Clone, serde::Deserialize, serde::Serialize, Default, Debug, bytemuck::Pod,bytemuck::Zeroable)]
pub struct TintColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl TintColor {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> TintColor {
        TintColor { r, g, b, a }
    }
}

impl std::ops::Mul for TintColor {
    type Output = Self;

    #[inline(always)]
    fn mul(self, rhs: Self) -> Self {
        Self {
            r: self.r * rhs.r,
            g: self.g * rhs.g,
            b: self.b * rhs.b,
            a: self.a * rhs.a,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Camera {
    pub pos: Vec2,
    pub zoom: f32,
    #[serde(skip)]
    pub on_ui: bool,
    #[serde(skip)]
    pub window: Vec2,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            pos: Vec2::new(0., 0.),
            zoom: 2000.,
            on_ui: false,
            window: Vec2::new(0., 0.),
        }
    }
}

impl Camera {
    pub fn aspect_ratio(&self) -> f32 {
        self.window.y / self.window.x
    }
}

/// Input-related fields.
#[derive(Default)]
pub struct InputStates {
    pub mouse: Vec2,
    pub mouse_prev: Vec2,
    pub mouse_prev_left: Vec2, // last mouse pos while left was down
    pub left_clicked: bool,
    pub left_pressed: bool,
    pub right_clicked: bool,
    pub right_pressed: bool,
    pub left_down: bool,
    pub right_down: bool,
    pub holding_mod: bool,
    pub holding_shift: bool,
    pub mouse_init: Option<Vec2>,
    pub scroll_delta: f32,
    pub global_bone: bool,

    // mouse was pressed on UI for the duration of it being down
    pub mouse_pressed_on_ui: bool,

    pub mod_q: Option<global_hotkey::hotkey::HotKey>,
    pub mod_w: Option<global_hotkey::hotkey::HotKey>,
    pub hotkey_manager: Option<global_hotkey::GlobalHotKeyManager>,

    // prevents mod_w from being registered every frame
    pub holding_mod_w: bool,
}

#[derive(Clone, Default, PartialEq)]
pub enum SettingsState {
    #[default]
    Ui,
    Editing,
    Rendering,
    Keyboard,
    Colors,
    Misc,
}

#[derive(Clone, Default, PartialEq, Debug, FromRepr)]
pub enum PolarId {
    #[default]
    DeleteBone,
    Exiting,
    DeleteAnim,
    DeleteFile,
    DeleteSelectedTextures,
    DeleteStyle,
    DeleteKeyframeLine,
    NewUpdate,
    OpenCrashlog,
    ImportedPsd,
    GoToSameNameBone,
    RemoveTab,
    OpenSameArmature,
}
enum_string!(PolarId);

#[derive(Clone, Default)]
pub struct ContextMenu {
    pub id: String,
    pub last_id: String,
    pub hide: bool,
    pub keep: bool,
    pub pos: Vec2,

    // mouse' position at the time this menu was opened
    pub last_mouse_pos: Vec2,
}

impl ContextMenu {
    pub fn show(&mut self, id: &String) {
        self.id = id.clone();
        self.hide = false;
    }

    pub fn close(&mut self) {
        self.hide = true;
        self.keep = false;
        self.id = "".to_string();
        self.pos = Vec2::new(-1., -1.);
    }

    pub fn is(&self, id: &String) -> bool {
        self.id == *id && !self.hide
    }
}

#[derive(Clone, Default)]
pub struct UiBar {
    pub pos: Vec2,
    pub scale: Vec2,
    pub expanded: bool,
    pub prev_expanded: bool,
}

#[derive(Clone, Default, PartialEq)]
pub enum Warnings {
    #[default]
    SameNameBones,
    BlockedStyles,
    BlockedTextures,
    SameZIndex,
    NoIkTarget,
    OnlyIk,
    UnboundBind,
    NoVertsInBind,
    OnlyPath,
    NoWeights,
    BoneOutOfFamily,
    EmptyStyles,
    UnusedTextures,
}

#[derive(Clone, Default, PartialEq)]
pub struct Warning {
    pub warn_type: Warnings,
    pub ids: Vec<usize>,
    pub value: f32,
    pub str_values: Vec<String>,
}

impl Warning {
    pub fn new(warn_type: Warnings, ids: Vec<usize>) -> Self {
        Self {
            warn_type,
            ids,
            value: 0.,
            str_values: vec![],
        }
    }

    pub fn valued(warn_type: Warnings, ids: Vec<usize>, value: f32) -> Self {
        Self {
            warn_type,
            ids,
            value,
            str_values: vec![],
        }
    }

    pub fn full(warn_type: Warnings, ids: Vec<usize>, value: f32, str_values: Vec<String>) -> Self {
        Self {
            warn_type,
            ids,
            value,
            str_values,
        }
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub enum ImportedFileType {
    #[default]
    None,
    Image,
    Other,
}
enum_string!(ImportedFileType);

#[derive(Clone, Default)]
pub struct Ui {
    pub startup: Startup,

    pub edit_bar: UiBar,
    pub anim_bar: UiBar,
    pub camera_bar: UiBar,
    pub render_bar: UiBar,

    pub bone_panel_rect: Option<egui::Rect>,
    pub armature_panel_rect: Option<egui::Rect>,
    pub keyframe_panel_rect: Option<egui::Rect>,
    pub top_panel_rect: Option<egui::Rect>,

    pub rename_id: String,
    // the initial value of what is being edited via input
    pub edit_value: Option<String>,
    pub last_rename_id: String,
    pub last_edit_value: Option<String>,

    // id to identify actions for polar (yes-no) dialog
    pub polar_id: PolarId,
    pub polar_content: String,

    pub headline: String,

    pub scale: f32,

    /// Ensures that auto-focused behaviour only runs once
    pub input_focused: bool,

    // context menu stuff

    // determines if context menu should close on next click
    pub context_menu: ContextMenu,

    pub settings_state: SettingsState,
    pub translucent_settings: bool,

    pub changing_key: String,

    pub hovering_tex: i32,
    pub hovering_set: i32,
    pub hovering_anim: i32,
    pub hovering_style_bone: i32,
    pub hovering_setting: Option<shared::SettingsState>,
    pub hovering_render_toggle: i32,
    pub hovering_startup_file: i32,
    pub hovering_armature: i32,
    pub hovering_scene_arm: i32,

    // used with renderer's is_hovering_bone to determine whether a
    // bone is being hovered on either the armature window, or renderer
    pub is_hovering_bone: bool,

    pub showing_samples: bool,

    pub selected_path: String,

    pub local_doc_url: String,

    pub mobile: bool,
    pub thumb_ui_tex: std::collections::HashMap<String, egui::TextureHandle>,

    pub bones_assigned_scroll: f32,
    pub dragging_element: String,
    pub dragging_id: u32,

    pub pending_textures: Vec<Texture>,
    pub done_pending: bool,
    pub init_pending_mouse: Vec2,
    pub is_dragging_pending: bool,
    pub never_donate: bool,
    pub atlas_image: Option<Vec2>,
    pub dragging_slice: usize,
    pub prev_pending_interp: Vec2,
    pub just_made_anim: bool,
    pub just_made_style: bool,

    // states
    pub exiting: bool,
    pub confirmed_exit: bool,
    pub forced_modal: bool,
    pub modal: bool,
    pub polar_modal: bool,
    pub settings_modal: bool,
    pub startup_window: bool,
    pub focus_style_dropdown: bool,
    pub donating_modal: bool,
    pub atlas_modal: bool,
    pub export_modal: bool,
    pub checking_update: bool,
    pub feedback_modal: bool,

    loc_strings: std::collections::HashMap<String, String>,
    default_loc_strings: std::collections::HashMap<String, String>,
    pub cursor_icon: egui::CursorIcon,
    pub last_pressed: Option<egui::Key>,

    pub recent_file_paths: Vec<PathBuf>,

    pub file_paths: Arc<Mutex<Vec<PathBuf>>>,

    // used to delay file processing.
    pub file_elapsed: Option<Instant>,

    pub file_type: Arc<Mutex<ImportedFileType>>,

    pub saving: Arc<Mutex<Saving>>,
    pub save_finished: Arc<Mutex<bool>>,
    pub export_finished: Arc<Mutex<bool>>,
    pub can_quit: bool,
    pub warnings: Vec<Warning>,
    pub warnings_open: bool,
    pub changed_window_name: bool,

    // export options
    pub sprite_size: Vec2,
    pub sprites_per_row: i32,
    pub spritesheet_elapsed: Option<Instant>,
    pub rendered_spritesheets: Vec<Vec<RenderedFrame>>,
    pub exporting_anims: Vec<bool>,
    pub export_only_keyframes: bool,
    pub image_sequences: bool,
    pub exporting_video_type: ExportVideoType,
    pub exporting_video_encoder: ExportVideoEncoder,
    pub use_system_ffmpeg: bool,
    pub video_clear_bg: Color,
    pub anim_cycles: i32,
    pub mapped_frames: Arc<Mutex<usize>>,
    pub export_global_bounds: bool,
    pub scene_res_quality: f32,

    // used for the UpdateConfig event
    pub updated_config: Config,

    pub anim_element_labels: Vec<AnimElementLabel>,

    pub tracing: bool,
    pub tracing_gap: f32,
    pub tracing_padding: f32,

    pub pointer_on_timeline: bool,
    pub ik_img: Option<egui::TextureHandle>,
    pub lock_img: Option<egui::TextureHandle>,
    pub unlock_img: Option<egui::TextureHandle>,
    pub transition_img: Option<egui::TextureHandle>,
    pub keyframe_img: Option<egui::TextureHandle>,
    pub use_fallback: bool,
    pub language: String,
    pub lang_import_modal: bool,
    pub lang_input: String,
    pub flash_armature_timer: Option<Instant>,
    pub prev_selected_bone_id: i32,
    pub edited_dragging: bool,
    pub started_edit_dragging: bool,
    pub drag_modifier: f32,

    // used to prevent created bones from being auto-selected.
    // when trying out skf for the first time, new users might feel
    // overwhelemd with the bone panel if it opened unprompted
    pub selected_bone_first_time: bool,

    // last selected element (bone, anim, keyframe, etc).
    // element-dependent actions (copying/pasting, deleting, etc)
    // use this to determien which element to target
    pub last_selected: String,

    pub export_style_id: usize,
    pub export_style_path: Arc<Mutex<PathBuf>>,

    // Keyframe editor stuff
    pub hovering_diamond: bool,
    pub hovering_frame: i32,
    pub timeline_zoom: f32,
    pub lines_x: Vec<f32>,
    pub timeline_offset: Vec2,
    pub dragged_keyframe: Keyframe,
    pub icon_images: Vec<egui::TextureHandle>,
    pub deleting_line_bone_id: i32,
    pub deleting_line_element: AnimElement,
    pub selected_keyframes: Vec<Keyframe>,
    pub flash_warn_timer: Option<Instant>,

    pub first_startup: bool,

    pub is_unsaved: bool,

    // prevents keyframe editor from registering clicks while editing tint
    pub bone_panel_popup_open: bool,

    // Adjust Speed mode for keyframe editor
    pub adjusting_anim_speed: f32,
    pub anim_speed_width: f32,

    pub pointer_on_armature: bool,
    pub hovering_on_resizer: bool,

    pub anim_transitions: bool,
    pub sel_tab: usize,
}

#[derive(serde::Deserialize, serde::Serialize, Default, PartialEq, Eq, Debug, Clone)]
pub enum ExportVideoType {
    #[default]
    None,
    Mp4,
    Gif,
}
enum_string!(ExportVideoType);

#[derive(serde::Deserialize, serde::Serialize, Default, PartialEq, Eq, Debug, Clone)]
pub enum ExportVideoEncoder {
    #[default]
    Libx264,
    AV1,
}
enum_string!(ExportVideoEncoder);

impl Ui {
    pub fn is_animating(&self, edit_mode: &EditMode, selections: &SelectionState) -> bool {
        edit_mode.anim_open && selections.anim != usize::MAX
    }

    pub fn context_id_parsed(&self) -> Vec<&str> {
        let split: Vec<&str> = self.context_menu.id.split('_').collect();
        split
    }

    /// Localization
    /// Extracts the specified text from the current language.
    /// ex: `settings_modal.user_interface.general` -> "General"
    ///
    /// All localized text *must* be from this method, as edge cases and fallbacks must be handled as well.
    pub fn loc(&self, str: &str) -> String {
        // get token from current lang
        let result = self.loc_strings.get(str);
        if let Some(string) = result {
            return string.to_string();
        }

        // get token from default lang, if current lang failed and fallback is enabled
        if self.use_fallback {
            let result = self.default_loc_strings.get(str);
            if let Some(string) = result {
                return string.to_string();
            }
        }

        // return token itself, so localizers know what's missing
        str.to_string()
    }
    pub fn init_empty_loc(&mut self) {
        self.loc_strings.insert("".to_string(), "".to_string());
    }

    pub fn init_lang(&mut self, bytes: &[u8], str: &str) -> String {
        let serialize = if bytes.len() != 0 {
            serde_json::from_slice(bytes)
        } else {
            serde_json::from_str(str)
        };

        match serialize {
            Ok(json) => {
                let loc_strings = &mut self.loc_strings;
                *loc_strings = std::collections::HashMap::default();
                utils::flatten_json(&json, "".to_string(), loc_strings, "".to_string());
                self.loc_strings.insert("".to_string(), "".to_string());
            }
            Err(e) => {
                return e.to_string();
            }
        }

        "".to_string()
    }

    pub fn init_default_lang(&mut self, lang_json: serde_json::Value) {
        let loc_strings = &mut self.default_loc_strings;
        utils::flatten_json(&lang_json, "".to_string(), loc_strings, "".to_string());
        self.default_loc_strings
            .insert("".to_string(), "".to_string());
    }

    pub fn add_to_recent_paths(&mut self, to_add: &PathBuf) {
        #[cfg(target_arch = "wasm32")]
        return;

        let paths = &mut self.recent_file_paths;

        let filename = to_add.file_name().unwrap().to_str().unwrap();
        if filename.chars().next().unwrap() == '_' {
            return;
        }

        if !paths.contains(&to_add) {
            paths.push(to_add.clone());
        } else {
            let idx = &paths.iter().position(|p| p == to_add).unwrap();
            paths.remove(*idx);
            let len = paths.len();
            let fp = to_add.clone();

            // check for autosave, and move it to first in the recent list
            let autosave = "autosave".to_string();
            let as_idx = paths
                .iter()
                .position(|p| p.to_str().unwrap().contains(&autosave));
            if let Some(as_idx) = as_idx {
                let autosave_path = paths[as_idx].clone();
                paths.remove(as_idx);
                paths.insert(0, autosave_path);

                // move opened file to 2nd in list (below autosave)
                paths.insert(1.min(len), fp)
            } else {
                // move opened file to 1st in list (no autosave)
                paths.insert(0.min(len), fp)
            }
        }

        utils::save_recent_paths(paths.to_vec());
    }
}

#[derive(serde::Deserialize, serde::Serialize, Default, PartialEq, Eq, Debug, Clone)]
pub enum UiLayout {
    #[default]
    Split,
    Right,
    Left,
}

enum_string!(UiLayout);

#[derive(Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct Config {
    pub ui_scale: f32,
    pub gridline_gap: i32,
    pub skip_startup: bool,
    pub autosave_frequency: i32,
    pub exact_bone_select: bool,
    pub gridline_front: bool,
    pub keep_tex_str: bool,
    pub edit_while_playing: bool,
    pub layout: UiLayout,
    pub ignore_donate: bool,
    pub pixel_magnification: i32,
    pub center_point_radius: f32,
    pub transform_rot_radius: f32,
    pub transform_scale_radius: f32,
    pub rot_snap_step: f32,
    pub bone_translucency: f32,
    pub allow_same_name: bool,
    pub no_single_tabs: bool,
    pub global_camera: bool,

    #[serde(skip)]
    pub colors: ColorConfig,
    #[serde(skip)]
    pub keys: KeyboardConfig,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct ColorConfig {
    pub main: Color,
    pub light_accent: Color,
    pub dark_accent: Color,
    pub text: Color,
    pub frameline: Color,
    pub gradient: Color,
    pub background: Color,
    pub gridline: Color,
    pub center_point: Color,
    pub inactive_center_point: Color,
    pub link: Color,
    pub warning_text: Color,
    pub inverse_kinematics: Color,
    pub meshdef: Color,
    pub texture: Color,
    pub ik_target: Color,
    pub transform_rings: Color,
    pub mesh_base: Color,
    pub bound_vert: Color,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ui_scale: default_one(),
            colors: ColorConfig::default(),
            keys: KeyboardConfig::default(),
            gridline_gap: gridline_default(),
            skip_startup: false,
            autosave_frequency: 5,
            exact_bone_select: false,
            gridline_front: false,
            keep_tex_str: false,
            layout: UiLayout::Split,
            edit_while_playing: false,
            ignore_donate: false,
            pixel_magnification: 1,
            center_point_radius: 0.015,
            transform_rot_radius: 0.08,
            transform_scale_radius: 0.16,
            rot_snap_step: 22.5,
            bone_translucency: 0.25,
            allow_same_name: false,
            no_single_tabs: false,
            global_camera: false,
        }
    }
}

impl Default for ColorConfig {
    fn default() -> Self {
        ColorConfig {
            main: Color::new(32, 25, 46, 255),
            light_accent: Color::new(65, 46, 105, 255),
            dark_accent: Color::new(44, 36, 64, 255),
            text: Color::new(180, 180, 180, 255),
            frameline: Color::new(80, 60, 130, 255),
            gradient: Color::new(28, 20, 42, 255),
            background: Color::new(50, 50, 50, 255),
            gridline: Color::new(128, 128, 128, 255),
            center_point: Color::new(0, 255, 0, 175),
            inactive_center_point: Color::new(0, 255, 0, 50),
            link: Color::new(193, 165, 221, 255),
            warning_text: Color::new(214, 168, 0, 0),
            meshdef: Color::new(0, 125, 20, 255),
            texture: Color::new(200, 200, 200, 255),
            inverse_kinematics: Color::new(188, 188, 0, 255),
            ik_target: Color::new(90, 90, 150, 255),
            transform_rings: Color::new(173, 123, 255, 255),
            mesh_base: Color::new(0, 255, 0, 255),
            bound_vert: Color::new(184, 110, 251, 255),
        }
    }
}

#[derive(serde::Deserialize, serde::Serialize, Clone)]
#[serde(default)]
pub struct KeyboardConfig {
    pub next_anim_frame: egui::KeyboardShortcut,
    pub prev_anim_frame: egui::KeyboardShortcut,
    pub next_keyframe: egui::KeyboardShortcut,
    pub prev_keyframe: egui::KeyboardShortcut,
    pub zoom_in_camera: egui::KeyboardShortcut,
    pub zoom_out_camera: egui::KeyboardShortcut,
    pub undo: egui::KeyboardShortcut,
    pub redo: egui::KeyboardShortcut,
    pub save: egui::KeyboardShortcut,
    pub save_as: egui::KeyboardShortcut,
    pub export: egui::KeyboardShortcut,
    pub open: egui::KeyboardShortcut,
    pub cancel: egui::KeyboardShortcut,
    pub delete: egui::KeyboardShortcut,
    pub polar_yes: egui::KeyboardShortcut,
    pub copy: egui::KeyboardShortcut,
    pub paste: egui::KeyboardShortcut,
    pub transform_move: egui::KeyboardShortcut,
    pub transform_rotate: egui::KeyboardShortcut,
    pub transform_scale: egui::KeyboardShortcut,
    pub toggle_animation: egui::KeyboardShortcut,
    pub edit_modifier: egui::KeyboardShortcut,
    pub toggle_edit_pivot: egui::KeyboardShortcut,
    pub edit_snap: egui::KeyboardShortcut,
    pub timeline_zoom_mode: egui::KeyboardShortcut,
    pub play_animation: egui::KeyboardShortcut,
    pub next_bone: egui::KeyboardShortcut,
    pub prev_bone: egui::KeyboardShortcut,
    pub toggle_bone_fold: egui::KeyboardShortcut,
    pub toggle_edit_vertices: egui::KeyboardShortcut,
    pub switch_armature_mode: egui::KeyboardShortcut,
}

pub trait Display {
    fn display(self) -> String;
}

impl Display for egui::KeyboardShortcut {
    /// Return this shortcut as a presentable string.
    fn display(self) -> String {
        let mut str: Vec<String> = self
            .format(&egui::ModifierNames::SYMBOLS, cfg!(target_os = "macos"))
            .chars()
            .map(|c| c.to_string())
            .collect();

        // replace mod sybols with names for now, since egui default font doesn't have them
        for key in &mut str {
            *key = key.replace("⌥", "Option ");
            *key = key.replace("⌘", "⌘ ");
            *key = key.replace("⌃", "Ctrl ");
            *key = key.replace("⇧", "Shift ");
        }

        // ignore key if it's F30 (designated 'nothing' key)
        if str.len() == 4 && str[1] == "F" && str[2] == "3" && str[3] == "0" {
            return str[0].clone();
        }

        str.join("")
    }
}

impl Display for egui::Key {
    fn display(self) -> String {
        match self {
            egui::Key::F31 => "M1",
            egui::Key::F32 => "M2",
            egui::Key::F33 => "M3",
            egui::Key::F34 => "M4",
            egui::Key::F35 => "M5",
            _ => self.symbol_or_name(),
        }
        .to_string()
    }
}

macro_rules! regular_key {
    ($key:expr) => {
        egui::KeyboardShortcut::new(egui::Modifiers::NONE, $key)
    };
}

macro_rules! shortcut_key {
    ($mod:expr, $key:expr) => {
        egui::KeyboardShortcut::new($mod, $key)
    };
}

impl Default for KeyboardConfig {
    #[rustfmt::skip]
    fn default() -> Self {
        KeyboardConfig {
            next_anim_frame:      regular_key!(egui::Key::F),
            prev_anim_frame:      regular_key!(egui::Key::D),
            next_keyframe:        shortcut_key!(egui::Modifiers::SHIFT, egui::Key::F),
            prev_keyframe:        shortcut_key!(egui::Modifiers::SHIFT, egui::Key::D),
            zoom_in_camera:       regular_key!(egui::Key::Equals),
            zoom_out_camera:      regular_key!(egui::Key::Minus),
            cancel:               regular_key!(egui::Key::Escape),
            delete:               regular_key!(egui::Key::Backspace),
            polar_yes:            regular_key!(egui::Key::Space),
            undo:                 shortcut_key!(egui::Modifiers::COMMAND, egui::Key::Z),
            redo:                 shortcut_key!(egui::Modifiers::COMMAND, egui::Key::Y),
            save:                 shortcut_key!(egui::Modifiers::COMMAND, egui::Key::S),
            save_as:              shortcut_key!(egui::Modifiers::SHIFT, egui::Key::S),
            export:               shortcut_key!(egui::Modifiers::COMMAND, egui::Key::E),
            open:                 shortcut_key!(egui::Modifiers::COMMAND, egui::Key::O),
            copy:                 shortcut_key!(egui::Modifiers::COMMAND, egui::Key::C),
            paste:                shortcut_key!(egui::Modifiers::COMMAND, egui::Key::V),
            timeline_zoom_mode:   shortcut_key!(egui::Modifiers::COMMAND, egui::Key::F30),
            transform_move:       regular_key!(egui::Key::Q),
            transform_rotate:     regular_key!(egui::Key::W),
            transform_scale:      regular_key!(egui::Key::E),
            toggle_animation:     regular_key!(egui::Key::A),
            edit_modifier:        shortcut_key!(egui::Modifiers::SHIFT, egui::Key::F30),
            edit_snap:            shortcut_key!(egui::Modifiers::COMMAND, egui::Key::F30),
            toggle_edit_pivot:    regular_key!(egui::Key::R),
            play_animation:       regular_key!(egui::Key::Space),
            next_bone:            regular_key!(egui::Key::Z),
            prev_bone:            regular_key!(egui::Key::X),
            toggle_bone_fold:     regular_key!(egui::Key::C),
            toggle_edit_vertices: regular_key!(egui::Key::V),
            switch_armature_mode: shortcut_key!(egui::Modifiers::COMMAND, egui::Key::F30),
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, PartialEq, Debug)]
pub enum JointEffector {
    #[default]
    None,
    Start,
    Middle,
    End,
}
enum_string!(JointEffector);

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Default, PartialEq, Debug, EnumString,
)]
pub enum JointConstraint {
    #[default]
    None,
    Clockwise,
    CounterClockwise,
    Skip,
}

enum_string!(JointConstraint);

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Visuals {
    pub tex: String,
    #[serde(default = "default_tint")]
    pub tint: TintColor,
    pub zindex: i32,
    pub pivot_pos: Vec2,
    pub pivot_rot: f32,
    #[serde(default = "default_scale")]
    pub pivot_scale: Vec2,

    // mesh data
    #[serde(default, skip_serializing_if = "are_verts_empty")]
    pub vertices: Vec<Vertex>,
    #[serde(default, skip_serializing_if = "are_indices_empty")]
    pub indices: Vec<u32>,
    #[serde(default, skip_serializing_if = "are_weights_empty")]
    pub binds: Vec<BoneBind>,

    #[serde(skip_deserializing)]
    pub init_tex: String,
    #[serde(skip_deserializing)]
    pub init_tint: TintColor,
    #[serde(skip_deserializing)]
    pub init_zindex: i32,
}

// time (seconds) until physics stops processing after any edit.
// todo: change this from a constant (preferrably user setting)
pub const PHYSICS_CUTOFF: f32 = 3.;

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Physics {
    #[serde(skip_serializing_if = "is_vec2_max")]
    pub global_pos: Vec2,
    #[serde(skip_serializing_if = "is_max")]
    pub global_rot: f32,
    #[serde(skip_serializing_if = "is_vec2_max")]
    pub global_scale: Vec2,

    #[serde(skip_serializing_if = "is_max")]
    pub pos_damping: f32,
    #[serde(skip_serializing_if = "is_max")]
    pub scale_damping: f32,
    #[serde(skip_serializing_if = "is_max")]
    pub rot_damping: f32,

    #[serde(skip_serializing_if = "is_max")]
    pub pos_ratio: f32,
    #[serde(skip_serializing_if = "is_max")]
    pub scale_ratio: f32,

    #[serde(skip_serializing_if = "is_max")]
    pub global_orbit: f32,
    #[serde(skip_serializing_if = "is_max")]
    pub global_orbit_diff: f32,
    #[serde(skip_serializing_if = "is_max")]
    pub global_orbit_vel: f32,

    #[serde(skip_serializing_if = "is_max")]
    pub sway: f32,
    #[serde(skip_serializing_if = "is_max")]
    pub rot_bounce: f32,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Bone {
    pub id: i32,
    pub name: String,
    pub parent_id: i32,
    #[serde(skip)]
    pub tex: String,
    #[serde(skip)]
    pub tint: TintColor,
    #[serde(skip)]
    pub pivot_pos: Vec2,
    #[serde(skip)]
    pub pivot_rot: f32,
    #[serde(default = "default_scale", skip)]
    pub pivot_scale: Vec2,
    #[serde(skip)]
    pub zindex: i32,
    pub pos: Vec2,
    pub scale: Vec2,
    pub rot: f32,
    #[serde(skip_serializing_if = "is_false")]
    pub hidden: bool,

    #[serde(skip)]
    pub ik_constraint: JointConstraint,
    #[serde(skip)]
    pub ik_mode: InverseKinematicsMode,
    #[serde(default = "default_neg_one", skip)]
    pub ik_target_id: i32,
    #[serde(skip)]
    pub ik_bone_ids: Vec<i32>,
    #[serde(skip)]
    pub ik_mimic_target: bool,

    #[serde(skip)]
    pub phys_global_pos: Vec2,
    #[serde(skip)]
    pub phys_pos_damping: f32,
    #[serde(skip)]
    pub phys_pos_ratio: f32,

    #[serde(skip)]
    pub phys_global_rot: f32,
    #[serde(skip)]
    pub phys_global_orbit: f32,
    #[serde(skip)]
    pub phys_global_orbit_diff: f32,
    #[serde(skip)]
    pub phys_global_orbit_vel: f32,
    #[serde(skip)]
    pub phys_rot_damping: f32,
    #[serde(skip)]
    pub phys_sway: f32,
    #[serde(skip)]
    pub phys_rot_bounce: f32,

    #[serde(skip)]
    pub phys_global_scale: Vec2,
    #[serde(skip)]
    pub phys_scale_damping: f32,
    #[serde(skip)]
    pub phys_scale_ratio: f32,

    // todo:
    // these should be private, but that upsets
    // default constructor for some reason
    #[serde(skip_deserializing)]
    pub init_pos: Vec2,
    #[serde(skip_deserializing)]
    pub init_rot: f32,
    #[serde(skip_deserializing)]
    pub init_scale: Vec2,
    #[serde(skip_serializing_if = "is_false", skip_deserializing)]
    pub init_hidden: bool,

    #[serde(default = "default_neg_one")]
    pub ik_family_id: i32,
    pub ik_family_name: String,
    #[serde(default = "default_neg_one")]
    pub physics_id: i32,
    #[serde(default = "default_neg_one")]
    pub visuals_id: i32,

    #[serde(skip)]
    pub vertices: Vec<Vertex>,
    #[serde(skip)]
    pub verts_edited: bool,
    #[serde(skip)]
    pub indices: Vec<u32>,
    #[serde(skip)]
    pub binds: Vec<BoneBind>,

    #[serde(skip)]
    pub folded: bool,
    #[serde(skip)]
    pub ik_folded: bool,
    #[serde(skip)]
    pub meshdef_folded: bool,
    #[serde(skip)]
    pub effects_folded: bool,
    #[serde(skip)]
    pub phys_folded: bool,
    #[serde(skip)]
    pub world_verts: Vec<Vertex>,
    #[serde(skip)]
    pub ik_disabled: bool,
    #[serde(skip)]
    pub locked: bool,
    #[serde(skip)]
    pub group_color: Color,
    #[serde(skip)]
    pub blacklist: Vec<u32>,
    #[serde(skip)]
    pub anim_folded: bool,
}

pub trait AnimListElement {
    fn id(&self) -> i32;
    fn name(&self) -> &String;
    fn anim_folded(&self) -> bool;
    fn is_bone() -> bool;
}

impl AnimListElement for Bone {
    fn id(&self) -> i32 {
        self.id
    }

    fn name(&self) -> &String {
        &self.name
    }

    fn anim_folded(&self) -> bool {
        self.anim_folded
    }

    fn is_bone() -> bool {
        true
    }
}

impl Bone {
    pub fn set_editing_vertices(&mut self, toggle: bool) {
        self.verts_edited = toggle;
        if toggle {
            self.pivot_pos = Vec2::default();
            self.pivot_rot = 0.;
            self.pivot_scale = Vec2::new(1., 1.);
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct BoneBind {
    #[serde(default = "default_neg_one")]
    pub bone_id: i32,
    pub is_path: bool,
    pub verts: Vec<BoneBindVert>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct BoneBindVert {
    pub id: i32,
    pub weight: f32,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
pub struct EditorStyle {
    pub active: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
pub struct RenderOptions {
    #[serde(default = "default_true")]
    pub textures: bool,
    #[serde(default = "default_true")]
    pub points: bool,
    #[serde(default = "default_true")]
    pub kites: bool,
    pub meshes: bool,
    pub rects: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            textures: true,
            points: true,
            kites: true,
            meshes: false,
            rects: false,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
pub struct EditorOptions {
    pub camera: Camera,
    #[serde(default = "default_armature_split")]
    pub armature_split: f32,
    #[serde(default = "default_render_options")]
    pub render_options: RenderOptions,
    pub bones: Vec<EditorBone>,
    pub styles: Vec<EditorStyle>,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
pub struct EditorBone {
    pub folded: bool,
    pub ik_folded: bool,
    pub meshdef_folded: bool,
    pub effects_folded: bool,
    pub ik_disabled: bool,
    pub locked: bool,
    pub blacklist: Vec<u32>,
    #[serde(default = "default_0_alpha")]
    pub group_color: Color,
    pub anim_folded: bool,
}

#[derive(
    serde::Serialize,
    serde::Deserialize,
    Copy,
    Clone,
    Default,
    PartialEq,
    Debug,
    EnumString,
    FromRepr,
)]
#[repr(i32)]
pub enum InverseKinematicsMode {
    #[default]
    FABRIK,
    Arc,
    Skip,
}
enum_string!(InverseKinematicsMode);

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Armature {
    pub bones: Vec<Bone>,
    #[serde(default, skip_serializing_if = "are_anims_empty")]
    pub animations: Vec<Animation>,
    pub styles: Vec<Style>,

    #[serde(skip)]
    pub tex_data: Vec<TextureData>,
    #[serde(skip)]
    pub animated_bones: Option<Vec<Bone>>,

    // tab-related stuff, kept here to make access easier
    #[serde(skip)]
    pub path: Option<PathBuf>,
    #[serde(skip)]
    pub tab_opacity: f32,
    #[serde(skip)]
    pub tab_pos: Vec2,
    #[serde(skip)]
    pub render_options: RenderOptions,
}

impl Armature {
    pub fn find_bone_mut(&mut self, id: i32) -> Option<&mut Bone> {
        self.bones.iter_mut().find(|b| b.id == id)
    }

    pub fn set_bone_tex(
        &mut self,
        bone_id: i32,
        new_tex_str: String,
        selected_anim: usize,
        selected_frame: i32,
    ) {
        if selected_anim == usize::MAX || selected_frame == -1 {
            let bone_mut = self.bones.iter_mut().find(|b| b.id == bone_id).unwrap();

            // set default pivot fields if bone was previously untextured
            if bone_mut.tex == "" {
                bone_mut.pivot_scale = Vec2::new(1., 1.);
                bone_mut.tint = default_tint();
            }

            bone_mut.tex = new_tex_str;
            let new_tex = self.tex_of(bone_id);
            if new_tex == None {
                return;
            }
            let new_size = new_tex.unwrap().size;

            let bone = self.bones.iter().find(|b| b.id == bone_id).unwrap().clone();
            if !bone.verts_edited {
                let bone_mut = self.bones.iter_mut().find(|b| b.id == bone_id).unwrap();
                (bone_mut.vertices, bone_mut.indices) = renderer::create_tex_rect(&new_size);
            }
        } else {
            let tx = AnimElement::Texture;
            let bone = self.bones.iter().find(|b| b.id == bone_id).unwrap();

            // record texture change in animation
            let anim = &mut self.animations[selected_anim];
            let kf = anim
                .check_if_in_keyframe(bone_id, selected_frame, tx.clone())
                .1;
            anim.keyframes[kf].value_str = new_tex_str;

            // add 0th keyframe if that wasn't the selected frame
            if selected_frame != 0 {
                let (existed, frame) = anim.check_if_in_keyframe(bone_id, 0, tx.clone());
                if !existed {
                    anim.keyframes[frame].value_str = bone.tex.clone();
                }
            }
        }
    }

    pub fn new_bone(&mut self, target_id: i32) -> (Bone, usize) {
        let mut parent_id = -1;
        if self.bones.iter().find(|b| b.id == target_id) != None {
            parent_id = self
                .bones
                .iter()
                .find(|b| b.id == target_id)
                .unwrap()
                .parent_id;
        }
        let ids = self.bones.iter().map(|a| a.id).collect();

        // set highest zindex so far
        let mut highest_zindex = 0;
        for bone in &self.bones {
            highest_zindex = highest_zindex.max(bone.zindex);
        }

        let mut name = "New Bone".to_string();
        while self.bones.iter().find(|b| b.name == name) != None {
            name += "-";
        }
        let new_bone = Bone {
            name,
            parent_id,
            id: generate_id(ids),
            scale: Vec2 { x: 1., y: 1. },
            zindex: highest_zindex + 1,
            ik_constraint: JointConstraint::None,
            ik_mode: InverseKinematicsMode::FABRIK,
            ik_target_id: -1,
            ik_family_id: -1,
            tint: default_tint(),
            group_color: Color::new(0, 0, 0, 0),
            pivot_scale: Vec2::new(1., 1.),
            ..Default::default()
        };
        if target_id == -1 {
            self.bones.push(new_bone.clone());
        } else {
            // add new bone below targeted one, keeping in mind its children
            for i in 0..self.bones.len() {
                if self.bones[i].id != target_id {
                    continue;
                }

                let mut children = vec![];
                crate::armature_window::get_all_children(
                    &self.bones,
                    &mut children,
                    &self.bones[i],
                );
                let idx = i + children.len() + 1;
                self.bones.insert(idx, new_bone.clone());
                return (new_bone, idx);
            }
        }
        (new_bone, self.bones.len() - 1)
    }

    pub fn animate_bones(&mut self, anim_idx: usize, anim_frame: i32, anim_open: bool) {
        // start a fresh copy of bones, to prevent lingering from previous animations
        self.animated_bones = None;

        if self.is_any_anim_playing() {
            // runtime: playing animations (single & simultaneous)
            for a in 0..self.animations.len() {
                let anim = &mut self.animations[a];
                if !anim.is_playing() {
                    continue;
                }
                let frame = anim.get_frame();
                anim.check_reset_elapsed();
                self.animated_bones = Some(self.get_animated_bones(a, frame));
            }
        } else if anim_open && anim_idx != usize::MAX && anim_frame != -1 {
            // display the selected animation's frame
            self.animated_bones = Some(self.get_animated_bones(anim_idx, anim_frame));
        }
    }

    pub fn get_animated_bones(&self, anim_idx: usize, anim_frame: i32) -> Vec<Bone> {
        let mut bones = self.bones.clone();

        if self.animations.get(anim_idx) == None {
            return bones;
        }

        // ignore if this animation has no keyframes
        let kf_len = self.animations[anim_idx].keyframes.len();
        if kf_len == 0 {
            return bones;
        }

        let kfs = &self.animations[anim_idx].keyframes;

        for b in &mut bones {
            macro_rules! prev_frame {
                ($element:expr, $default:expr) => {{
                    let prev = utils::get_prev_frame(anim_frame, kfs, b.id, &$element);
                    if prev != usize::MAX {
                        kfs[prev].value
                    } else {
                        $default
                    }
                }};
            }

            macro_rules! prev_str {
                ($element:expr, $default:expr) => {{
                    let prev = utils::get_prev_frame(anim_frame, kfs, b.id, &$element);
                    if prev != usize::MAX {
                        kfs[prev].value_str.clone()
                    } else {
                        $default
                    }
                }};
            }

            // iterable anim interps
            let anim = &self.animations[anim_idx];
            type AE = AnimElement;
            #[rustfmt::skip]
            {
                b.pos.x   = anim.interpolate_keyframes(b.id, AE::PositionX, b.pos.x,   anim_frame);
                b.pos.y   = anim.interpolate_keyframes(b.id, AE::PositionY, b.pos.y,   anim_frame);
                b.rot     = anim.interpolate_keyframes(b.id, AE::Rotation,  b.rot,     anim_frame);
                b.scale.x = anim.interpolate_keyframes(b.id, AE::ScaleX,    b.scale.x, anim_frame);
                b.scale.y = anim.interpolate_keyframes(b.id, AE::ScaleY,    b.scale.y, anim_frame);
                b.tint.r  = anim.interpolate_keyframes(b.id, AE::TintR,     b.tint.r,  anim_frame);
                b.tint.g  = anim.interpolate_keyframes(b.id, AE::TintG,     b.tint.g,  anim_frame);
                b.tint.b  = anim.interpolate_keyframes(b.id, AE::TintB,     b.tint.b,  anim_frame);
                b.tint.a  = anim.interpolate_keyframes(b.id, AE::TintA,     b.tint.a,  anim_frame);

                b.zindex          = prev_frame!(AE::Zindex,      b.zindex as f32) as i32;
                b.hidden          = prev_frame!(AE::Hidden,      bool_as_f32(b.hidden)) != 0.;
                b.ik_mimic_target = prev_frame!(AE::MimicTarget, bool_as_f32(b.ik_mimic_target)) != 0.;

                b.tex = prev_str!(AE::Texture, b.tex.clone());
            };

            macro_rules! prev_enum {
                ($field:expr, $anim_element:expr, $enum:ident) => {
                    let kfs = &self.animations[anim_idx].keyframes;
                    let prev_frame = utils::get_prev_frame(anim_frame, kfs, b.id, &$anim_element);
                    if prev_frame != usize::MAX {
                        $field = $enum::from_str(&kfs[prev_frame].value_str).unwrap();
                    }
                };
            }

            prev_enum!(b.ik_constraint, AnimElement::IkConstraint, JointConstraint);
            prev_enum!(b.ik_mode, AnimElement::IkMode, InverseKinematicsMode);
        }

        bones
    }

    pub fn get_all_parents(&self, is_anim: bool, bone_id: i32) -> Vec<Bone> {
        let bones = if is_anim {
            &self.bones
        } else {
            self.try_anim_bones()
        }
        .clone();

        let bone = bones.iter().find(|b| b.id == bone_id).unwrap().clone();

        // add own bone temporarily
        let mut parents: Vec<Bone> = vec![bone];

        while parents.last().unwrap().parent_id != -1 {
            let id = parents.last().unwrap().parent_id;
            let parent = bones.iter().find(|b| b.id == id);
            parents.push(parent.unwrap().clone());
        }

        // remove own bone from list
        parents.remove(0);

        parents
    }

    pub fn offset_pos_by_parent(&mut self, old_parents: Vec<Bone>, bone_id: i32) {
        for parent in old_parents {
            self.find_bone_mut(bone_id).unwrap().pos += utils::rotate(&parent.pos, parent.rot);
            self.find_bone_mut(bone_id).unwrap().pos *= parent.scale;
        }

        if self.find_bone_mut(bone_id).unwrap().parent_id == -1 {
            return;
        }

        let new_parents = self.get_all_parents(false, bone_id);
        for parent in new_parents {
            self.find_bone_mut(bone_id).unwrap().pos -= utils::rotate(&parent.pos, parent.rot);
            self.find_bone_mut(bone_id).unwrap().pos /= parent.scale;
        }
    }

    pub fn new_animation(&mut self) {
        let ids = self.animations.iter().map(|a| a.id).collect();
        self.animations.push(Animation {
            name: "".to_string(),
            id: generate_id(ids),
            keyframes: vec![],
            fps: 60,
            ..Default::default()
        });
    }

    pub fn tex_of(&self, bone_id: i32) -> Option<&Texture> {
        let bone = self.bones.iter().find(|bone| bone.id == bone_id);
        if bone == None {
            return None;
        }
        for style in &self.styles {
            if !style.active {
                continue;
            }
            if let Some(tex) = style.textures.iter().find(|t| t.name == bone.unwrap().tex) {
                return Some(tex);
            }
        }
        None
    }

    pub fn anim_tex_of(&self, bone_id: i32) -> Option<&Texture> {
        let bone = self.try_anim_bones().iter().find(|bone| bone.id == bone_id);
        if bone == None {
            return None;
        }
        for style in &self.styles {
            if !style.active {
                continue;
            }
            if let Some(tex) = style.textures.iter().find(|t| t.name == bone.unwrap().tex) {
                return Some(tex);
            }
        }
        None
    }

    pub fn bone_eff(&self, bone_id: i32) -> JointEffector {
        let bone = self.bones.iter().find(|bone| bone.id == bone_id).unwrap();
        let ik_id = bone.ik_family_id;
        if ik_id == -1 {
            return JointEffector::None;
        }

        let family: Vec<&Bone> = self
            .bones
            .iter()
            .filter(|bone| bone.ik_family_id == ik_id)
            .collect();

        let mut count = 0;
        for other_bone in &self.bones {
            if other_bone.ik_family_id != ik_id {
                continue;
            }

            if other_bone.id != bone.id {
                count += 1;
                continue;
            }

            return if count == 0 {
                JointEffector::Start
            } else if count == family.len() - 1 {
                JointEffector::End
            } else {
                JointEffector::Middle
            };
        }

        JointEffector::None
    }

    pub fn is_bone_folded(&self, bone_id: i32) -> bool {
        let mut nb = self.bones.iter().find(|b| b.id == bone_id).unwrap();
        while nb.parent_id != -1 {
            let id = nb.parent_id;
            nb = self.bones.iter().find(|bo| bo.id == id).unwrap();
            if nb.folded {
                return true;
            }
        }

        false
    }

    pub fn tex_data(&self, tex: &Texture) -> Option<&TextureData> {
        self.tex_data.iter().find(|d| d.id == tex.data_id)
    }

    pub fn tex_data_mut(&mut self, tex: &Texture) -> Option<&mut TextureData> {
        self.tex_data.iter_mut().find(|d| d.id == tex.data_id)
    }

    pub fn sel_style(&self, selections: &SelectionState) -> Option<&Style> {
        self.styles.iter().find(|s| s.id == selections.style_id)
    }

    pub fn sel_style_mut(&mut self, selections: &SelectionState) -> Option<&mut Style> {
        self.styles.iter_mut().find(|s| s.id == selections.style_id)
    }

    pub fn sel_anim(&self, selection: &SelectionState) -> Option<&Animation> {
        if selection.anim > self.animations.len() {
            return None;
        }
        Some(&self.animations[selection.anim as usize])
    }

    pub fn sel_anim_mut(&mut self, selections: &SelectionState) -> Option<&mut Animation> {
        if selections.anim > self.animations.len() {
            return None;
        }
        Some(&mut self.animations[selections.anim as usize])
    }

    // return selected bone based on first bone_ids
    pub fn sel_bone(&self, selections: &SelectionState) -> Option<&Bone> {
        if selections.bone_ids.len() > 0 {
            let id = selections.sel_bone();
            if let Some(bone) = self.bones.iter().find(|bone| bone.id == id) {
                return Some(bone);
            } else if self.bones.len() > 0 {
                // safeguard: select first bone
                return Some(&self.bones[0]);
            }
        }
        None
    }

    pub fn sel_bone_mut(&mut self, selections: &SelectionState) -> Option<&mut Bone> {
        if selections.bone_ids.len() > 0 {
            let id = selections.sel_bone();
            let has_bone = self.bones.iter().find(|bone| bone.id == id) != None;
            if has_bone {
                return self.bones.iter_mut().find(|bone| bone.id == id);
            } else if self.bones.len() > 0 {
                // safeguard: select first bone
                return Some(&mut self.bones[0]);
            }
        }
        None
    }

    pub fn get_propagated_hidden(&self) -> std::collections::HashMap<i32, bool> {
        let mut hiddens: std::collections::HashMap<i32, bool> = Default::default();
        let bones = &self.try_anim_bones();
        for b in 0..bones.len() {
            let bone = &bones[b];
            let mut hidden = bone.hidden;

            let parent_id = bone.parent_id;
            if parent_id == -1 {
                hiddens.insert(bone.id, hidden);
                continue;
            }
            let parent = *hiddens.get(&bone.parent_id).unwrap();
            hidden |= parent;

            hiddens.insert(bone.id, hidden);
        }
        hiddens
    }

    pub fn has_physics(&self, bone_id: i32) -> bool {
        let bone = &self.bones.iter().find(|b| b.id == bone_id).unwrap();
        bone.phys_pos_damping > 0.
            || bone.phys_sway > 0.
            || bone.phys_scale_damping > 0.
            || bone.phys_rot_damping > 0.
    }

    pub fn try_anim_bones(&self) -> &Vec<Bone> {
        if self.animated_bones != None {
            self.animated_bones.as_ref().unwrap()
        } else {
            &self.bones
        }
    }

    pub fn try_anim_bones_mut(&mut self) -> &mut Vec<Bone> {
        if self.animated_bones != None {
            self.animated_bones.as_mut().unwrap()
        } else {
            &mut self.bones
        }
    }

    pub fn is_any_anim_playing(&self) -> bool {
        self.animations.iter().find(|anim| anim.is_playing()) != None
    }

    pub fn filename(&self) -> String {
        if self.path == None {
            return "".to_string();
        }
        self.path
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string()
    }

    pub fn init_bone_verts(&mut self) {
        for b in 0..self.bones.len() {
            let tex = self.anim_tex_of(self.bones[b].id);
            if tex != None && !self.bones[b].verts_edited {
                let size = tex.unwrap().size;
                let bone = &mut self.bones[b];
                (bone.vertices, bone.indices) = renderer::create_tex_rect(&size);
                let bone = &mut self.try_anim_bones_mut()[b];
                (bone.vertices, bone.indices) = renderer::create_tex_rect(&size);
                bone.set_editing_vertices(false);
            }
        }
    }

    pub fn get_anim_sprite_boundary(
        &mut self,
        cycles: i32,
        anim_idx: usize,
        camera: &Camera,
    ) -> (Vec2, Vec2) {
        let mut left_top = Vec2::new(f32::MAX, -f32::MAX);
        let mut right_bot = Vec2::new(-f32::MAX, f32::MAX);

        let anim = &self.animations[anim_idx];
        let last_frame = if let Some(kf) = anim.keyframes.last() {
            kf.frame + 1
        } else {
            1
        };
        let all_frames = last_frame * cycles;
        for f in 0..all_frames {
            self.animate_bones(anim_idx, f % last_frame, true);
            let (lt, br) = renderer::get_sprite_boundary(&self, camera);
            left_top = Vec2::new(left_top.x.min(lt.x), left_top.y.max(lt.y));
            right_bot = Vec2::new(right_bot.x.max(br.x), right_bot.y.min(br.y));
        }

        (left_top, right_bot)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
pub struct TexAtlas {
    pub filename: String,
    #[serde(skip_deserializing)]
    pub size: Vec2I,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct InverseKinematics {
    #[serde(default = "default_neg_one")]
    pub id: i32,
    #[rustfmt::skip]
    #[serde(skip_serializing_if = "no_constraints")]
    pub constraint: JointConstraint,
    #[serde(skip_serializing_if = "no_ik_mode")]
    pub mode: InverseKinematicsMode,
    #[serde(default = "default_neg_one")]
    pub target_id: i32,
    #[serde(skip_serializing_if = "is_i32_empty")]
    pub bone_ids: Vec<i32>,
    #[serde(skip_serializing_if = "is_false")]
    pub mimic_target: bool,
    #[serde(skip_serializing_if = "no_constraints", skip_deserializing)]
    pub init_constraint: JointConstraint,
    #[serde(skip_serializing_if = "no_ik_mode", skip_deserializing)]
    pub init_mode: InverseKinematicsMode,
    #[serde(skip_serializing_if = "is_false", skip_deserializing)]
    pub init_mimic_target: bool,
}

// used for the json
#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
#[serde(default)]
pub struct Root {
    pub version: String,
    pub baked_ik: bool,
    pub img_format: ExportImgFormat,
    #[serde(default, skip_serializing_if = "is_color_empty")]
    pub clear_color: Color,
    pub bones: Vec<Bone>,
    #[serde(default, skip_serializing_if = "are_anims_empty")]
    pub animations: Vec<Animation>,
    pub atlases: Vec<TexAtlas>,
    pub styles: Vec<Style>,
    pub visuals: Vec<Visuals>,
    pub inverse_kinematics: Vec<InverseKinematics>,
    pub physics: Vec<Physics>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Style {
    pub id: i32,
    pub name: String,
    #[serde(skip)]
    pub active: bool,
    pub textures: Vec<Texture>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, PartialEq)]
pub struct Vec2I {
    pub x: i32,
    pub y: i32,
}

impl Vec2I {
    pub const fn new(x: i32, y: i32) -> Vec2I {
        Vec2I { x, y }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Texture {
    pub name: String,
    pub id: i32,

    #[serde(skip)]
    pub offset: Vec2,
    #[serde(skip)]
    pub size: Vec2,

    /// size and offset should be saved as integers
    #[serde(default, rename = "offset")]
    pub ser_offset: Vec2I,
    #[serde(default, rename = "size")]
    pub ser_size: Vec2I,
    pub atlas_idx: i32,

    #[serde(skip)]
    pub data_id: i32,
}

#[derive(Clone, Default, PartialEq)]
pub struct TextureData {
    pub id: i32,
    pub image: image::DynamicImage,
    pub bind_group: Option<BindGroup>,
    pub ui_img: Option<egui::TextureHandle>,
}

#[derive(PartialEq, serde::Serialize, serde::Deserialize, Clone)]
#[serde(default)]
pub struct Animation {
    pub id: i32,
    pub name: String,
    pub fps: i32,
    pub keyframes: Vec<Keyframe>,
    #[serde(skip)]
    pub elapsed: Option<Instant>,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            name: "".to_string(),
            id: 9,
            fps: 60,
            keyframes: vec![],
            elapsed: None,
        }
    }
}

impl Animation {
    /// Return which frame has these attributes, or create a new one
    pub fn check_if_in_keyframe(
        &mut self,
        id: i32,
        frame: i32,
        element: AnimElement,
    ) -> (bool, usize) {
        macro_rules! is_same_frame {
            ($kf:expr) => {
                $kf.frame == frame && $kf.bone_id == id && $kf.element == element
            };
        }

        // check if this keyframe exists
        let mut exists_at = usize::MAX;
        for i in 0..self.keyframes.len() {
            let kf = &self.keyframes[i];
            if is_same_frame!(kf) {
                exists_at = i;
                break;
            }
        }

        if exists_at != usize::MAX {
            return (true, exists_at);
        }

        // create keyframe and return it
        self.keyframes.push(Keyframe {
            frame,
            bone_id: id,
            element: element.clone(),
            start_handle: utils::interp_preset(HandlePreset::Linear).0,
            end_handle: utils::interp_preset(HandlePreset::Linear).1,
            ..Default::default()
        });
        self.sort_keyframes();
        for i in 0..self.keyframes.len() {
            let kf = &self.keyframes[i];
            if is_same_frame!(kf) {
                return (false, i);
            }
        }

        (false, usize::MAX)
    }

    pub fn sort_keyframes(&mut self) {
        self.keyframes.sort_by(|a, b| a.frame.cmp(&b.frame));
    }

    pub fn remove_all_keyframes_of_frame(&mut self, frame: i32) {
        for k in (0..self.keyframes.len()).rev() {
            let kf = &self.keyframes[k];
            if kf.frame == frame {
                self.keyframes.remove(k);
            }
        }
    }

    pub fn get_frame(&self) -> i32 {
        if !self.is_playing() || self.keyframes.len() == 0 {
            return 0;
        }

        let elapsed = self.elapsed.unwrap().elapsed().as_millis() as f32 / 1e3 as f32;
        let frametime = 1. / self.fps as f32;

        // Offset elapsed time with the selected frame.
        // This only applies for the first play cycle, since selected frame
        // is reset on the next one.
        // elapsed += shared.ui.anim.played_frame as f32 * frametime;

        (elapsed / frametime) as i32
    }

    pub fn check_reset_elapsed(&mut self) {
        if self.is_playing() && self.get_frame() >= self.keyframes.last().unwrap().frame {
            self.elapsed = Some(Instant::now());
        }
    }

    pub fn interpolate_keyframes(
        &self,
        target_id: i32,
        element: AnimElement,
        default: f32,
        frame: i32,
    ) -> f32 {
        let mut prev = utils::get_prev_frame(frame, &self.keyframes, target_id, &element);
        let mut next = self
            .keyframes
            .iter()
            .position(|kf| kf.frame > frame && kf.bone_id == target_id && kf.element == element)
            .unwrap_or(usize::MAX);

        // ensure prev and next are pointing somewhere
        if prev == usize::MAX {
            prev = next;
        }
        if next == usize::MAX {
            next = prev;
        }

        if prev == usize::MAX && next == usize::MAX {
            return default;
        }

        utils::interp(
            frame - self.keyframes[prev].frame,
            &self.keyframes[next].frame - self.keyframes[prev].frame,
            self.keyframes[prev].value,
            self.keyframes[next].value,
            self.keyframes[next].start_handle,
            self.keyframes[next].end_handle,
        )
    }

    pub fn smoothed_keyframes(
        &self,
        current: f32,
        target_id: i32,
        element: AnimElement,
        default: f32,
        frame: i32,
        smooth_frames: i32,
    ) -> f32 {
        let result = self.interpolate_keyframes(target_id, element, default, frame);
        utils::interp(
            frame,
            smooth_frames,
            current,
            result,
            Vec2::new(0.3333, 0.3333),
            Vec2::new(0.6666, 0.6666),
        )
    }

    pub fn is_playing(&self) -> bool {
        self.elapsed != None
    }
}

#[derive(PartialEq, serde::Serialize, serde::Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Keyframe {
    pub frame: i32,
    pub bone_name: String,
    #[serde(skip)]
    pub bone_id: i32,

    pub element: AnimElement,

    #[serde(default, skip_serializing_if = "is_str_empty")]
    pub value_str: String,
    #[serde(default, skip_serializing_if = "is_max")]
    pub value: f32,

    pub start_handle: Vec2,
    pub end_handle: Vec2,

    pub next_kf: i32,

    // unused in editor and official runtimes - just a helper for personal runtimes
    // to hardcode interpolations instead of implementing beziers
    pub handle_preset: HandlePreset,

    #[serde(skip)]
    pub label_top: f32,
}

#[derive(PartialEq, serde::Serialize, serde::Deserialize, Clone, Default, Debug, FromRepr)]
pub enum HandlePreset {
    #[default]
    Linear,
    SineIn,
    SineOut,
    SineInOut,
    Snap,
    Custom,
}
enum_string!(HandlePreset);

// Despite the name, not all of these are animatable.
// NA - not animated
// CU - Cutscene only
#[derive(
    Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize, Clone, Default, Debug, FromRepr
)]
#[rustfmt::skip]
pub enum AnimElement {
    #[default]
     /* 0 */ PositionX,
     /* 1 */ PositionY,
     /* 2 */ Rotation,
     /* 3 */ ScaleX,
     /* 4 */ ScaleY,
     /* 5 */ Zindex,
     /* 6 */ Texture,
     /* 7 */ IkConstraint,
     /* 8 */ Hidden,
     /* 9 */ IkMode,
     /* A */ IkFamilyId,
     /* B */ TintR,
     /* C */ TintG,
     /* D */ TintB,
     /* E */ TintA,
     /* K */ MimicTarget,
     /* F */ Locked,      // NA
     /* G */ GroupColorR, // NA
     /* H */ GroupColorG, // NA
     /* I */ GroupColorB, // NA
     /* J */ GroupColorA, // NA
     /* K */ PivotX, // NA
     /* L */ PivotY, // NA
     /* M */ PivotRot, // NA
     /* N */ PivotScaleX, // NA
     /* O */ PivotScaleY, // NA

     PlayingAnim, // CU
     ArmFilename // CU, NA
}

// iterable anim change icons IDs
#[rustfmt::skip]
pub const ANIM_ICON_ID: [usize; 21] = [
    /* 0 */ 0,
    /* 1 */ 1,
    /* 2 */ 2,
    /* 3 */ 3,
    /* 4 */ 4,
    /* 5 */ 5,
    /* 6 */ 6,
    /* 7 */ 5,
    /* 8 */ 7,
    /* 9 */ 7,
    /* A */ 5,
    /* B */ 8,
    /* C */ 9,
    /* D */ 10,
    /* E */ 6,
    /* K */ 5,
    /* F */ 10,
    /* G */ 10,
    /* H */ 10,
    /* I */ 10,
    /* J */ 10,
];

#[derive(Default, Clone, PartialEq, Debug)]
pub enum ActionType {
    #[default]
    Bone,
    Bones,
    Animation,
    Animations,
    Keyframe,
    Style,
    Styles,
    Texture,
    Textures,
    Armature,
    SceneArm,
    SceneArms,
}
enum_string!(ActionType);

#[derive(Default, Clone, PartialEq)]
pub struct Action {
    pub action: ActionType,
    pub bones: Vec<Bone>,
    pub animations: Vec<Animation>,
    pub styles: Vec<Style>,
    pub armatures: Vec<Armature>,
    pub tex_data: Vec<TextureData>,
    pub scene_arms: Vec<CutsceneArmature>,
    pub continued: bool,
}
enum_string!(AnimElement);

#[derive(Default, PartialEq, Clone, FromRepr, Debug)]
pub enum EditModes {
    #[default]
    Move,
    Rotate,
    Scale,
    Other,
}

#[derive(Default, PartialEq, Clone, FromRepr, serde::Serialize, serde::Deserialize, Debug)]
pub enum ExportImgFormat {
    #[default]
    PNG,
    JPG,
}
enum_string!(ExportImgFormat);

#[derive(Default, Clone)]
pub struct EditMode {
    pub current: EditModes,
    pub temporary: Option<EditModes>,
    pub is_moving: bool,
    pub is_scaling: bool,
    pub is_rotating: bool,
    pub showing_mesh: bool,
    pub editing_mesh: bool,
    pub setting_bind_bone: bool,
    pub setting_ik_target: bool,
    pub anim_open: bool,
    pub time: f32,
    pub sel_time: f32,
    pub edit_time: f32,
    pub export_bake_ik: bool,
    pub export_exclude_ik: bool,
    pub export_img_format: ExportImgFormat,
    pub export_clear_color: Color,
    pub export_tex_padding: Vec2,
    pub onion_layers: bool,
    pub holding_edit_mod: bool,
    pub holding_edit_snap: bool,
    pub editing_pivot: bool,
    pub armature_split: f32,
}

#[derive(Default, PartialEq, Debug, Clone)]
pub struct AnimElementLabel {
    pub id: i32,
    pub element: AnimElement,
    pub height: f32,
}
#[derive(Clone)]
pub struct RenderedFrame {
    pub buffer: wgpu::Buffer,
    pub width: u32,
    pub height: u32,
}

#[derive(Default)]
pub struct CopyBuffer {
    pub keyframes: Vec<Keyframe>,
    pub anims: Vec<Animation>,
    pub bones: Vec<Bone>,
    pub tab_idx: usize,
}

#[derive(Default, Clone, PartialEq, Debug)]
pub enum Saving {
    #[default]
    None,
    CustomPath,
    Autosaving,
    Exporting,
    Spritesheet,
    Video,
}
enum_string!(Saving);

#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
#[serde(default)]
pub struct StartupResourceItem {
    pub code: String,
    pub url_type: StartupItemType,
    pub url: String,
    pub items: Vec<StartupResourceItem>,
    pub update_checker: bool,
    pub language: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Clone)]
pub enum StartupItemType {
    #[default]
    Custom,
    DevDocs,
    UserDocs,
}

#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
#[serde(default)]
pub struct Startup {
    pub resources: Vec<StartupResourceItem>,
}

#[derive(Default, Clone, PartialEq)]
pub struct UndoStates {
    pub undo_actions: Vec<Action>,
    pub redo_actions: Vec<Action>,
    pub unsaved_undo_actions: usize,
    pub prev_undo_actions: usize,
    pub temp_actions: Vec<Action>,
}

impl UndoStates {
    pub fn new_undo_anim(&mut self, anim: &Animation) {
        self.undo_actions.push(Action {
            action: ActionType::Animation,
            animations: vec![anim.clone()],
            ..Default::default()
        });
    }

    pub fn get_last_action(&self, undo: bool) -> Option<Action> {
        if undo {
            return self.undo_actions.last().cloned();
        } else {
            return self.redo_actions.last().cloned();
        }
        None
    }

    pub fn add_to_other_stack(&mut self, undo: bool, action: &Action, new_action: Action) {
        self.temp_actions.push(new_action);
        if undo {
            self.undo_actions.pop();
            if !action.continued {
                // reverse list to restore order of actions
                self.temp_actions.reverse();
                let temp_actions = &mut self.temp_actions;
                self.redo_actions.append(temp_actions);
                self.temp_actions = vec![];
            }
        } else {
            self.redo_actions.pop();
            if !action.continued {
                // ditto
                self.temp_actions.reverse();
                let temp_actions = &mut self.temp_actions;
                self.undo_actions.append(temp_actions);
                self.temp_actions = vec![];
            }
        }

        self.prev_undo_actions = self.undo_actions.len();
        self.unsaved_undo_actions = self.undo_actions.len();
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct RenderBuffer {
    pub vertex: Option<wgpu::Buffer>,
    pub index: Option<wgpu::Buffer>,
    pub index_len: usize,
    pub dirty: bool,
}

impl RenderBuffer {
    pub fn init(&mut self, device: &wgpu::Device, size: u64) {
        if self.vertex == None {
            self.vertex = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: size * std::mem::size_of::<GpuVertex>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if self.index == None {
            self.index = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: size * (std::mem::size_of::<u32>() as u64 * 2),
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        self.dirty = true;
    }
}

#[derive(Default)]
pub struct Renderer {
    pub editing_bone: bool,
    pub initialized_window: bool,
    pub has_loaded: bool,
    pub bone_init_rot: f32,
    pub bone_init_pivot_rot: f32,
    pub new_vert: Option<Vertex>,
    pub started_dragging_verts: bool,
    pub temp_arm: Armature,
    pub on_point: bool,
    pub clicked_vert_id: i32,
    pub is_hovering_bone: bool,
    pub mobile: bool,

    // bindgroups
    pub generic_bindgroup: Option<BindGroup>,
    pub circle_bindgroup: Option<BindGroup>,
    pub ring_bindgroup: Option<BindGroup>,
    pub selected_ring_bindgroup: Option<BindGroup>,
    pub flow_kite_bindgroup: Option<BindGroup>,

    // buffers
    pub meshframe_buffer: RenderBuffer,
    pub edit_mesh_buffer: RenderBuffer,
    pub bone_buffer: RenderBuffer,
    pub prev_onion_buffer: RenderBuffer,
    pub next_onion_buffer: RenderBuffer,
    pub point_buffer: RenderBuffer,
    pub kite_buffer: RenderBuffer,
    pub sel_bone_buffer: RenderBuffer,
    pub gridline_buffer: RenderBuffer,
    pub ring_buffer: RenderBuffer,
    pub selected_ring_buffer: RenderBuffer,
    pub rect_buffer: RenderBuffer,

    pub visible_bone_ids: Vec<i32>,
    pub visible_prev_onion_ids: Vec<i32>,
    pub visible_next_onion_ids: Vec<i32>,
}

#[derive(Default, PartialEq, Clone, Debug)]
pub enum Events {
    #[default]
    None,
    Undo,
    Redo,

    CamZoomIn,
    CamZoomOut,
    CamZoomScroll,

    EditModeMove,
    EditModeRotate,
    EditModeScale,

    SelectBone,
    SelectAnimFrame,
    SelectAnim,
    SelectStyle,

    DeleteBone,
    DeleteAnim,
    DeleteSelectedTextures,
    DeleteStyle,
    DeleteVertex,
    DeleteTriangle,
    DeleteKeyframesByFrame,
    DeleteKeyframeLine,

    CopyBone,
    PasteBone,
    CopySelectedKeyframes,
    PasteKeyframesOnFrame,

    NewAnimation,
    NewStyle,
    NewBone,
    NewArmature,
    NewVertex,

    RenameAnim,
    RenameStyle,
    RenameTex,
    RenameBone,

    SetBoneTexture,

    DragBone,
    DragVertex,
    MigrateTexture,
    MoveTexture,
    MoveStyle,
    MoveAnimation,

    ToggleAnimPlaying,
    RestartAnims,
    ToggleStyleActive,
    ToggleShowingMesh,
    ToggleEditingMesh,
    ToggleSettingIkTarget,
    ToggleSettingBindBone,
    ToggleAnimPanelOpen,
    ToggleIkFolded,
    TogglePhysFolded,
    ToggleIkDisabled,
    ToggleMeshdefFolded,
    ToggleEffectsFolded,
    ToggleBindPathing,
    ToggleBakingIk,
    ToggleExcludeIk,

    OpenModal,
    OpenModalRaw,
    UnselectAll,
    OpenPolarModal,
    PointerOnUi,

    DuplicateAnim,
    ToggleBoneFolded,
    ToggleBoneAnimFolded,
    EditBone,
    UpdateCurrentEditing,
    SaveEditedBone,
    SaveBone,
    SaveAnimation,
    ApplySettings,
    ResetConfig,
    EditCamera,
    ClickVertex,
    CancelPendingTexture,
    AdjustKeyframesByFPS,
    ResetVertices,
    SelectBind,
    DeleteIkTarget,
    CenterBoneVerts,
    TraceBoneVerts,
    SetBindWeight,
    OpenFileErrModal,
    SetExportClearColor,
    SetExportImgFormat,
    SetExportTexPadding,
    OpenExportModal,
    UpdateConfig,
    UpdateKeyframeTransition,
    ToggleOnionLayers,
    UpdateRenderOptions,
    SetTemporaryEditMode,
    ToggleEditModifying,
    ToggleEditSnapping,
    ToggleEditAlt,
    RaiseGlobalZindex,

    TogglePhysField,
    SetRotResistance,
    SetPosDamping,
    SetScaleDamping,
    SetRotDamping,
    SetRotBounce,
    SetPosRatio,
    SetScaleRatio,
    SelectVertex,

    EditVertexPos,
    EditVertexUV,
    SetHoveringVertId,
    SetHoveringBoneId,
    SetHoveringTri,
    SetHoveringLine,
    CreateEmptyTexture,
    ImportPsdArmature,
    CreateParentBone,
    DeleteSelectedKeyframes,
    MoveSelectedKeyframes,
    GlobalCopy,
    GlobalPaste,
    TrimTexture,
    ToggleSelectedTexture,
    ToggleEditingPivot,
    ReduceGlobalIkFamilyIds,
    AdjustKeyframesBySpeed,
    CreateBindBone,
    DuplicateTexture,
    NewBonesFromTextures,
    SetArmatureSplit,
    SelectAllTexturedBones,
    SwitchToArmature,
    MoveTab,
    RemoveTab,
    LoadFile,
    SetTabOpacity,
    SetTabPos,
    EditCutsceneEditorCamera,
    SelectCutsceneArmature,
    ToggleCutsceneMode,
    DuplicateSceneArmature,
    IncrementFrame,
    IncrementKeyframe,
    RenameSceneArm,
    EditSceneArm,
    SelectAllBones,
    ImportCutscene,
    EditSceneCam,
    ToggleCutsceneStage,
    EditCutsceneClearColor,
    ToggleCutsceneBoundaries,
    ToggleCutsceneBlackBars,
    SaveEditedSceneArm,
}

enum_string!(Events);

#[derive(Default)]
pub struct EventState {
    pub events: Vec<Events>,
    pub values: Vec<f32>,
    pub str_values: Vec<String>,
}

macro_rules! generic_event {
    ($name:ident, $enum:expr) => {
        pub fn $name(&mut self) {
            self.events.push($enum);
            self.values.push(-1.);
            self.str_values.push("".to_string());
        }
    };
}

macro_rules! event_with_value {
    ($name:ident, $enum:expr, $id_name:ident, $id_type:ident) => {
        pub fn $name(&mut self, $id_name: $id_type) {
            self.events.push($enum);
            self.values.push($id_name as f32);
            self.str_values.push("".to_string());
        }
    };
}

type E = Events;

impl EventState {
    generic_event!(new_animation, Events::NewAnimation);
    generic_event!(apply_settings, Events::ApplySettings);
    generic_event!(reset_config, Events::ResetConfig);
    generic_event!(new_style, Events::NewStyle);
    generic_event!(unselect_all, Events::UnselectAll);
    generic_event!(cam_zoom_scroll, Events::CamZoomScroll);
    generic_event!(undo, Events::Undo);
    generic_event!(redo, Events::Redo);
    generic_event!(cam_zoom_in, Events::CamZoomIn);
    generic_event!(cam_zoom_out, Events::CamZoomOut);
    generic_event!(edit_mode_move, Events::EditModeMove);
    generic_event!(edit_mode_rotate, Events::EditModeRotate);
    generic_event!(edit_mode_scale, Events::EditModeScale);
    generic_event!(new_armature, Events::NewArmature);
    generic_event!(new_vertex, Events::NewVertex);
    generic_event!(cancel_pending_texture, Events::CancelPendingTexture);
    generic_event!(reset_vertices, Events::ResetVertices);
    generic_event!(delete_ik_target, Events::DeleteIkTarget);
    generic_event!(center_bone_verts, Events::CenterBoneVerts);
    generic_event!(trace_bone_verts, Events::TraceBoneVerts);
    generic_event!(open_export_modal, Events::OpenExportModal);
    generic_event!(update_config, Events::UpdateConfig);
    generic_event!(save_animation, Events::SaveAnimation);
    generic_event!(create_empty_texture, Events::CreateEmptyTexture);
    generic_event!(import_psd_armature, Events::ImportPsdArmature);
    generic_event!(delete_selected_keyframes, Events::DeleteSelectedKeyframes);
    generic_event!(global_copy, Events::GlobalCopy);
    generic_event!(global_paste, Events::GlobalPaste);
    generic_event!(copy_selected_keyframes, Events::CopySelectedKeyframes);
    generic_event!(delete_sel_texes, Events::DeleteSelectedTextures);
    generic_event!(toggle_editing_pivot, Events::ToggleEditingPivot);
    generic_event!(toggle_editing_mesh, Events::ToggleEditingMesh);
    generic_event!(restart_anims, Events::RestartAnims);
    generic_event!(select_all_textured_bones, Events::SelectAllTexturedBones);
    generic_event!(select_all_bones, Events::SelectAllBones);
    generic_event!(import_cutscene, Events::ImportCutscene);
    generic_event!(save_edited_scene_arm, Events::SaveEditedSceneArm);
    event_with_value!(select_anim, Events::SelectAnim, anim_id, usize);
    event_with_value!(select_style, Events::SelectStyle, style_id, i32);
    event_with_value!(delete_bone, Events::DeleteBone, bone_id, usize);
    event_with_value!(delete_anim, Events::DeleteAnim, anim_id, usize);
    event_with_value!(delete_style, Events::DeleteStyle, style_id, usize);
    event_with_value!(duplicate_anim, Events::DuplicateAnim, anim_id, usize);
    event_with_value!(copy_bone, Events::CopyBone, bone_id, usize);
    event_with_value!(paste_bone, Events::PasteBone, bone_id, usize);
    event_with_value!(delete_vertex, Events::DeleteVertex, vert_idx, usize);
    event_with_value!(drag_vertex, Events::DragVertex, vert_id, usize);
    event_with_value!(click_vertex, Events::ClickVertex, vert_id, usize);
    event_with_value!(delete_triangle, Events::DeleteTriangle, idx, usize);
    event_with_value!(adjust_keyframes_by_fps, E::AdjustKeyframesByFPS, fps, usize);
    event_with_value!(toggle_showing_mesh, E::ToggleShowingMesh, visible, usize);
    event_with_value!(select_bind, Events::SelectBind, idx, i32);
    event_with_value!(toggle_setting_ik_target, E::ToggleSettingIkTarget, idx, i32);
    event_with_value!(toggle_setting_bind_bone, E::ToggleSettingBindBone, idx, i32);
    event_with_value!(toggle_ik_folded, Events::ToggleIkFolded, toggle, usize);
    event_with_value!(toggle_phys_folded, Events::TogglePhysFolded, toggle, usize);
    event_with_value!(toggle_meshdef_folded, E::ToggleMeshdefFolded, toggle, usize);
    event_with_value!(toggle_effects_folded, E::ToggleEffectsFolded, toggle, usize);
    event_with_value!(save_edited_bone, Events::SaveEditedBone, bone_id, i32);
    event_with_value!(save_bone, Events::SaveBone, bone_id, i32);
    event_with_value!(toggle_baking_ik, Events::ToggleBakingIk, toggle, usize);
    event_with_value!(toggle_exclude_ik, Events::ToggleExcludeIk, toggle, usize);
    event_with_value!(set_export_img_format, E::SetExportImgFormat, idx, usize);
    event_with_value!(toggle_onion_layers, E::ToggleOnionLayers, toggle, usize);
    #[rustfmt::skip]    event_with_value!(paste_keyframes_on_frame, Events::PasteKeyframesOnFrame, frame, i32);
    #[rustfmt::skip]    event_with_value!(toggle_anim_panel_open, E::ToggleAnimPanelOpen, toggle, usize);
    #[rustfmt::skip]    event_with_value!(delete_keyframes_by_frame, E::DeleteKeyframesByFrame, frame, i32);
    event_with_value!(set_temporary_edit_mode, E::SetTemporaryEditMode, mode, u32);
    event_with_value!(toggle_edit_modifying, E::ToggleEditModifying, mode, u32);
    event_with_value!(toggle_edit_snapping, E::ToggleEditSnapping, mode, u32);
    event_with_value!(update_current_editing, E::UpdateCurrentEditing, mode, u32);
    event_with_value!(raise_global_zindex, E::RaiseGlobalZindex, bone_id, i32);
    event_with_value!(toggle_phys_field, E::TogglePhysField, field, i32); // 0 - pos, 1 - rot, 2 - scale
    event_with_value!(set_rot_resistance, E::SetRotResistance, res, f32);
    event_with_value!(set_pos_damping, E::SetPosDamping, damp, f32);
    event_with_value!(set_scale_damping, E::SetScaleDamping, damp, f32);
    event_with_value!(set_rot_damping, E::SetRotDamping, damp, f32);
    event_with_value!(set_rot_bounce, E::SetRotBounce, bounce, f32);
    event_with_value!(set_hovering_vert_id, E::SetHoveringVertId, vert_id, i32);
    event_with_value!(set_hovering_bone_id, E::SetHoveringBoneId, bone_id, i32);
    event_with_value!(set_hovering_tri, E::SetHoveringTri, value, i32);
    event_with_value!(set_hovering_line, E::SetHoveringLine, value, i32);
    event_with_value!(set_pos_ratio, E::SetPosRatio, value, f32);
    event_with_value!(set_scale_ratio, E::SetScaleRatio, value, f32);
    event_with_value!(adjust_kfs_by_speed, E::AdjustKeyframesBySpeed, value, f32);
    #[rustfmt::skip]    event_with_value!(create_parent_bone, Events::CreateParentBone, of_bone_id, i32);
    #[rustfmt::skip]    event_with_value!(move_selected_keyframes, Events::MoveSelectedKeyframes, dropped_frame, i32);
    event_with_value!(toggle_edit_alt, Events::ToggleEditAlt, toggle, i32);
    #[rustfmt::skip]    event_with_value!(reduce_global_ik_family_ids, Events::ReduceGlobalIkFamilyIds, base, i32);
    event_with_value!(create_bind_bone, Events::CreateBindBone, vert_id, i32);
    event_with_value!(new_bone, Events::NewBone, target_id, i32);
    event_with_value!(set_armature_split, Events::SetArmatureSplit, value, f32);
    event_with_value!(switch_to_armature, Events::SwitchToArmature, value, usize);
    #[rustfmt::skip]    event_with_value!(remove_tab, Events::RemoveTab, idx, usize);
    #[rustfmt::skip]    event_with_value!(select_cutscene_armature, Events::SelectCutsceneArmature, idx, i32);
    #[rustfmt::skip]    event_with_value!(duplicate_scene_arm, Events::DuplicateSceneArmature, idx, usize);
    event_with_value!(increment_frame, Events::IncrementFrame, inc, i32);
    event_with_value!(increment_keyframe, Events::IncrementKeyframe, inc, i32);

    pub fn open_modal(&mut self, loc_headline: &str, forced: bool) {
        self.events.push(Events::OpenModal);
        self.values.push(if forced { 1. } else { 0. });
        self.str_values.push(loc_headline.to_string());
    }

    pub fn open_modal_raw(&mut self, headline: &str, forced: bool) {
        self.events.push(Events::OpenModalRaw);
        self.values.push(if forced { 1. } else { 0. });
        self.str_values.push(headline.to_string());
    }

    pub fn select_bone(&mut self, bone_id: i32, from_renderer: bool) {
        self.events.push(Events::SelectBone);
        self.values.push(bone_id as f32);
        self.str_values.push(if from_renderer {
            "t".to_string()
        } else {
            "f".to_string()
        });
    }

    pub fn rename_bone(&mut self, bone_id: i32, new_name: String) {
        self.events.push(Events::RenameBone);
        self.values.push(bone_id as f32);
        self.str_values.push(new_name);
    }

    pub fn open_polar_modal(&mut self, polar_id: PolarId, headline: String) {
        self.events.push(Events::OpenPolarModal);
        self.values.push((polar_id as usize) as f32);
        self.str_values.push(headline);
    }

    pub fn toggle_pointer_on_ui(&mut self, toggle: bool) {
        self.events.push(Events::PointerOnUi);
        self.values.push(if toggle { 1. } else { 0. });
        self.str_values.push("".to_string());
    }

    pub fn drag_bone(&mut self, is_above: bool, point_id: usize, drag_id: usize) {
        self.events.push(Events::DragBone);
        self.values.push(if is_above { 1. } else { 0. });
        self.values.push(point_id as f32);
        self.values.push(drag_id as f32);
    }

    pub fn rename_animation(&mut self, anim_idx: usize, name: String) {
        self.events.push(Events::RenameAnim);
        self.values.push(anim_idx as f32);
        self.str_values.push(name);
    }

    pub fn rename_style(&mut self, style_idx: usize, name: String) {
        self.events.push(Events::RenameStyle);
        self.values.push(style_idx as f32);
        self.str_values.push(name);
    }

    pub fn toggle_anim_playing(&mut self, anim_idx: usize, playing: bool) {
        self.events.push(Events::ToggleAnimPlaying);
        self.values.push(anim_idx as f32);
        self.values.push(if playing { 1. } else { 0. });
    }

    pub fn toggle_style_active(&mut self, style_idx: usize, toggle: bool) {
        self.events.push(Events::ToggleStyleActive);
        self.values.push(style_idx as f32);
        self.values.push(if toggle { 1. } else { 0. });
    }

    pub fn move_style(&mut self, point_idx: usize, drag_idx: usize) {
        self.events.push(Events::MoveStyle);
        self.values.push(point_idx as f32);
        self.values.push(drag_idx as f32);
    }

    pub fn migrate_texture(&mut self, point_idx: usize, drag_idx: usize) {
        self.events.push(Events::MigrateTexture);
        self.values.push(point_idx as f32);
        self.values.push(drag_idx as f32);
    }

    pub fn rename_texture(&mut self, tex_idx: usize, new_name: String) {
        self.events.push(Events::RenameTex);
        self.values.push(tex_idx as f32);
        self.str_values.push(new_name);
    }

    pub fn move_texture(&mut self, old_idx: usize, new_idx: usize) {
        self.events.push(Events::MoveTexture);
        self.values.push(old_idx as f32);
        self.values.push(new_idx as f32);
    }

    pub fn toggle_bone_folded(&mut self, bone_id: i32, folded: bool) {
        self.events.push(Events::ToggleBoneFolded);
        self.values.push(bone_id as f32);
        self.values.push(if folded { 1. } else { 0. });
    }

    pub fn toggle_bone_anim_folded(&mut self, bone_id: i32, folded: bool) {
        self.events.push(Events::ToggleBoneAnimFolded);
        self.values.push(bone_id as f32);
        self.values.push(if folded { 1. } else { 0. });
    }

    pub fn edit_bone(
        &mut self,
        bone_id: i32,
        element: &AnimElement,
        value: f32,
        value_str: &str,
        anim_id: usize,
        anim_frame: i32,
    ) {
        self.events.push(Events::EditBone);
        self.values.push(bone_id as f32);
        self.values.push((element.clone() as usize) as f32);
        self.values.push(value as f32);
        self.values.push(anim_id as f32);
        self.values.push(anim_frame as f32);
        self.str_values.push(value_str.to_string());
    }

    pub fn set_bone_texture(&mut self, bone_id: usize, tex: String) {
        self.events.push(Events::SetBoneTexture);
        self.values.push(bone_id as f32);
        self.str_values.push(tex);
    }

    pub fn edit_camera(&mut self, pos_x: f32, pos_y: f32, zoom: f32) {
        self.events.push(Events::EditCamera);
        self.values.push(pos_x as f32);
        self.values.push(pos_y as f32);
        self.values.push(zoom as f32);
    }

    pub fn toggle_bone_ik_disabled(&mut self, bone_idx: usize, toggle: bool) {
        self.events.push(Events::ToggleIkDisabled);
        self.values.push(bone_idx as f32);
        self.values.push(if toggle { 1. } else { 0. });
    }

    pub fn toggle_bind_pathing(&mut self, bind_idx: usize, toggle: bool) {
        self.events.push(Events::ToggleBindPathing);
        self.values.push(bind_idx as f32);
        self.values.push(if toggle { 1. } else { 0. });
    }

    pub fn set_bind_weight(&mut self, bind_idx: u32, vert_idx: usize, weight: f32) {
        self.events.push(Events::SetBindWeight);
        self.values.push(bind_idx as f32);
        self.values.push(vert_idx as f32);
        self.values.push(weight);
    }

    pub fn open_file_err_modal(&mut self, err: String) {
        self.events.push(Events::OpenFileErrModal);
        self.values.push(-1.);
        self.str_values.push(err);
    }

    pub fn select_anim_frame(&mut self, frame: usize, select_keyframes: bool, perma_shift: bool) {
        self.events.push(Events::SelectAnimFrame);
        self.values.push(frame as f32);
        self.values.push(if select_keyframes { 1. } else { 0. });
        self.values.push(if perma_shift { 1. } else { 0. });
    }

    pub fn delete_keyframe_line(&mut self, bone_id: usize, element: &AnimElement) {
        self.events.push(Events::DeleteKeyframeLine);
        self.values.push(bone_id as f32);
        self.values.push((element.clone() as usize) as f32);
    }

    pub fn set_export_clear_color(&mut self, r: f32, g: f32, b: f32) {
        self.events.push(Events::SetExportClearColor);
        self.values.push(r as f32);
        self.values.push(g as f32);
        self.values.push(b as f32);
    }

    pub fn update_keyframe_transition(
        &mut self,
        frame: i32,
        is_in: bool,
        handle: Vec2,
        preset: i32,
    ) {
        self.events.push(Events::UpdateKeyframeTransition);
        self.values.push(frame as f32);
        self.values.push(if is_in { 1. } else { 0. });
        self.values.push(handle.x);
        self.values.push(handle.y);
        self.values.push(preset as f32);
    }

    pub fn select_vertex(&mut self, id: i32, force_append: bool) {
        self.events.push(Events::SelectVertex);
        self.values.push(id as f32);
        self.values.push(if force_append { 1. } else { 0. });
    }

    pub fn edit_vertex_pos(&mut self, vert_id: u32, x: f32, y: f32) {
        self.events.push(Events::EditVertexPos);
        self.values.push(vert_id as f32);
        self.values.push(x as f32);
        self.values.push(y as f32);
    }

    pub fn edit_vertex_uv(&mut self, vert_id: u32, x: f32, y: f32) {
        self.events.push(Events::EditVertexUV);
        self.values.push(vert_id as f32);
        self.values.push(x as f32);
        self.values.push(y as f32);
    }

    pub fn set_export_tex_padding(&mut self, padding: Vec2) {
        self.events.push(Events::SetExportTexPadding);
        self.values.push(padding.x);
        self.values.push(padding.y);
    }

    pub fn trim_texture(&mut self, style_idx: usize, tex_idx: usize) {
        self.events.push(Events::TrimTexture);
        self.values.push(style_idx as f32);
        self.values.push(tex_idx as f32);
    }

    pub fn toggle_sel_tex(&mut self, tex_id: i32, select: bool) {
        self.events.push(Events::ToggleSelectedTexture);
        self.values.push(tex_id as f32);
        self.values.push(if select { 1. } else { 0. });
    }

    pub fn move_animation(&mut self, hov_id: i32, drag_id: i32) {
        self.events.push(Events::MoveAnimation);
        self.values.push(hov_id as f32);
        self.values.push(drag_id as f32);
    }

    pub fn duplicate_texture(&mut self, style_idx: usize, tex_idx: usize) {
        self.events.push(Events::DuplicateTexture);
        self.values.push(style_idx as f32);
        self.values.push(tex_idx as f32);
    }

    pub fn new_bones_from_textures(&mut self, dragging_tex_id: i32, pos: Vec2) {
        self.events.push(Events::NewBonesFromTextures);
        self.values.push(dragging_tex_id as f32);
        self.values.push(pos.x);
        self.values.push(pos.y);
    }

    pub fn update_render_options(
        &mut self,
        tex: bool,
        points: bool,
        kites: bool,
        mesh: bool,
        rects: bool,
    ) {
        self.events.push(Events::UpdateRenderOptions);
        self.values.push(tex as i32 as f32);
        self.values.push(points as i32 as f32);
        self.values.push(kites as i32 as f32);
        self.values.push(mesh as i32 as f32);
        self.values.push(rects as i32 as f32);
    }

    pub fn move_tab(&mut self, og_idx: i32, target_idx: i32) {
        self.events.push(Events::MoveTab);
        self.values.push(og_idx as f32);
        self.values.push(target_idx as f32);
    }

    pub fn load_file(&mut self, path: PathBuf) {
        self.events.push(Events::LoadFile);
        self.str_values.push(path.to_str().unwrap().to_string());
    }

    pub fn set_tab_opacity(&mut self, tab_idx: usize, opacity: f32) {
        self.events.push(Events::SetTabOpacity);
        self.values.push(tab_idx as f32);
        self.values.push(opacity as f32);
    }

    pub fn set_tab_pos(&mut self, tab_idx: usize, pos: Vec2) {
        self.events.push(Events::SetTabPos);
        self.values.push(tab_idx as f32);
        self.values.push(pos.x as f32);
        self.values.push(pos.y as f32);
    }

    pub fn edit_cutscene_editor_camera(&mut self, pos: Vec2, zoom: f32) {
        self.events.push(Events::EditCutsceneEditorCamera);
        self.values.push(pos.x as f32);
        self.values.push(pos.y as f32);
        self.values.push(zoom as f32);
    }

    pub fn toggle_cutscene_mode(&mut self, toggle: bool) {
        self.events.push(Events::ToggleCutsceneMode);
        self.values.push(if toggle { 1. } else { 0. });
        self.str_values.push("".to_string())
    }

    pub fn toggle_cutscene_stage(&mut self, toggle: bool) {
        self.events.push(Events::ToggleCutsceneStage);
        self.values.push(if toggle { 1. } else { 0. });
        self.str_values.push("".to_string())
    }

    pub fn rename_scene_arm(&mut self, idx: i32, name: String) {
        self.events.push(Events::RenameSceneArm);
        self.values.push(idx as f32);
        self.str_values.push(name)
    }

    pub fn edit_scene_arm(
        &mut self,
        target_id: i32,
        element: &AnimElement,
        value: f32,
        value_str: &str,
        anim_frame: i32,
    ) {
        self.events.push(Events::EditSceneArm);
        self.values.push(target_id as f32);
        self.values.push((element.clone() as usize) as f32);
        self.values.push(value as f32);
        self.values.push(anim_frame as f32);
        self.str_values.push(value_str.to_string());
    }

    pub fn edit_scene_cam(&mut self, element: &AnimElement, value: f32, anim_frame: i32) {
        self.events.push(Events::EditSceneCam);
        self.values.push((element.clone() as usize) as f32);
        self.values.push(value as f32);
        self.values.push(anim_frame as f32);
    }

    pub fn edit_cutscene_clear_color(&mut self, clear: Color) {
        self.events.push(Events::EditCutsceneClearColor);
        self.values.push(clear.r as f32);
        self.values.push(clear.g as f32);
        self.values.push(clear.b as f32);
    }

    pub fn toggle_cutscene_boundaries(&mut self, toggle: bool) {
        self.events.push(Events::ToggleCutsceneBoundaries);
        self.values.push(toggle as i32 as f32);
        self.str_values.push("".to_string());
    }

    pub fn toggle_cutscene_black_bars(&mut self, toggle: bool) {
        self.events.push(Events::ToggleCutsceneBlackBars);
        self.values.push(toggle as i32 as f32);
        self.str_values.push("".to_string());
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct SelectionState {
    pub bone_ids: Vec<i32>,
    pub tex_ids: Vec<i32>,
    pub style_id: i32,
    pub bind: i32,
    pub anim: usize,
    pub anim_frame: i32,
    pub vert_ids: Vec<usize>,
    pub hovering_vert_id: i32,
    pub hovering_tri_dur: i32,
    pub hovering_line_dur: i32,
    pub hovering_bone_id: i32,
}

impl SelectionState {
    pub fn init() -> Self {
        Self {
            anim: usize::MAX,
            anim_frame: -1,
            vert_ids: vec![],
            style_id: -1,
            bind: -1,
            hovering_vert_id: -1,
            hovering_bone_id: -1,
            ..Default::default()
        }
    }

    pub fn only_root_bones(&self, bones: &Vec<Bone>) -> Vec<i32> {
        let mut c_bone_ids = self.bone_ids.clone();
        c_bone_ids.retain(|id| {
            let bone = bones.iter().find(|b| b.id == *id);
            if bone == None {
                return false;
            }
            !self.bone_ids.contains(&bone.unwrap().parent_id)
        });
        c_bone_ids
    }

    // Returns the first selected bone ID, or -1 if there's none.
    pub fn sel_bone(&self) -> i32 {
        if self.bone_ids.len() > 0 {
            self.bone_ids[0]
        } else {
            -1
        }
    }
}

// Each armature tab stores this data individually.
#[derive(Clone, Default, PartialEq)]
pub struct ArmatureTab {
    pub armature: Armature,
    pub undo_states: UndoStates,
    pub selections: SelectionState,
    pub camera: Camera,
    pub bone_buffer: RenderBuffer,
}

impl ArmatureTab {
    pub fn new_undo_bone(&mut self, bone_id: i32) {
        let bones = &self.armature.bones;
        self.undo_states.undo_actions.push(Action {
            action: ActionType::Bone,
            bones: vec![bones.iter().find(|b| b.id == bone_id).unwrap().clone()],
            ..Default::default()
        });
    }

    pub fn new_undo_anim(&mut self, anim_idx: usize) {
        self.undo_states.undo_actions.push(Action {
            action: ActionType::Animation,
            animations: vec![self.armature.animations[anim_idx].clone()],
            ..Default::default()
        });
    }

    pub fn new_undo_style(&mut self, style_id: i32) {
        let styles = &self.armature.styles;
        self.undo_states.undo_actions.push(Action {
            action: ActionType::Style,
            styles: vec![styles.iter().find(|s| s.id == style_id).unwrap().clone()],
            ..Default::default()
        });
    }

    pub fn new_undo_bones(&mut self) {
        self.undo_states.undo_actions.push(Action {
            action: ActionType::Bones,
            bones: self.armature.bones.clone(),
            ..Default::default()
        });
    }

    pub fn new_undo_anims(&mut self) {
        self.undo_states.undo_actions.push(Action {
            action: ActionType::Animations,
            animations: self.armature.animations.clone(),
            ..Default::default()
        });
    }

    pub fn new_undo_styles(&mut self) {
        self.undo_states.undo_actions.push(Action {
            action: ActionType::Styles,
            styles: self.armature.styles.clone(),
            ..Default::default()
        });
    }

    pub fn new_undo_armature(&mut self) {
        self.undo_states.undo_actions.push(Action {
            action: ActionType::Armature,
            armatures: vec![self.armature.clone()],
            ..Default::default()
        });
    }

    pub fn sel_style(&self) -> Option<&Style> {
        let styles = &self.armature.styles;
        styles.iter().find(|s| s.id == self.selections.style_id)
    }

    pub fn sel_style_mut(&mut self) -> Option<&mut Style> {
        let styles = &mut self.armature.styles;
        styles.iter_mut().find(|s| s.id == self.selections.style_id)
    }

    // return selected bone based on first bone_ids
    pub fn sel_bone(&self) -> Option<&Bone> {
        if self.selections.bone_ids.len() > 0 {
            let id = self.selections.sel_bone();
            if let Some(bone) = self.armature.bones.iter().find(|bone| bone.id == id) {
                return Some(bone);
            } else if self.armature.bones.len() > 0 {
                // safeguard: select first bone
                return Some(&self.armature.bones[0]);
            }
        }
        None
    }

    pub fn sel_bone_mut(&mut self) -> Option<&mut Bone> {
        if self.selections.bone_ids.len() > 0 {
            let id = self.selections.sel_bone();
            let has_bone = self.armature.bones.iter().find(|bone| bone.id == id) != None;
            if has_bone {
                return self.armature.bones.iter_mut().find(|bone| bone.id == id);
            } else if self.armature.bones.len() > 0 {
                // safeguard: select first bone
                return Some(&mut self.armature.bones[0]);
            }
        }
        None
    }

    pub fn sel_anim(&self) -> Option<&Animation> {
        if self.selections.anim > self.armature.animations.len() {
            return None;
        }
        Some(&self.armature.animations[self.selections.anim as usize])
    }

    pub fn sel_anim_mut(&mut self) -> Option<&mut Animation> {
        if self.selections.anim > self.armature.animations.len() {
            return None;
        }
        Some(&mut self.armature.animations[self.selections.anim as usize])
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize, PartialEq, Clone)]
#[serde(default)]
pub struct CutsceneArmature {
    pub id: i32,
    pub name: String,
    pub filename: String,
    pub pos: Vec2,
    pub scale: Vec2,
    pub styles: Vec<usize>,
    #[serde(default = "default_neg_one")]
    pub playing_anim: i32,

    #[serde(skip_serializing_if = "is_f32_neg")]
    pub zoom: f32,

    // Since armatures are referenced via index and they can be duplicated
    // in a cutscene, they need to keep their own bone states.
    #[serde(skip)]
    pub animated_bones: Vec<Bone>,

    #[serde(skip_deserializing)]
    pub init_pos: Vec2,

    #[serde(skip)]
    pub anim_zoom: f32,
    #[serde(skip)]
    pub anim_pos: Vec2,
    #[serde(skip)]
    pub anim_scale: Vec2,
    #[serde(skip)]
    pub anim_playing_anim: i32,

    #[serde(skip)]
    pub bone_buffer: RenderBuffer,
    #[serde(skip)]
    pub arm_idx: i32,
}

impl CutsceneArmature {
    pub fn animate_smooth_bones(
        &mut self,
        src_arm: &Armature,
        anim_idx: usize,
        anim_frame: i32,
        smooth_frames: i32,
    ) {
        let anim_bones = src_arm.get_animated_bones(anim_idx, anim_frame);

        macro_rules! interp {
            ($self_field:expr, $anim_field:expr) => {
                $self_field = utils::interp(
                    anim_frame,
                    smooth_frames,
                    $self_field,
                    $anim_field,
                    Vec2::new(0.333, 0.333),
                    Vec2::new(0.666, 0.666),
                )
            };
        }

        for b in 0..self.animated_bones.len() {
            interp!(self.animated_bones[b].pos.x, anim_bones[b].pos.x);
            interp!(self.animated_bones[b].pos.y, anim_bones[b].pos.y);
            interp!(self.animated_bones[b].scale.x, anim_bones[b].scale.x);
            interp!(self.animated_bones[b].scale.y, anim_bones[b].scale.y);
            self.animated_bones[b].tex = anim_bones[b].tex.clone();
        }
    }
}

impl AnimListElement for CutsceneArmature {
    fn id(&self) -> i32 {
        self.id
    }

    fn name(&self) -> &String {
        &self.name
    }

    fn anim_folded(&self) -> bool {
        false
    }

    fn is_bone() -> bool {
        true
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct Cutscene {
    pub armatures: Vec<CutsceneArmature>,
    pub animation: Animation,
    pub clear_color: Color,

    #[serde(skip)]
    pub undo_states: UndoStates,
    #[serde(skip)]
    pub animating: bool,
    #[serde(skip)]
    pub open: bool,
    #[serde(skip)]
    pub stage: bool,
    #[serde(skip)]
    pub boundaries: bool,
    #[serde(skip)]
    pub black_bars: bool,
    #[serde(skip)]
    pub editor_camera: Camera,
    #[serde(skip)]
    pub sel_arm_idx: i32,
    #[serde(skip)]
    pub sel_anim_frame: i32,
}

impl Cutscene {
    // camera is always the first armature
    pub fn cam(&self) -> &CutsceneArmature {
        &self.armatures[0]
    }
    pub fn sel_cam(&self) -> bool {
        self.sel_arm_idx == 0
    }

    pub fn sel_arm(&self) -> Option<&CutsceneArmature> {
        self.armatures.get(self.sel_arm_idx as usize)
    }

    pub fn sel_arm_mut(&mut self) -> Option<&mut CutsceneArmature> {
        self.armatures.get_mut(self.sel_arm_idx as usize)
    }

    pub fn arm_mut(&mut self, id: i32) -> Option<&mut CutsceneArmature> {
        self.armatures.iter_mut().find(|a| a.id == id)
    }

    pub fn animate(&mut self, tabs: &Vec<ArmatureTab>) {
        if !self.animating || self.animation.keyframes.len() == 0 {
            // armature isn't being animated - reset to scene fields
            for arm in &mut self.armatures {
                if arm.arm_idx != -1 {
                    arm.animated_bones = tabs[arm.arm_idx as usize].armature.bones.clone();
                }
                arm.anim_pos = arm.pos;
                arm.anim_scale = arm.scale;
                arm.anim_zoom = arm.zoom;
                arm.anim_playing_anim = arm.playing_anim;
            }
            return;
        }

        let frame = if self.animation.is_playing() {
            self.animation.get_frame()
        } else {
            self.sel_anim_frame
        };

        type AE = AnimElement;
        let kfs = &self.animation.keyframes;
        for arm in &mut self.armatures {
            macro_rules! prev_frame {
                ($element:expr, $default:expr) => {{
                    let prev = utils::get_prev_frame(frame, kfs, arm.id, &$element);
                    if prev != usize::MAX {
                        self.animation.keyframes[prev].value
                    } else {
                        $default as f32
                    }
                }};
            }

            let anim = &self.animation;
            arm.anim_pos.x = anim.interpolate_keyframes(arm.id, AE::PositionX, arm.pos.x, frame);
            arm.anim_pos.y = anim.interpolate_keyframes(arm.id, AE::PositionY, arm.pos.y, frame);
            arm.anim_scale.x = anim.interpolate_keyframes(arm.id, AE::ScaleX, arm.scale.x, frame);
            arm.anim_scale.y = anim.interpolate_keyframes(arm.id, AE::ScaleY, arm.scale.y, frame);
            arm.anim_zoom = anim.interpolate_keyframes(arm.id, AE::Zindex, arm.zoom, frame);

            // processing currently playing animation
            let pa = AE::PlayingAnim;
            arm.anim_playing_anim = prev_frame!(pa, arm.playing_anim) as i32;
            if arm.anim_playing_anim != -1 {
                let init_frame = kfs[utils::get_prev_frame(frame, kfs, arm.id, &pa)].frame;
                let playing_frame = frame - init_frame as i32;
                if let Some(tab) = tabs.get(arm.arm_idx as usize) {
                    let anim_idx = arm.anim_playing_anim as usize;
                    arm.animate_smooth_bones(&tab.armature, anim_idx, playing_frame, 10);
                }
            }
        }
        self.animation.check_reset_elapsed();
    }

    pub fn set_arm_idx(&mut self, tabs: &Vec<ArmatureTab>) {
        for scenearm in &mut self.armatures {
            let name = &scenearm.filename;
            if let Some(idx) = tabs.iter().position(|tab| tab.armature.filename() == *name) {
                scenearm.arm_idx = idx as i32
            } else {
                scenearm.arm_idx = -1;
            }
        }
    }

    pub fn new_undo_scene_arms(&mut self) {
        self.undo_states.undo_actions.push(Action {
            action: ActionType::SceneArms,
            scene_arms: self.armatures.clone(),
            ..Default::default()
        });
    }
}

#[derive(Default)]
pub struct Shared {
    pub tabs: Vec<ArmatureTab>,
    pub cutscene: Cutscene,

    pub input: InputStates,
    pub ui: Ui,
    pub renderer: Renderer,
    pub events: EventState,
    pub edit_mode: EditMode,
    pub config: Config,
    pub copy_buffer: CopyBuffer,
    pub last_autosave: f32,
    pub screenshot_res: Vec2,

    // buffered armature from imported PSD
    pub psd_armature: Armature,
}

impl Shared {
    pub fn sel_tab(&self) -> &ArmatureTab {
        &self.tabs[self.ui.sel_tab]
    }

    pub fn sel_tab_mut(&mut self) -> &mut ArmatureTab {
        &mut self.tabs[self.ui.sel_tab]
    }
}

// generate non-clashing id
pub fn generate_id(ids: Vec<i32>) -> i32 {
    let mut idx = 0;
    while idx == does_id_exist(idx, ids.clone()) {
        idx += 1;
    }
    return idx;
}

fn does_id_exist(id: i32, ids: Vec<i32>) -> i32 {
    for this_id in ids {
        if this_id == id {
            return id;
        }
    }
    return -1;
}

// serde stuff

fn default_neg_one() -> i32 {
    -1
}

fn default_one() -> f32 {
    1.
}

fn default_scale() -> Vec2 {
    Vec2::new(1., 1.)
}

fn gridline_default() -> i32 {
    500
}

fn default_tint() -> TintColor {
    TintColor::new(1., 1., 1., 1.)
}

fn default_0_alpha() -> Color {
    Color::new(0, 0, 0, 0)
}

fn is_max(value: &f32) -> bool {
    *value == f32::MAX
}

fn is_color_empty(value: &Color) -> bool {
    *value == Color::new(0, 0, 0, 0)
}

fn are_verts_empty(value: &Vec<Vertex>) -> bool {
    *value == vec![]
}

fn are_indices_empty<T: std::cmp::PartialEq<Vec<u32>>>(value: &T) -> bool {
    *value == vec![]
}

fn are_weights_empty<T: std::cmp::PartialEq<Vec<BoneBind>>>(value: &T) -> bool {
    *value == vec![]
}

fn are_anims_empty(value: &Vec<Animation>) -> bool {
    *value == vec![]
}

fn is_i32_empty(value: &Vec<i32>) -> bool {
    value.len() == 0
}

fn is_str_empty(value: &String) -> bool {
    value == ""
}

fn no_constraints(value: &JointConstraint) -> bool {
    *value == JointConstraint::Skip
}

fn no_ik_mode(value: &InverseKinematicsMode) -> bool {
    *value == InverseKinematicsMode::Skip
}

fn is_false(value: &bool) -> bool {
    *value == false
}

fn is_vec2_max(value: &Vec2) -> bool {
    *value == Vec2::new(f32::MAX, f32::MAX)
}

fn is_f32_neg(value: &f32) -> bool {
    *value == -1.
}

pub fn f32_as_bool(value: f32) -> bool {
    value == 1.
}

pub fn default_armature_split() -> f32 {
    0.5
}

pub fn default_true() -> bool {
    true
}

pub fn default_render_options() -> RenderOptions {
    RenderOptions {
        textures: true,
        points: true,
        kites: true,
        meshes: false,
        rects: false,
    }
}

pub fn bool_as_f32(value: bool) -> f32 {
    if value {
        1.
    } else {
        0.
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn config_path() -> std::path::PathBuf {
    directories_next::ProjectDirs::from("com", "retropaint", "skelform")
        .map(|proj_dirs| proj_dirs.data_dir().join("config.json"))
        .unwrap()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn color_path() -> std::path::PathBuf {
    directories_next::ProjectDirs::from("com", "retropaint", "skelform")
        .map(|proj_dirs| proj_dirs.data_dir().join("colors.json"))
        .unwrap()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn keys_path() -> std::path::PathBuf {
    directories_next::ProjectDirs::from("com", "retropaint", "skelform")
        .map(|proj_dirs| proj_dirs.data_dir().join("keys.json"))
        .unwrap()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn recents_path() -> std::path::PathBuf {
    directories_next::ProjectDirs::from("com", "retropaint", "skelform")
        .map(|proj_dirs| proj_dirs.data_dir().join("recent_files.json"))
        .unwrap()
}
