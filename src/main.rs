#![windows_subsystem = "windows"]

use global_hotkey::hotkey::{Code, HotKey, Modifiers};

use skelform_lib::{shared::*, utils};

#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;
#[cfg(target_arch = "wasm32")]
pub use web_time::Instant;

pub const CRASHLOG_END: &str = "###";

#[cfg(feature = "dhat")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn main() -> Result<(), winit::error::EventLoopError> {
    #[cfg(feature = "dhat")]
    let _profiler = dhat::Profiler::new_heap();

    // set up panic hooks, for crash logs and the like
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::set_var("RUST_BACKTRACE", "1");
    }
    #[cfg(all(not(debug_assertions), not(target_arch = "wasm32")))]
    install_panic_handler();
    #[cfg(target_arch = "wasm32")]
    {
        std::panic::set_hook(Box::new(console_error_panic_hook::hook));
        console_log::init().expect("Failed to initialize logger!");
    }

    // setup default values for shared values
    let mut app = skelform_lib::App::default();
    app.last_action_time = Some(Instant::now());
    init_shared(&mut app.shared);

    // open 'SkelForm has crashed' modal if there's an untagged crash log
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(does) = fs::exists(utils::crashlog_file()) {
        if does {
            let contents = fs::read_to_string(utils::crashlog_file()).unwrap();
            let last_line = contents.lines().last().map(|s| s.to_string()).unwrap();
            if last_line != CRASHLOG_END {
                app.shared
                    .events
                    .open_polar_modal(PolarId::OpenCrashlog, app.shared.ui.loc("crashed"));
            }
        }
    }

    // tag crashlog to indicate it's been read
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = std::fs::OpenOptions::new()
            .append(true)
            .open(utils::crashlog_file());
        if let Ok(mut f) = file {
            let contents = fs::read_to_string(utils::crashlog_file()).unwrap();
            let last_line = contents.lines().last().map(|s| s.to_string()).unwrap();
            if last_line != CRASHLOG_END {
                writeln!(&mut f, "{}", CRASHLOG_END).unwrap();
            }
        }
    }

    // load startup.json, but only if no args were given
    let startup: Startup;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();
        if args.len() == 1 {
            let bytes = include_bytes!("../assets/startup.json").as_slice();
            startup = serde_json::from_slice(bytes).unwrap();
        } else {
            startup = Startup::default();
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let bytes = include_bytes!("../assets/startup.json").as_slice();
        startup = serde_json::from_slice(bytes).unwrap();
    }
    app.shared.ui.startup = startup;

    // CLI arguments
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();

        // load .skf based on first arg
        if args.len() > 1 {
            let arg = &args[1].to_string();
            if arg == "autosave" {
                // load autosave if arg is "autosave"
                let mut buf = PathBuf::new();
                buf.push(config_path().parent().unwrap().join("autosave.skf"));
                *app.shared.ui.file_paths.lock().unwrap() = vec![buf];
                *app.shared.ui.file_type.lock().unwrap() = ImportedFileType::Other;
            } else {
                // attempt to load specified skf file
                let mut buf = PathBuf::new();
                buf.push(arg);
                *app.shared.ui.file_paths.lock().unwrap() = vec![buf];
                *app.shared.ui.file_type.lock().unwrap() = ImportedFileType::Other;
            }
        }
    }

    let event_loop = winit::event_loop::EventLoop::builder().build()?;
    event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait);

    // initialize system shortcuts, to be intercepted later
    // eg; Cmd+Q on MacOS is intercepted to show the 'unsaved changes' modal instead of quitting immediately
    app.shared.input.hotkey_manager = Some(global_hotkey::GlobalHotKeyManager::new().unwrap());
    app.shared.input.mod_q = Some(HotKey::new(Some(Modifiers::SUPER), Code::KeyQ));
    app.shared.input.mod_w = Some(HotKey::new(Some(Modifiers::SUPER), Code::KeyW));

    event_loop.run_app(&mut app)
}

fn init_shared(shared: &mut Shared) {
    shared.ui.timeline_zoom = 1.;
    shared.ui.dragged_keyframe = Keyframe {
        frame: -1,
        ..Default::default()
    };
    shared.ui.scale = 1.;
    shared.ui.context_menu.close();
    shared.ui.hovering_tex = -1;
    shared.screenshot_res = Vec2::new(128., 128.);
    shared.ui.sprite_size = Vec2::new(128., 128.);
    shared.ui.sprites_per_row = 4;
    shared.ui.dragging_slice = usize::MAX;
    shared.edit_mode.export_exclude_ik = true;
    shared.ui.can_quit = true;
    shared.edit_mode.onion_layers = false;
    shared.ui.tracing_gap = 25.;
    shared.ui.tracing_padding = 50.;
    shared.ui.use_fallback = true;
    shared.ui.scale = shared.config.ui_scale;
    shared.ui.export_style_id = usize::MAX;
    shared.renderer.clicked_vert_id = -1;
    shared.ui.first_startup = true;
    shared.ui.adjusting_anim_speed = -999.;
    shared.edit_mode.armature_split = 0.5;

    shared.cutscene = Cutscene {
        clear_color: Color::new(100, 100, 100, 100),
        sel_arm_idx: -1,
        boundaries: true,
        black_bars: true,
        editor_camera: Camera {
            zoom: 2000.,
            ..Default::default()
        },
        armatures: vec![CutsceneArmature {
            id: 0,
            name: "Camera".to_string(),
            filename: "$camera".to_string(),
            playing_anim: -1,
            scale: Vec2::new(1920., 1080.),
            zoom: 1.,
            ..Default::default()
        }],
        animation: Animation {
            fps: 60,
            name: "Cutscene".to_string(),
            ..Default::default()
        },
        ..Default::default()
    };

    shared.tabs.push(ArmatureTab {
        armature: Armature::default(),
        undo_states: UndoStates::default(),
        selections: SelectionState::init(),
        camera: Camera::default(),
        bone_buffer: RenderBuffer::default(),
    });

    shared.ui.video_clear_bg = shared.config.colors.background;
    shared.ui.exporting_video_type = ExportVideoType::Mp4;
    shared.ui.exporting_anims = vec![];
    #[cfg(not(target_arch = "wasm32"))]
    for anim in &mut shared.ui.exporting_anims {
        *anim = true;
    }
    shared.ui.anim_cycles = 1;
    shared.ui.scene_res_quality = 1.;

    #[cfg(not(target_arch = "wasm32"))]
    {
        match std::fs::exists(utils::bin_path().join("dev-docs")) {
            Ok(_) => shared.ui.local_doc_url = utils::bin_path().to_str().unwrap().to_string(),
            _ => {}
        }

        // import config files
        if let Ok(data) = serde_json::from_str(&utils::config_str()) {
            shared.config = data;
        }
        if let Ok(data) = serde_json::from_str(&utils::color_str()) {
            shared.config.colors = data;
        }
        if let Ok(data) = serde_json::from_str(&utils::config_keys_str()) {
            shared.config.keys = data;
        }
        utils::save_config(&shared.config);
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Ok(data) = serde_json::from_str(&utils::config_str()) {
            shared.config = data;
        }
        utils::save_config(&shared.config);
        // prevents calling utils::bin_path (crashes on web)
        shared.ui.use_system_ffmpeg = true;
    }

    if !shared.config.skip_startup {
        shared.ui.startup_window = true;
    }

    // if this were false, the first click would always
    // be considered non-UI
    shared.sel_tab_mut().camera.on_ui = true;

    // initialize files to show on startup
    #[cfg(not(target_arch = "wasm32"))]
    if recents_path().exists() {
        let mut str = String::new();
        std::fs::File::open(&recents_path())
            .unwrap()
            .read_to_string(&mut str)
            .unwrap();
        shared.ui.recent_file_paths = serde_json::from_str(&str).unwrap();
    }

    // initialize languages
    let bytes = include_bytes!("../assets/i18n/en.json").as_slice();
    let en: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    shared.ui.init_default_lang(en);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn install_panic_handler() {
    std::panic::set_hook(Box::new(|panic_info| {
        // print error message and file loc to console
        eprintln!("{}", panic_info);

        // write error and backtrace to log file
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(utils::crashlog_file())
        {
            let _ = writeln!(file, "Panic: {panic_info}");
            let bt = std::backtrace::Backtrace::force_capture();
            let _ = writeln!(file, "{bt}");
        }
    }));
}
