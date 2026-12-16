//! Isolated set of helper functions.

use crate::*;

#[cfg(target_arch = "wasm32")]
mod web {
    pub use image::GenericImage;
    pub use wasm_bindgen::prelude::wasm_bindgen;
    pub use web_sys::*;
    pub use zip::write::FileOptions;
}
use image::buffer::ConvertBuffer;
use image::{RgbImage, Rgba, RgbaImage};
use max_rects::packing_box::PackingBox;
use renderer::construction;
use warnings::check_warnings;
#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(not(target_arch = "wasm32"))]
use image::{GenericImage, ImageEncoder};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;
use std::{collections::HashMap, path::PathBuf};
use wgpu::Queue;
use zip::read::ZipFile;

use std::io::{Read, Write};

/// Convert a point from screen to world space.
pub fn screen_to_world_space(pos: Vec2, window: Vec2) -> Vec2 {
    let aspect_ratio = window.x / window.y;
    Vec2 {
        x: (-1. + (pos.x / window.x as f32 * 2.)) * aspect_ratio,
        y: -(-1. + (pos.y / window.y as f32 * 2.)),
    }
}

/// Rotate a point via rotation matrix.
pub fn rotate(point: &Vec2, rot: f32) -> Vec2 {
    Vec2 {
        x: point.x * rot.cos() - point.y * rot.sin(),
        y: point.x * rot.sin() + point.y * rot.cos(),
    }
}

/// Check if a point is in a rectangle (formed by vertices).
pub fn in_bounding_box(
    point: &Vec2,
    verts: &Vec<Vertex>,
    window_size: &Vec2,
) -> (Vec<Vertex>, bool) {
    // get the bound based on infinitely-long lines
    let mut top = -f32::INFINITY;
    let mut bot = f32::INFINITY;
    let mut left = f32::INFINITY;
    let mut right = -f32::INFINITY;
    for v in verts {
        left = f32::min(left, v.pos.x);
        right = f32::max(right, v.pos.x);
        bot = f32::min(bot, v.pos.y);
        top = f32::max(top, v.pos.y);
    }

    #[rustfmt::skip]
    let vertices: Vec<Vertex> = vec![
        Vertex { pos: Vec2::new(right, top), uv: Vec2::new(1., 0.), ..Default::default() },
        Vertex { pos: Vec2::new(left, top),  uv: Vec2::new(0., 1.), ..Default::default() },
        Vertex { pos: Vec2::new(left, bot),  uv: Vec2::new(0., 0.), ..Default::default() },
        Vertex { pos: Vec2::new(right, bot), uv: Vec2::new(1., 1.), ..Default::default() }
    ];

    // convert bound positions to screen space
    let half = Vec2 {
        x: window_size.x / 2.,
        y: window_size.y / 2.,
    };
    top = half.y - (half.y * top);
    bot = half.y - (half.y * bot);
    left = half.x + (half.x * left);
    right = half.x + (half.x * right);

    // finally, check if point is inside
    (
        vertices,
        point.y > top && point.y < bot && point.x > left && point.x < right,
    )
}

pub fn to_vec2(f: f32) -> Vec2 {
    Vec2::new(f, f)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_save_dialog(
    file_path: &Arc<Mutex<Vec<PathBuf>>>,
    saving: &Arc<Mutex<Saving>>,
    save_result: Saving,
) {
    let filepath = Arc::clone(&file_path);
    let csaving = Arc::clone(&saving);
    let (ext, name) = match save_result {
        Saving::Exporting => ("skfe", "SkelForm Armature"),
        Saving::Spritesheet => ("zip", "Sprites/Spritesheet"),
        Saving::Video => ("", "Video"),
        _ => ("skf", "SkelForm Armature"),
    };
    std::thread::spawn(move || {
        let task = rfd::FileDialog::new().add_filter(name, &[ext]).save_file();
        if task == None {
            return;
        }
        *filepath.lock().unwrap() = vec![task.unwrap()];
        *csaving.lock().unwrap() = save_result
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_style_dialog(file_path: &Arc<Mutex<PathBuf>>) {
    let filepath = Arc::clone(&file_path);
    std::thread::spawn(move || {
        let task = rfd::FileDialog::new()
            .add_filter("test", &["zip"])
            .save_file();
        if task == None {
            return;
        }
        *filepath.lock().unwrap() = task.unwrap();
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_import_dialog(
    file_path: &Arc<Mutex<Vec<PathBuf>>>,
    file_type: &Arc<Mutex<ImportedFileType>>,
) {
    let filepath = Arc::clone(&file_path);
    let filetype = Arc::clone(&file_type);
    std::thread::spawn(move || {
        let task = rfd::FileDialog::new()
            .add_filter("SkelForm file", &["skf", "skfe", "skf~"])
            .add_filter("Shockwave Flash file", &["swf"])
            .add_filter("Photoshop Document", &["psd"])
            .pick_file();
        if task == None {
            return;
        }
        *filepath.lock().unwrap() = vec![task.unwrap()];
        *filetype.lock().unwrap() = ImportedFileType::Other;
    });
}

#[cfg(target_arch = "wasm32")]
pub fn save_web(armature: &Armature, camera: &Camera, edit_mode: &EditMode, save_result: Saving) {
    let mut png_bufs = vec![];
    let mut sizes = vec![];
    let mut carmature = armature.clone();

    if carmature.styles.len() > 0 && carmature.styles[0].textures.len() > 0 {
        (png_bufs, sizes) = utils::create_tex_sheet(&mut carmature, edit_mode);
    }

    let (armatures_json, editor_json) =
        prepare_files(&carmature, camera.clone(), sizes.clone(), edit_mode);

    // create zip file
    let mut buf: Vec<u8> = Vec::new();
    let cursor = std::io::Cursor::new(&mut buf);
    let mut zip = zip::ZipWriter::new(cursor);

    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

    // save armature json and texture image
    zip.start_file("armature.json", options).unwrap();
    zip.write(armatures_json.as_bytes()).unwrap();
    zip.start_file("editor.json", options).unwrap();
    zip.write(editor_json.as_bytes()).unwrap();
    zip.start_file("readme.md", options.clone()).unwrap();
    zip.write(include_bytes!("../assets/skf_readme.md"))
        .unwrap();
    let atlas_ext = match edit_mode.export_img_format {
        ExportImgFormat::PNG => ".png",
        ExportImgFormat::JPG => ".jpg",
    };
    for i in 0..png_bufs.len() {
        let name = format!("atlas{}{}", i.to_string(), atlas_ext);
        zip.start_file(name, options.clone()).unwrap();
        zip.write(&png_bufs[i]).unwrap();
    }

    let bytes = zip.finish().unwrap().into_inner().to_vec();
    downloadZip(bytes, save_result.to_string());
}

// process spritesheet buffers, to be used later
pub fn render_spritesheets(
    tab: &ArmatureTab,
    shared_ui: &mut shared::Ui,
    backend: &BackendRenderer,
    renderer: &Renderer,
) {
    shared_ui.rendered_spritesheets = vec![];

    // get the biggest animation's boundaries, if global_bounds is true
    let mut left_top = Vec2::new(f32::MAX, -f32::MAX);
    let mut right_bot = Vec2::new(-f32::MAX, f32::MAX);
    if shared_ui.export_global_bounds {
        for a in 0..tab.armature.animations.len() {
            let anim = &tab.armature.animations[a];
            let last_frame = if let Some(kf) = anim.keyframes.last() {
                kf.frame + 1
            } else {
                1
            };
            let all_frames = last_frame * shared_ui.anim_cycles;
            let mut new_arm = tab.armature.clone();
            for f in 0..all_frames {
                new_arm.bones = new_arm.get_animated_bones(a, f % last_frame);
                let (lt, br) = renderer::get_sprite_boundary(&new_arm, &tab.camera);
                left_top = Vec2::new(left_top.x.min(lt.x), left_top.y.max(lt.y));
                right_bot = Vec2::new(right_bot.x.max(br.x), right_bot.y.min(br.y));
            }
        }
    }

    let mut spritesheet_idx = 0;
    for a in 0..tab.armature.animations.len() {
        if !shared_ui.exporting_anims[a] {
            continue;
        }
        shared_ui.rendered_spritesheets.push(vec![]);
        let anim = &tab.armature.animations[a];
        let last_frame = if let Some(kf) = anim.keyframes.last() {
            kf.frame + 1
        } else {
            1
        };
        let all_frames = last_frame * shared_ui.anim_cycles;
        let mut new_arm = tab.armature.clone();

        // get maximum boundary of this animation alone, if global_bounds is false
        if !shared_ui.export_global_bounds {
            left_top = Vec2::new(f32::MAX, -f32::MAX);
            right_bot = Vec2::new(-f32::MAX, f32::MAX);
            for f in 0..all_frames {
                new_arm.bones = new_arm.get_animated_bones(a, f % last_frame);
                let (lt, br) = renderer::get_sprite_boundary(&new_arm, &tab.camera);
                left_top = Vec2::new(left_top.x.min(lt.x), left_top.y.max(lt.y));
                right_bot = Vec2::new(right_bot.x.max(br.x), right_bot.y.min(br.y));
            }
        }

        // adjust camera to the biggest boundary
        let mut cam = tab.camera.clone();
        cam.pos = (left_top + right_bot) / 2.;
        println!("{} {}", left_top, right_bot);
        // cam will zoom out until it gets the farthest boundary
        cam.zoom = (right_bot.x - cam.pos.x)
            .abs()
            .max(cam.pos.y - right_bot.y)
            .abs()
            .max(left_top.y - cam.pos.y)
            .abs()
            .max(cam.pos.x - left_top.x)
            .abs();

        // take screenshots of each frame
        for f in 0..all_frames {
            // skip this frame if export_only_keyframes is enabled, and this frame is empty
            if shared_ui.export_only_keyframes {
                if anim.keyframes.iter().find(|kf| kf.frame == f) == None {
                    continue;
                }
            }

            new_arm.bones = new_arm.get_animated_bones(a, f % last_frame);
            new_arm.animated_bones = Some(new_arm.bones.clone());

            // initialize non-mesh bone verts and indices
            for b in 0..new_arm.bones.len() {
                let tex = new_arm.anim_tex_of(new_arm.bones[b].id);
                if tex != None && !new_arm.bones[b].verts_edited {
                    let size = tex.unwrap().size;
                    let bone = &mut new_arm.bones[b];
                    (bone.vertices, bone.indices) = renderer::create_tex_rect(&size);
                    let bone = &mut new_arm.animated_bones.as_mut().unwrap()[b];
                    (bone.vertices, bone.indices) = renderer::create_tex_rect(&size);
                    bone.set_editing_vertices(false);
                }
            }

            let frames = &mut shared_ui.rendered_spritesheets[spritesheet_idx];
            let clear = &shared_ui.video_clear_bg;
            let mapped = &mut shared_ui.mapped_frames;
            let size = shared_ui.sprite_size;
            backend.take_screenshot(size, &mut new_arm, &cam, clear, frames, mapped, renderer);
        }

        spritesheet_idx += 1;
    }
}

// take the buffered spritesheets and encode them to be saveable as images
pub fn encode_spritesheets(
    armature: &Armature,
    shared_ui: &mut shared::Ui,
    backend: &BackendRenderer,
) -> Vec<Vec<u8>> {
    let mut bufs = vec![];

    let mut idx = 0;
    for a in 0..armature.animations.len() {
        if !shared_ui.exporting_anims[a] {
            continue;
        }
        let spritesheet = &shared_ui.rendered_spritesheets[idx];

        // setup sheet size
        let mut rows: f32 = spritesheet.len() as f32 / shared_ui.sprites_per_row as f32;
        // add 1 row if it doesn't end up as an integer
        rows = if rows % 1 as f32 == 0 as f32 {
            rows.floor()
        } else {
            rows.floor() + 1.
        };

        let sprites_per_row = if rows == 1. {
            // clamp sprites per row to the sprite count if it's just 1 row
            shared_ui.sprites_per_row.min(spritesheet.len() as i32)
        } else {
            shared_ui.sprites_per_row
        };
        let sheet_size = Vec2::new(
            shared_ui.sprite_size.x * sprites_per_row as f32 + 1.,
            shared_ui.sprite_size.y * rows as f32 + 1.,
        );

        // copy frames into sheet
        let mut sheet = image::RgbaImage::new(sheet_size.x as u32, sheet_size.y as u32);
        let mut column = 0;
        let mut height = 0;
        for (_, sprite) in shared_ui.rendered_spritesheets[idx].iter().enumerate() {
            if column >= shared_ui.sprites_per_row as u32 {
                height += shared_ui.sprite_size.y as u32;
                column = 0;
            }
            let size = shared_ui.sprite_size;
            let img = utils::process_screenshot(
                &sprite.buffer,
                &backend.gpu.device,
                backend.gpu.surface_format,
                size,
            );
            let new_img = image::load_from_memory(&img).unwrap();
            let width = column * shared_ui.sprite_size.x as u32;
            sheet.copy_from(&new_img, width, height).unwrap();
            column += 1;
        }

        // encode sheet into png
        let mut png_buf = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png_buf);
        let rgba8 = image::ExtendedColorType::Rgba8;
        encoder
            .write_image(sheet.as_raw(), sheet.width(), sheet.height(), rgba8)
            .unwrap();

        bufs.push(png_buf);
        idx += 1;
    }

    bufs
}

pub fn encode_sequence(
    armature: &Armature,
    shared_ui: &mut shared::Ui,
    backend: &BackendRenderer,
) -> Vec<Vec<Vec<u8>>> {
    let mut bufs = vec![];

    let mut idx = 0;
    for a in 0..armature.animations.len() {
        if !shared_ui.exporting_anims[a] {
            continue;
        }

        bufs.push(vec![]);

        for (_, sprite) in shared_ui.rendered_spritesheets[idx].iter().enumerate() {
            let img = utils::process_screenshot(
                &sprite.buffer,
                &backend.gpu.device,
                backend.gpu.surface_format,
                shared_ui.sprite_size,
            );
            let new_img = image::load_from_memory(&img).unwrap();

            let mut png_buf = Vec::new();
            let encoder = image::codecs::png::PngEncoder::new(&mut png_buf);

            let rgba8 = image::ExtendedColorType::Rgba8;
            let img_rgba = new_img.as_rgba8().unwrap();
            encoder
                .write_image(img_rgba, new_img.width(), new_img.height(), rgba8)
                .unwrap();

            bufs.last_mut().unwrap().push(png_buf);
        }

        idx += 1;
    }

    bufs
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_native(shared_ui: &mut shared::Ui, path: &Option<PathBuf>) {
    let mut open_dialog = true;
    if *path != None {
        let filename = path.as_ref().unwrap().as_path().file_name().unwrap();
        filename.to_str().unwrap().to_string();
        if filename != "autosave.skf" {
            *shared_ui.file_paths.lock().unwrap() = vec![path.clone().unwrap()];
            *shared_ui.saving.lock().unwrap() = Saving::CustomPath;
            open_dialog = false;
        }
    }
    if open_dialog {
        utils::open_save_dialog(&shared_ui.file_paths, &shared_ui.saving, Saving::CustomPath);
    }
}

pub fn create_tex_sheet(armature: &mut Armature, edit_mode: &EditMode) -> (Vec<Vec<u8>>, Vec<i32>) {
    let mut atlases: Vec<Vec<PackingBox>> = vec![];
    let mut sizes: Vec<i32> = vec![];
    let mut boxes = vec![];
    let max = 2048;

    atlases.push(vec![]);
    sizes.push(0);
    let pad = edit_mode.export_tex_padding;

    for s in 0..armature.styles.len() {
        let mut style_boxes = vec![];

        // add textures to max_rect's bin
        for t in 0..armature.styles[s].textures.len() {
            let tex = &armature.styles[s].textures[t];
            let image = &armature.tex_data(tex).unwrap().image;

            // add padding
            let size = Vec2::new(image.width() as f32 + pad.x, image.height() as f32 + pad.y);

            boxes.push(PackingBox::new(size.x as i32, size.y as i32));
            style_boxes.push(PackingBox::new(size.x as i32, size.y as i32));
        }

        'atlas_maker: loop {
            let first_style_in_atlas = *sizes.last().unwrap() == 0;
            let og_size = sizes.last().unwrap().clone();
            let new_atlas;
            loop {
                // if this is the first style in the atlas, ignore max limit
                if *sizes.last().unwrap() >= max && !first_style_in_atlas {
                    new_atlas = true;
                    break;
                }
                *sizes.last_mut().unwrap() += 128;
                let size = *sizes.last().unwrap();
                let bins = vec![max_rects::bucket::Bucket::new(size - 1, size - 1, 0, 0, 1)];
                let mut problem = max_rects::max_rects::MaxRects::new(boxes.clone(), bins.clone());
                let (placed, _, _) = problem.place();
                if placed.len() == boxes.len() {
                    for tex in &mut armature.styles[s].textures {
                        tex.atlas_idx = atlases.len() as i32 - 1;
                    }
                    *atlases.last_mut().unwrap() = placed;
                    break 'atlas_maker;
                }
            }

            // create new atlas if current is beyond max limit
            if *sizes.last().unwrap() >= max {
                if new_atlas {
                    *sizes.last_mut().unwrap() = og_size;
                }
                atlases.push(vec![]);
                sizes.push(0);

                // since this is a new atlas, keep only this style's textures
                boxes = style_boxes.clone();
            }
        }
    }

    let mut bufs = vec![];
    for i in 0..atlases.len() {
        let mut raw_buf =
            <image::ImageBuffer<image::Rgba<u8>, _>>::new(sizes[i] as u32, sizes[i] as u32);

        for s in 0..armature.styles.len() {
            for t in 0..armature.styles[s].textures.len() {
                let tex = &armature.styles[s].textures[t];

                // skip texture if this not the right atlas
                if tex.atlas_idx != i as i32 {
                    continue;
                }

                // find where this texture was assigned in the atlas
                let p = atlases[i].iter().position(|pl| {
                    pl.width == tex.size.x as i32 + pad.x as i32
                        && pl.height == tex.size.y as i32 + pad.y as i32
                });

                if p == None {
                    continue;
                }

                // where the texture will be positioned
                let offset_x = atlases[i][p.unwrap()].get_coords().0 as u32 + pad.x as u32 / 2;
                let offset_y = atlases[i][p.unwrap()].get_coords().2 as u32 + pad.y as u32 / 2;

                // ensure another tex of the same size won't overwrite this one
                atlases[i].remove(p.unwrap());

                // apply texture image onto atlas
                let img = &armature.tex_data(tex).unwrap().image;
                raw_buf.copy_from(img, offset_x, offset_y).unwrap();

                // save offsets into armature
                armature.styles[s].textures[t].offset = Vec2::new(offset_x as f32, offset_y as f32);
            }
        }

        let mut buf: Vec<u8> = vec![];
        let size = raw_buf.dimensions();

        // encode buffer to provided format
        match edit_mode.export_img_format {
            ExportImgFormat::PNG => {
                let encoder = image::codecs::png::PngEncoder::new(&mut buf);
                let img = image::ColorType::Rgba8.into();
                encoder.write_image(&raw_buf, size.0, size.1, img).unwrap();
            }
            ExportImgFormat::JPG => {
                let mut rgba: RgbaImage = raw_buf.convert();
                for pixel in rgba.pixels_mut() {
                    let [_, _, _, a] = pixel.0;
                    let cc = edit_mode.export_clear_color;
                    if a == 0 {
                        *pixel = Rgba([cc.r, cc.g, cc.b, 0]);
                    }
                }
                let rgb: RgbImage = rgba.convert();
                let encoder = image::codecs::jpeg::JpegEncoder::new(&mut buf);
                let img = image::ColorType::Rgb8.into();
                encoder.write_image(&rgb, size.0, size.1, img).unwrap();
            }
        }

        bufs.push(buf);
    }

    (bufs, sizes)
}

pub fn prepare_files(
    armature: &Armature,
    camera: Camera,
    sizes: Vec<i32>,
    edit_mode: &EditMode,
) -> (String, String) {
    // clone armature and make some edits, then serialize it
    let mut armature_copy = armature.clone();

    // remove keyframes with a frame of -1
    for anim in &mut armature_copy.animations {
        anim.keyframes.retain(|kf| kf.frame != -1);
    }

    // add baked IK keyframes, if enabled
    for a in 0..armature_copy.animations.len() {
        if !edit_mode.export_bake_ik {
            break;
        }
        armature_copy.animations[a].id = a as i32;
        let mut extra_keyframes: Vec<Keyframe> = vec![];
        let mut last_frame_rots: HashMap<i32, f32> = HashMap::new();
        for kf in 0..armature_copy.animations[a].keyframes.len() {
            let keyframe = armature_copy.animations[a].keyframes[kf].clone();
            let bones = &armature_copy.bones;
            let bone = bones.iter().find(|b| b.id == keyframe.bone_id).unwrap();

            let mut bones = armature.bones.iter();
            let root_idx = bones.position(|b| b.ik_family_id != -1 && b.ik_target_id == bone.id);
            if root_idx == None {
                continue;
            }

            let mut anim_arm = armature_copy.clone();
            anim_arm.bones = anim_arm.get_animated_bones(a, keyframe.frame);
            construction(&mut anim_arm.bones);

            let ifd = anim_arm.bones[root_idx.unwrap()].ik_family_id;
            let bones = &mut anim_arm.bones.iter_mut();
            let mut family: Vec<&mut Bone> = bones.filter(|b| b.ik_family_id == ifd).collect();
            for i in 0..family.len() {
                for f in 0..family.len() {
                    if family[f].id == family[i].id {
                        break;
                    }
                    family[i].rot -= family[f].rot;
                }
                if last_frame_rots.contains_key(&family[i].id) {
                    let prev_rot = *last_frame_rots.get(&family[i].id).unwrap();
                    family[i].rot = prev_rot + shortest_angle_delta(prev_rot, family[i].rot);
                    last_frame_rots.remove(&family[i].id);
                }
                last_frame_rots.insert(family[i].id, family[i].rot);

                let ae_rot = AnimElement::Rotation;
                let exists = extra_keyframes.iter().find(|kf| {
                    kf.frame == keyframe.frame && kf.bone_id == family[i].id && kf.element == ae_rot
                });

                if exists == None {
                    extra_keyframes.push(Keyframe {
                        frame: keyframe.frame,
                        bone_id: family[i].id,
                        element: AnimElement::Rotation,
                        value_str: "".to_string(),
                        value: family[i].rot,
                        start_handle: Vec2::new(1. / 3., 0.),
                        end_handle: Vec2::new(1. / 3., 0.),
                        next_kf: -1,
                        label_top: 0.,
                        handle_preset: HandlePreset::Linear,
                        bone_name: family[i].name.clone(),
                    });
                }
            }
        }

        armature_copy.animations[a]
            .keyframes
            .append(&mut extra_keyframes);
        armature_copy.animations[a].sort_keyframes();
    }

    // populate next_kf
    for a in 0..armature_copy.animations.len() {
        for k in 0..armature_copy.animations[a].keyframes.len() {
            let keyframes = armature_copy.animations[a].keyframes.clone();
            let kf = &mut armature_copy.animations[a].keyframes[k];

            // -1 by default
            kf.next_kf = -1;

            // find later keyframe that has the same bone ID and element as this
            if let Some(next) = keyframes.iter().position(|find| {
                find.bone_id == kf.bone_id && find.element == kf.element && find.frame > kf.frame
            }) {
                kf.next_kf = next as i32;
            }
        }
    }

    if edit_mode.export_bake_ik && edit_mode.export_exclude_ik {
        // remove all bones from IK families, if set in export
        for bone in &mut armature_copy.bones {
            bone.ik_family_id = -1;
        }
    } else {
        let mut family_ids: Vec<i32> = armature_copy
            .bones
            .iter()
            .map(|bone| bone.ik_family_id)
            .filter(|id| *id != -1)
            .collect();
        family_ids.dedup();
        for fid in family_ids {
            let ac_c = armature_copy.clone();
            let ac = &mut armature_copy;
            let mut joints: Vec<&mut Bone> = ac
                .bones
                .iter_mut()
                .filter(|b| b.ik_family_id == fid)
                .collect();

            // get all bone ids (sequentially) of this family in one array
            let mut bone_ids = vec![];
            for joint in &joints {
                let idx = ac_c.bones.iter().position(|bone| bone.id == joint.id);
                bone_ids.push(idx.unwrap() as i32);
            }

            // get target id (sequentially)
            let mut target_id = -1;
            let joint_target_id = joints[0].ik_target_id;
            let target_idx = ac_c.bones.iter().position(|b| b.id == joint_target_id);
            if target_idx != None {
                target_id = target_idx.unwrap() as i32;
            }

            // clear ik_bone_ids of al joints to mark them as 'non-root'
            for joint in &mut joints {
                joint.ik_bone_ids = vec![];
            }

            // populate IK data to root bone
            joints[0].ik_bone_ids = bone_ids;
            joints[0].ik_target_id = target_id;
        }
    }

    for a in 0..armature_copy.animations.len() {
        armature_copy.animations[a].id = a as i32;
        for kf in 0..armature_copy.animations[a].keyframes.len() {
            let keyframe = &mut armature_copy.animations[a].keyframes[kf];
            let bones = &mut armature_copy.bones.iter();

            //// populate keyframe bone_id
            //keyframe.bone_id = bones.position(|bone| bone.id == keyframe.bone_id).unwrap() as i32;

            // populate keyframe bone_name
            let kf_id = keyframe.bone_id;
            keyframe.bone_name = bones.find(|b| b.id == kf_id).unwrap().name.clone();

            // populate value_str of constraint keyframes
            if keyframe.element == AnimElement::IkConstraint {
                keyframe.value_str = match keyframe.value {
                    1. => "Clockwise".to_string(),
                    2. => "CounterClockwise".to_string(),
                    _ => "None".to_string(),
                };
            }
        }
    }

    // index blacklist IDs
    for b in 0..armature_copy.bones.len() {
        let bone = &mut armature_copy.bones[b];

        // only keep IDs that point to existing vertices
        bone.blacklist
            .retain(|id| bone.vertices.iter().position(|v| v.id == *id) != None);

        for i in 0..bone.blacklist.len() {
            let id = bone.blacklist[i];
            if let Some(idx) = bone.vertices.iter().position(|v| v.id == id) {
                bone.blacklist[i] = idx as u32;
            }
        }
    }

    for b in 0..armature_copy.bones.len() {
        // if it's a regular rect, empty verts and indices
        let bone = &armature_copy.bones[b];
        if !bone.verts_edited {
            armature_copy.bones[b].vertices = vec![];
            armature_copy.bones[b].indices = vec![];
            continue;
        }

        for w in 0..armature_copy.bones[b].binds.len() {
            let bones = armature_copy.bones.clone();
            let bone_id = &mut armature_copy.bones[b].binds[w].bone_id;
            if let Some(id) = bones.iter().position(|bone| bone.id == *bone_id) {
                *bone_id = id as i32;
            } else {
                continue;
            }
            for v in 0..armature_copy.bones[b].binds[w].verts.len() {
                let vertices = armature_copy.bones[b].vertices.clone();
                let v_id = &mut armature_copy.bones[b].binds[w].verts[v].id;
                *v_id = vertices.iter().position(|v| v.id == *v_id as u32).unwrap() as i32;
            }
        }

        for (i, vert) in armature_copy.bones[b].vertices.iter_mut().enumerate() {
            vert.init_pos = vert.pos;
            vert.id = i as u32;
        }
    }

    // index parent IDs
    for b in 0..armature_copy.bones.len() {
        if armature_copy.bones[b].parent_id == -1 {
            continue;
        }

        let bones = armature_copy.bones.clone();
        let parent_id = &mut armature_copy.bones[b].parent_id;
        *parent_id = bones.iter().position(|bone| bone.id == *parent_id).unwrap() as i32;
    }

    // index bone IDs
    for b in 0..armature_copy.bones.len() {
        let bone = &mut armature_copy.bones[b];
        if bone.tex == "" {
            bone.zindex = -1;
        }

        bone.id = b as i32;
    }

    // populate texture ser_offset and ser_size
    for s in 0..armature.styles.len() {
        armature_copy.styles[s].id = s as i32;
        for t in 0..armature.styles[s].textures.len() {
            let tex = &mut armature_copy.styles[s].textures[t];
            tex.id = t as i32;
            tex.ser_offset = Vec2I::new(tex.offset.x as i32, tex.offset.y as i32);
            tex.ser_size = Vec2I::new(tex.size.x as i32, tex.size.y as i32);
        }
    }

    let mut physics: Vec<Physics> = vec![];

    // remove physics fields if not relevant
    for b in 0..armature_copy.bones.len() {
        let bone = &mut armature_copy.bones[b];
        let mut phys_score = 3;
        if bone.phys_pos_damping == 0. {
            phys_score -= 1;
            bone.phys_pos_damping = f32::MAX;
            bone.phys_pos_ratio = f32::MAX;
            bone.phys_global_pos = Vec2::new(f32::MAX, f32::MAX);
        }
        if bone.phys_sway == 0. && bone.phys_rot_damping == 0. {
            phys_score -= 1;
            bone.phys_global_rot = f32::MAX;
            bone.phys_sway = f32::MAX;
            bone.phys_rot_damping = f32::MAX;
            bone.phys_rot_bounce = f32::MAX;
            bone.phys_global_orbit = f32::MAX;
            bone.phys_global_orbit_diff = f32::MAX;
            bone.phys_global_orbit_vel = f32::MAX;
        }
        if bone.phys_scale_damping == 0. {
            phys_score -= 1;
            bone.phys_scale_damping = f32::MAX;
            bone.phys_scale_ratio = f32::MAX;
            bone.phys_global_scale = Vec2::new(f32::MAX, f32::MAX);
        }
        if phys_score > 0 {
            physics.push(Physics {
                global_pos: bone.phys_global_pos,
                pos_damping: bone.phys_pos_damping,
                pos_ratio: bone.phys_pos_ratio,
                global_rot: bone.phys_global_rot,
                global_orbit: bone.phys_global_orbit,
                global_orbit_diff: bone.phys_global_orbit_diff,
                global_orbit_vel: bone.phys_global_orbit_vel,
                rot_damping: bone.phys_rot_damping,
                sway: bone.phys_sway,
                rot_bounce: bone.phys_rot_bounce,
                global_scale: bone.phys_global_scale,
                scale_damping: bone.phys_scale_damping,
                scale_ratio: bone.phys_scale_ratio,
            });
        }
        bone.physics_id = if phys_score == 0 {
            -1
        } else {
            physics.len() as i32 - 1
        };
    }

    let mut atlases = vec![];
    let atlas_ext = match edit_mode.export_img_format {
        ExportImgFormat::PNG => ".png",
        ExportImgFormat::JPG => ".jpg",
    };
    for s in 0..sizes.len() {
        atlases.push(TexAtlas {
            filename: format!("atlas{}{}", s.to_string(), atlas_ext),
            size: Vec2I::new(sizes[s], sizes[s]),
        });
    }

    let mut clear_color = edit_mode.export_clear_color;
    if edit_mode.export_img_format == ExportImgFormat::PNG {
        clear_color = Color::new(0, 0, 0, 0);
    }

    // iterable editor bone exports
    let mut editor = EditorOptions {
        camera,
        armature_split: edit_mode.armature_split,
        render_options: armature.render_options.clone(),
        bones: vec![],
        styles: vec![],
    };
    for bone in &armature_copy.bones {
        editor.bones.push(EditorBone {
            folded: bone.folded,
            ik_folded: bone.ik_folded,
            meshdef_folded: bone.meshdef_folded,
            effects_folded: bone.effects_folded,
            ik_disabled: bone.ik_disabled,
            locked: bone.locked,
            group_color: bone.group_color,
            blacklist: bone.blacklist.clone(),
            anim_folded: bone.anim_folded,
        });
    }
    for style in &armature_copy.styles {
        editor.styles.push(EditorStyle {
            active: style.active,
        })
    }
    let editor_json = serde_json::to_string(&editor).unwrap();

    // populate visuals
    let mut visuals: Vec<Visuals> = vec![];
    for bone in &mut armature_copy.bones {
        if bone.tex == "" {
            bone.visuals_id = -1;
            continue;
        }
        visuals.push(Visuals {
            tex: bone.tex.clone(),
            tint: bone.tint,
            zindex: bone.zindex,
            vertices: bone.vertices.clone(),
            indices: bone.indices.clone(),
            binds: bone.binds.clone(),
            init_tex: bone.tex.clone(),
            init_tint: bone.tint,
            init_zindex: bone.zindex,
            pivot_pos: bone.pivot_pos,
            pivot_rot: bone.pivot_rot,
            pivot_scale: bone.pivot_scale,
        });
        bone.visuals_id = visuals.len() as i32 - 1;
    }

    // populate inverse_kinematics
    let mut ik_root_ids = vec![];
    for bone in &armature_copy.bones {
        let eff = armature_copy.bone_eff(bone.id);
        if bone.ik_family_id != -1 && eff == JointEffector::Start {
            ik_root_ids.push(bone.id);
        }
    }
    let mut inverse_kinematics: Vec<InverseKinematics> =
        vec![InverseKinematics::default(); ik_root_ids.len()];
    for bone in &armature_copy.bones {
        if bone.ik_family_id == -1 {
            continue;
        }
        let eff = armature_copy.bone_eff(bone.id);
        let this_ik = &mut inverse_kinematics[bone.ik_family_id as usize];
        if eff == JointEffector::Start {
            *this_ik = InverseKinematics {
                id: bone.ik_family_id,
                constraint: bone.ik_constraint,
                mode: bone.ik_mode,
                target_id: bone.ik_target_id,
                bone_ids: bone.ik_bone_ids.clone(),
                ..Default::default()
            };
        } else if eff == JointEffector::End {
            this_ik.mimic_target = bone.ik_mimic_target;
        }
    }

    for bone in &mut armature_copy.bones {
        bone.init_pos = bone.pos;
        bone.init_rot = bone.rot;
        bone.init_scale = bone.scale;
        bone.init_hidden = bone.hidden;
        if bone.ik_family_id == -1 {
            continue;
        }
        let ik = &mut inverse_kinematics[bone.ik_family_id as usize];
        ik.init_mimic_target = ik.mimic_target;
        if bone.ik_bone_ids.len() == 0 {
            bone.ik_constraint = JointConstraint::Skip;
            bone.ik_mode = InverseKinematicsMode::Skip;
            bone.ik_bone_ids = vec![];
        }
        ik.init_mode = ik.mode;
        ik.init_constraint = ik.constraint;
    }

    // prepare root and serlialize armature_copy into json
    let root = Root {
        version: env!("CARGO_PKG_VERSION").to_string(),
        baked_ik: edit_mode.export_bake_ik,
        img_format: edit_mode.export_img_format.clone(),
        clear_color,
        bones: armature_copy.bones,
        animations: armature_copy.animations,
        styles: armature_copy.styles,
        atlases,
        visuals,
        inverse_kinematics,
        physics,
    };
    let armatures_json = serde_json::to_string(&root).unwrap();

    (armatures_json, editor_json)
}

pub fn import<R: Read + std::io::Seek>(
    data: R,
    shared: &mut crate::Shared,
    backend_renderer: &Option<&BackendRenderer>,
    context: Option<&egui::Context>,
    path: &PathBuf,
) {
    let mut zip = zip::ZipArchive::new(data);
    if let Err(_) = zip {
        return;
    }
    let str = shared.ui.loc("error_skf");

    macro_rules! custom_err {
        ($error:expr) => {
            shared.ui.custom_error = $error.to_string();
            editor::open_modal(&mut shared.ui, false, str);
            return;
        };
    }

    // load armature
    let armature_file = zip.as_mut().unwrap().by_name("armature.json");
    if let Err(_) = armature_file {
        custom_err!("armature.json file could not be found.");
    }

    let value: std::result::Result<serde_json::Value, _> =
        serde_json::from_reader(armature_file.unwrap());
    if let Err(ref e) = value {
        custom_err!(format!("armature.json:\n{}", e.to_string()));
    }
    let (root, root_err) = backwards_compat::proceed(value.unwrap());
    if root_err != "" {
        custom_err!(root_err.to_string());
    }

    let arm_path = if path.file_name().unwrap().to_str().unwrap().chars().next() != Some('_') {
        Some(path.to_path_buf())
    } else {
        None
    };
    let mut temp_arm = shared::Armature {
        path: arm_path,
        bones: root.bones.clone(),
        animations: root.animations.clone(),
        styles: root.styles.clone(),
        ..Default::default()
    };

    // set bone_id for keyframes based on bone_name
    for anim in &mut temp_arm.animations {
        for keyframe in &mut anim.keyframes {
            let bones = &temp_arm.bones;
            let kf_name = &keyframe.bone_name;
            if let Some(bone) = bones.iter().find(|b| b.name == *kf_name) {
                keyframe.bone_id = bone.id;
            }
        }
    }

    editor::cleanup_keyframes(&mut temp_arm.animations);

    // populate visuals data
    for b in 0..temp_arm.bones.len() {
        if temp_arm.bones[b].visuals_id == -1 {
            continue;
        }
        let bone = &mut temp_arm.bones[b];
        let visuals = &root.visuals[bone.visuals_id as usize];
        bone.tex = visuals.tex.clone();
        bone.tint = visuals.tint.clone();
        bone.zindex = visuals.zindex;
        bone.vertices = visuals.vertices.clone();
        bone.indices = visuals.indices.clone();
        bone.binds = visuals.binds.clone();
        bone.pivot_pos = visuals.pivot_pos;
        bone.pivot_rot = visuals.pivot_rot;
        bone.pivot_scale = visuals.pivot_scale;
    }

    // populate physics data
    for b in 0..temp_arm.bones.len() {
        if temp_arm.bones[b].physics_id == -1 {
            continue;
        }
        let bone = &mut temp_arm.bones[b];
        let physics = &root.physics[bone.physics_id as usize];
        bone.phys_global_pos = physics.global_pos;
        bone.phys_pos_damping = physics.pos_damping;
        bone.phys_pos_ratio = physics.pos_ratio;
        bone.phys_global_rot = physics.global_rot;
        bone.phys_global_orbit = physics.global_orbit;
        bone.phys_global_orbit_diff = physics.global_orbit_diff;
        bone.phys_global_orbit_vel = physics.global_orbit_vel;
        bone.phys_rot_damping = physics.rot_damping;
        bone.phys_sway = physics.sway;
        bone.phys_rot_bounce = physics.rot_bounce;
        bone.phys_global_scale = physics.global_scale;
        bone.phys_scale_damping = physics.scale_damping;
        bone.phys_scale_ratio = physics.scale_ratio;
    }

    // set verts_edited for mesh bones
    for bone in &mut temp_arm.bones {
        for (i, vert) in bone.vertices.iter_mut().enumerate() {
            vert.id = i as u32;
        }
        bone.set_editing_vertices(bone.vertices.len() > 0);
    }

    // populate style ids
    for s in 0..temp_arm.styles.len() {
        temp_arm.styles[s].id = s as i32;
        for t in 0..temp_arm.styles[s].textures.len() {
            temp_arm.styles[s].textures[t].id = t as i32;
        }
    }

    // populate bone IK data
    for b in 0..temp_arm.bones.len() {
        if temp_arm.bones[b].ik_family_id == -1 {
            continue;
        }
        let ik_family = &root.inverse_kinematics[temp_arm.bones[b].ik_family_id as usize];
        for i in 0..ik_family.bone_ids.len() {
            // find this IK bone
            let id = ik_family.bone_ids[i] as i32;
            let fam_id = temp_arm.bones[b].ik_family_id;
            if let Some(bone) = temp_arm.bones.iter_mut().find(|b| b.id == id) {
                bone.ik_family_id = fam_id;
            } else {
                custom_err!(format!(
                    "Bone of ID {} of IK family #{} could not be found.",
                    id.to_string(),
                    fam_id.to_string()
                ));
            }
        }

        // populate IK data on appropriate bones
        let eff = temp_arm.bone_eff(temp_arm.bones[b].id);
        let bone = &mut temp_arm.bones[b];
        if eff == JointEffector::Start {
            bone.ik_target_id = ik_family.target_id;
            bone.ik_constraint = ik_family.constraint;
            bone.ik_mode = ik_family.mode;
        } else if eff == JointEffector::End {
            bone.ik_mimic_target = ik_family.mimic_target;
            bone.pos.y = 0.;
        } else {
            bone.pos.y = 0.;
        }
    }

    // load editor data
    let mut imported_camera = Camera::default();
    if let Ok(editor_file) = zip.as_mut().unwrap().by_name("editor.json") {
        if let Ok(editor) =
            serde_json::from_reader::<ZipFile<'_, R>, crate::EditorOptions>(editor_file)
        {
            imported_camera = editor.camera;
            for b in 0..temp_arm.bones.len() {
                let bone = &mut temp_arm.bones[b];
                let ed_bone = &editor.bones[b];

                // iterable editor bone imports
                bone.folded = ed_bone.folded;
                bone.ik_folded = ed_bone.ik_folded;
                bone.meshdef_folded = ed_bone.meshdef_folded;
                bone.ik_disabled = ed_bone.ik_disabled;
                bone.locked = ed_bone.locked;
                bone.group_color = ed_bone.group_color;
                bone.blacklist = ed_bone.blacklist.clone();
            }
            for s in 0..temp_arm.styles.len() {
                let style = &mut temp_arm.styles[s];
                let ed_style = &editor.styles[s];
                style.active = ed_style.active;
            }
            temp_arm.render_options = editor.render_options;
            shared.edit_mode.armature_split = editor.armature_split;
        }
    }

    // load texture
    let styles = &temp_arm.styles;
    let has_tex = styles.iter().find(|set| set.textures.len() > 0) != None;
    if styles.len() > 0 && has_tex {
        let mut imgs = vec![];
        for a in 0..root.atlases.len() {
            let filename = &root.atlases[a].filename;
            let texture_file = zip.as_mut().unwrap().by_name(filename);
            if let Err(_) = texture_file {
                custom_err!(format!("Texture file '{}' could not be found.", filename));
            }

            let mut bytes = vec![];
            for byte in texture_file.unwrap().bytes() {
                bytes.push(byte.unwrap());
            }
            imgs.push(image::load_from_memory(&bytes).unwrap());
        }

        // remove clear color for JPG atlases
        if root.img_format == ExportImgFormat::JPG {
            for i in 0..imgs.len() {
                let png = imgs[i].clone().into_rgba8();
                imgs[i] = image::DynamicImage::ImageRgba8(png);
                let mut this_img = imgs[i].clone().into_rgba8();
                for pixel in this_img.pixels_mut() {
                    let [r, g, b, _] = pixel.0;
                    let src = [r, g, b];
                    let cc = [root.clear_color.r, root.clear_color.g, root.clear_color.b];
                    if color_within_range(src, cc, 100) {
                        *pixel = Rgba([0, 0, 0, 0]);
                    }
                }
                imgs[i] = image::DynamicImage::ImageRgba8(this_img);
            }
        }

        for set in &mut temp_arm.styles {
            for tex in &mut set.textures {
                tex.offset = Vec2::new(tex.ser_offset.x as f32, tex.ser_offset.y as f32);
                tex.size = Vec2::new(tex.ser_size.x as f32, tex.ser_size.y as f32);
                let u_offset_x = tex.offset.x as u32;
                let u_offset_y = tex.offset.y as u32;
                let u_size_x = tex.size.x as u32;
                let u_size_y = tex.size.y as u32;

                let image =
                    imgs[tex.atlas_idx as usize].crop(u_offset_x, u_offset_y, u_size_x, u_size_y);
                let mut bind_group: Option<wgpu::BindGroup> = None;

                if backend_renderer.is_some() {
                    let rgba = image.clone().into_rgba8().to_vec();
                    bind_group = Some(renderer::create_texture_bind_group(
                        rgba,
                        tex.size,
                        &backend_renderer,
                    ));
                }

                if context == None {
                    continue;
                }

                let img =
                    imgs[tex.atlas_idx as usize].crop(u_offset_x, u_offset_y, u_size_x, u_size_y);
                let filter = image::imageops::FilterType::Nearest;
                let pixels = img.resize_exact(300, 300, filter).into_rgba8().to_vec();

                let col = egui::ColorImage::from_rgba_unmultiplied([300, 300], &pixels);
                let file = "anim_icons";
                let ui_img = context.unwrap().load_texture(file, col, Default::default());

                let data_id = temp_arm.tex_data.len() as i32;
                tex.data_id = data_id;
                #[rustfmt::skip]
                temp_arm.tex_data.push(TextureData { id: data_id, image, bind_group, ui_img: Some(ui_img) });
            }
        }
    }

    // add armature to list
    let mut replaced = false;
    let mut idx: usize = usize::MAX;
    for a in 0..shared.tabs.len() {
        // replace existing empty armatures
        if shared.tabs[a].armature == Armature::default() {
            shared.tabs[a].armature = temp_arm.clone();
            shared.events.switch_to_armature(a);
            replaced = true;
            idx = a;
            break;
        }
    }
    if !replaced {
        shared.tabs.push(ArmatureTab {
            armature: temp_arm.clone(),
            undo_states: UndoStates::default(),
            selections: SelectionState::init(),
            camera: imported_camera,
            bone_buffer: RenderBuffer::default(),
        });
        shared.events.switch_to_armature(shared.tabs.len() - 1);
        idx = shared.tabs.len() - 1;
    }

    // update warnings for this armature
    shared.ui.warnings = check_warnings(&shared.sel_tab().armature);
    shared.renderer.gridline_buffer.dirty = true;
    shared.renderer.point_buffer.dirty = true;
    shared.renderer.kite_buffer.dirty = true;

    // add to cutscene
    shared.cutscene.armatures.push(CutsceneArmature {
        id: generate_id(shared.cutscene.armatures.iter().map(|a| a.id).collect()),
        name: temp_arm.filename(),
        filename: temp_arm.filename(),
        pos: Vec2::new(0., 0.),
        styles: vec![0],
        init_pos: Vec2::new(0., 0.),
        arm_idx: idx,
        playing_anim: -1,
        ..Default::default()
    });

    shared.events.unselect_all();
    shared.ui.startup_window = false;
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_recent_paths(mut paths: Vec<PathBuf>) {
    // clean up paths and remove any that start with _
    paths.retain(|path| {
        let filename = std::path::Path::new(path).file_name().unwrap();
        let first_letter = filename.to_str().unwrap().to_string().chars().next();
        first_letter.unwrap() != '_'
    });
    paths.dedup();

    fs::create_dir_all(recents_path().parent().unwrap()).unwrap();
    let mut file = std::fs::File::create(&recents_path()).unwrap();
    file.write_all(serde_json::to_string(&paths).unwrap().as_bytes())
        .unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
pub fn add_to_recent_paths(to_add: &PathBuf, paths: &mut Vec<PathBuf>) {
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

    save_recent_paths(paths.to_vec());
}

// unused: use `bone.verts_edited` instead
pub fn bone_meshes_edited(tex_size: Vec2, verts: &Vec<Vertex>) -> bool {
    let mut is_rect = true;
    for vert in verts {
        if vert.pos.x.abs() != tex_size.x / 2. {
            is_rect = false;
            break;
        }
        if vert.pos.y.abs() != tex_size.y / 2. {
            is_rect = false;
            break;
        }
    }
    !is_rect
}

pub fn open_docs(is_dev: bool, mut _path: &str) {
    let docs_name = if is_dev { "dev-docs" } else { "user-docs" };
    #[cfg(target_arch = "wasm32")]
    openDocumentation(docs_name.to_string(), _path.to_string());
    // open the local docs, or online if it can't be found on default path
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = bin_path().join(docs_name).join(_path);
        let mut url = path.to_str().unwrap().to_string();

        // use web URL, if local files don't exist
        let web_url = "https://skelform.org/".to_string() + docs_name + "/" + &_path.to_string();
        match fs::exists(&url) {
            Err(_) => url = web_url,
            Ok(exists) => {
                if !exists {
                    url = web_url
                }
            }
        };

        match open::that(url) {
            Err(_) => println!("couldn't open"),
            Ok(file) => file,
        }
    }
}

pub fn bin_path() -> std::path::PathBuf {
    let exe_path = std::env::current_exe().unwrap();
    let exe_dir = exe_path.parent().unwrap();
    exe_dir.to_path_buf()
}

pub fn save_config(config: &Config) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        fs::create_dir_all(config_path().parent().unwrap()).unwrap();
        let config_json = serde_json::to_string(&config).unwrap();
        let mut config_file = std::fs::File::create(&config_path()).unwrap();
        config_file.write_all(config_json.as_bytes()).unwrap();

        fs::create_dir_all(color_path().parent().unwrap()).unwrap();
        let color_json = serde_json::to_string(&config.colors).unwrap();
        let mut color_file = std::fs::File::create(&color_path()).unwrap();
        color_file.write_all(color_json.as_bytes()).unwrap();

        fs::create_dir_all(keys_path().parent().unwrap()).unwrap();
        let key_json = serde_json::to_string(&config.keys).unwrap();
        let mut key_file = std::fs::File::create(&keys_path()).unwrap();
        key_file.write_all(key_json.as_bytes()).unwrap();
    }

    #[cfg(target_arch = "wasm32")]
    {
        saveConfig(serde_json::to_string(config).unwrap());
        updateUiSlider();
    }
}

pub fn config_str() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut str = String::new();
        if let Ok(mut file) = std::fs::File::open(&config_path()) {
            if let Ok(_) = file.read_to_string(&mut str) {}
        }
        return str;
    }
    #[cfg(target_arch = "wasm32")]
    {
        return getConfig();
    }
}

pub fn color_str() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut str = String::new();
        if let Ok(mut file) = std::fs::File::open(&color_path()) {
            if let Ok(_) = file.read_to_string(&mut str) {}
        }
        return str;
    }
    #[cfg(target_arch = "wasm32")]
    {
        return getConfig();
    }
}

pub fn config_keys_str() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut str = String::new();
        if let Ok(mut file) = std::fs::File::open(&keys_path()) {
            if let Ok(_) = file.read_to_string(&mut str) {}
        }
        return str;
    }
    #[cfg(target_arch = "wasm32")]
    {
        return getConfig();
    }
}

pub fn add_texture_img(
    ctx: &egui::Context,
    img_buf: image::ImageBuffer<image::Rgba<u8>, Vec<u8>>,
    size: Vec2,
    name: &str,
) -> egui::TextureHandle {
    // force 300x300 to texture size
    let resized = image::imageops::resize(
        &img_buf,
        size.x as u32,
        size.y as u32,
        image::imageops::FilterType::Nearest,
    );
    let color_image = egui::ColorImage::from_rgba_unmultiplied([300, 300], &resized);
    let tex = ctx.load_texture(name, color_image, Default::default());
    tex
}

/// Recursively flattens a JSON object into dotted keys
pub fn flatten_json(
    value: &serde_json::Value,
    prefix: String,
    out: &mut std::collections::HashMap<String, String>,
    suffix: String,
) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let new_prefix = if prefix.is_empty() {
                    k.to_string()
                } else {
                    format!("{}.{}", prefix, k)
                };
                flatten_json(v, new_prefix, out, suffix.clone());
            }
        }
        serde_json::Value::String(s) => {
            out.insert(prefix, s.clone() + &suffix);
        }
        _ => {}
    }
}

pub fn after_underscore(str: &str) -> &str {
    str.split('_').collect::<Vec<_>>()[1]
}

pub fn without_unicode(str: &str) -> &str {
    str.split('\u{0000}').collect::<Vec<_>>()[0]
}

pub fn process_screenshot(
    buffer: &wgpu::Buffer,
    device: &wgpu::Device,
    surface_format: wgpu::TextureFormat,
    resolution: Vec2,
) -> Vec<u8> {
    let rgba = process_screenshot_raw(buffer, device, surface_format, resolution);

    let img = image::RgbaImage::from_raw(resolution.x as u32, resolution.y as u32, rgba)
        .expect("Invalid RGBA buffer");

    let mut png_buf = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png_buf);

    let rgba8 = image::ExtendedColorType::Rgba8;
    encoder
        .write_image(img.as_raw(), img.width(), img.height(), rgba8)
        .unwrap();

    png_buf
}

pub fn process_screenshot_raw(
    buffer: &wgpu::Buffer,
    _device: &wgpu::Device,
    surface_format: wgpu::TextureFormat,
    resolution: Vec2,
) -> Vec<u8> {
    #[cfg(not(target_arch = "wasm32"))]
    _device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })
        .unwrap();
    let view = buffer.slice(..).get_mapped_range();

    let width = resolution.x as usize;
    let height = resolution.y as usize;

    // screenshot widths are always a multiple of 256, so get the proper width
    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let padded_bytes_per_row = ((unpadded_bytes_per_row + align - 1) / align) * align;
    let mut rgba = Vec::with_capacity(width * height * 4);

    for y in 0..height {
        let row_start = y * padded_bytes_per_row;
        let row = &view[row_start..row_start + unpadded_bytes_per_row];

        // copy pixels to rgba
        for px in row.chunks_exact(4) {
            match surface_format {
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                    rgba.push(px[2]);
                    rgba.push(px[1]);
                    rgba.push(px[0]);
                    rgba.push(px[3]);
                }
                _ => rgba.extend_from_slice(px),
            }
        }
    }

    rgba
}

pub fn markdown(str: String) -> String {
    #[allow(unused_mut)]
    let mut user_docs = "https://skelform.org/user-docs".to_string();
    #[allow(unused_mut)]
    let mut dev_docs = "https://skelform.org/dev-docs".to_string();

    #[cfg(not(target_arch = "wasm32"))]
    {
        // open local docs if it exists, otherwise use web
        let test = bin_path().join("user-docs").join("index.html");
        match fs::exists(test) {
            Ok(exists) => {
                if exists {
                    let user_docs_str = bin_path().join("user-docs").to_str().unwrap().to_string();
                    user_docs = format!("file://{}", user_docs_str);
                    let dev_docs_str = bin_path().join("dev-docs").to_str().unwrap().to_string();
                    dev_docs = format!("file://{}", dev_docs_str);
                }
            }
            _ => {}
        };
    }

    str.replace("user-docs", &user_docs)
        .replace("dev-docs", &dev_docs)
}

// Simulate text being added to egui and truncate it to fit the max width
pub fn trunc_str(ui: &egui::Ui, text: &str, max_width: f32) -> String {
    let f_id = egui::FontId::proportional(14.0);
    let col = egui::Color32::WHITE;
    let mut width = ui.ctx().fonts_mut(|fonts| {
        let galley = fonts.layout_no_wrap(text.to_string(), f_id.clone(), col);
        galley.size().x
    });
    let mut ctext = text.to_string();
    let elipsis_margin = 7.;
    while width + elipsis_margin > max_width {
        width = ui.ctx().fonts_mut(|fonts| {
            ctext.pop();
            let galley = fonts.layout_no_wrap(ctext.to_string(), f_id.clone(), col);
            galley.size().x
        });
    }
    if ctext.len() < text.len() {
        ctext += "...";
    }
    ctext
}

pub fn attempt_exit(undo_states: &UndoStates, config: &Config, ui: &mut Ui) {
    if undo_states.undo_actions.len() == 0 && !config.ignore_donate {
        ui.donating_modal = true;
    } else if !ui.donating_modal {
        ui.exiting = true;
    }
}

pub fn crashlog_file() -> PathBuf {
    let exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let exe_dir = exe_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    exe_dir.join("crash.log")
}

// runtimes: interpolation using bezier splines
pub fn interp(
    current: i32,
    max: i32,
    start_val: f32,
    end_val: f32,
    start_handle: Vec2,
    end_handle: Vec2,
) -> f32 {
    // snapping behavior for None transition preset
    if start_handle.y == 999. && end_handle.y == 999. {
        return start_val;
    }
    if max == 0 || current >= max {
        return end_val;
    }

    // solve for time (x axis) with Newton-Raphson
    let initial = current as f32 / max as f32;
    let mut t = initial;
    for _ in 0..5 {
        let x = cubic_bezier(t, start_handle.x, end_handle.x);
        let dx = cubic_bezier_derivative(t, start_handle.x, end_handle.x);
        if dx.abs() < 1e-5 {
            break;
        }
        t -= (x - initial) / dx;
        t = t.clamp(0.0, 1.0);
    }

    let progress = cubic_bezier(t, start_handle.y, end_handle.y);
    start_val + (end_val - start_val) * progress
}

// p0 and p3 are hardcoded to 0 and 1
fn cubic_bezier(t: f32, p1: f32, p2: f32) -> f32 {
    let u = 1. - t;
    3. * u * u * t * p1 + 3. * u * t * t * p2 + t * t * t
}
fn cubic_bezier_derivative(t: f32, p1: f32, p2: f32) -> f32 {
    let u = 1. - t;
    3. * u * u * p1 + 6. * u * t * (p2 - p1) + 3. * t * t * (1. - p2)
}

pub fn interp_preset(preset: HandlePreset) -> (Vec2, Vec2) {
    #[rustfmt::skip] macro_rules! p1 { ($yval:expr) => { Vec2::new(1. / 3., $yval) } }
    #[rustfmt::skip] macro_rules! p2 { ($yval:expr) => { Vec2::new(2. / 3., $yval) } }
    match preset {
        HandlePreset::Linear => (p1!(1. / 3.), p2!(2. / 3.)),
        HandlePreset::SineIn => (Vec2::new(0.5, 0.), Vec2::new(1., 1.)),
        HandlePreset::SineOut => (p1!(1.), p2!(1.)),
        HandlePreset::SineInOut => (Vec2::new(0.5, 0.), Vec2::new(0.5, 1.)),
        HandlePreset::Snap => (Vec2::new(999., 999.), Vec2::new(999., 999.)),
        _ => (Vec2::new(0., 0.), Vec2::new(0., 0.)),
    }
}

pub fn get_prev_frame(frame: i32, kfs: &Vec<Keyframe>, b_id: i32, el: &AnimElement) -> usize {
    kfs.iter()
        .rposition(|kf| kf.frame <= frame && kf.bone_id == b_id && kf.element == *el)
        .unwrap_or(usize::MAX)
}

pub fn color_within_range(src: [u8; 3], dst: [u8; 3], tol: u8) -> bool {
    (src[0] >= dst[0].saturating_sub(tol) && src[0] <= dst[0].saturating_add(tol))
        && (src[1] >= dst[1].saturating_sub(tol) && src[1] <= dst[1].saturating_add(tol))
        && (src[2] >= dst[2].saturating_sub(tol) && src[2] <= dst[2].saturating_add(tol))
}

pub fn open_link(url: &str) {
    #[cfg(target_arch = "wasm32")]
    crate::openLink(url);
    #[cfg(not(target_arch = "wasm32"))]
    {
        _ = open::that(url);
    }
}

pub fn world_mouse(pos: Vec2, camera: &Camera) -> (Vertex, Vec2) {
    // create vert on cursor
    let space = utils::screen_to_world_space(pos, camera.window);
    let mut mouse_world_vert = Vertex {
        pos: space,
        ..Default::default()
    };
    mouse_world_vert.pos.x *= camera.window.y / camera.window.x;

    // mouse pos in world space
    let mouse_pos = Vec2::new(
        mouse_world_vert.pos.x * camera.zoom / camera.aspect_ratio() + camera.pos.x,
        mouse_world_vert.pos.y * camera.zoom + camera.pos.y,
    );

    (mouse_world_vert, mouse_pos)
}

// I admit defeat:
// https://chatgpt.com/share/697de90a-5a08-8004-9551-326e2ba6aee2
pub fn shortest_angle_delta(from: f32, to: f32) -> f32 {
    let pi = 3.141592653589793;
    let tau = pi * 2.0;
    let mut delta = to - from;
    while delta > pi {
        delta -= tau;
    }
    while delta < -pi {
        delta += tau;
    }
    delta
}

#[cfg(not(target_arch = "wasm32"))]
pub fn self_update() {
    // call updater binary
    Command::new("./updater").args(["macos"]).spawn().unwrap();
}

pub fn newer_version(mut v1: String, mut v2: String) -> bool {
    if v1.chars().next() == Some('v') {
        v1.remove(0);
    }
    if v2.chars().next() == Some('v') {
        v2.remove(0);
    }

    let split1: Vec<u32> = v1.split('.').map(|str| str.parse().unwrap()).collect();
    let split2: Vec<u32> = v2.split('.').map(|str| str.parse().unwrap()).collect();

    for v in 0..split1.len() {
        let ver1 = split1[v];
        let ver2 = split2[v];
        if ver1 > ver2 {
            return true;
        } else if ver2 > ver1 {
            return false;
        }
    }

    false
}

pub fn render_armature(
    queue: &Queue,
    render_pass: &mut wgpu::RenderPass,
    tab: &ArmatureTab,
    camera: &Camera,
    config: &Config,
    opacity: f32,
    offset: Vec2,
    buffer: &RenderBuffer,
) {
    let mut new_arm = Armature {
        bones: tab.armature.bones.clone(),
        animated_bones: Some(tab.armature.bones.clone()),
        ..Default::default()
    };

    for bone in new_arm.animated_bones.as_mut().unwrap() {
        if bone.parent_id == -1 {
            bone.pos += offset;
        }
    }
    renderer::construction(&mut new_arm.bones);
    let sel = &tab.selections;
    let armature = &tab.armature;
    let tint = TintColor::new(1., 1., 1., opacity);
    renderer::setup_world_verts(&mut new_arm, armature, &camera, &config, sel, &vec![], tint);

    new_arm.bones.sort_by(|a, b| a.zindex.cmp(&b.zindex));
    draw_armature(
        &new_arm,
        &tab.armature,
        false,
        &tab.selections,
        &queue,
        render_pass,
        &buffer,
        &mut vec![],
        true,
    );
}

pub fn render_scene_arm(
    queue: &Queue,
    render_pass: &mut wgpu::RenderPass,
    tab: &ArmatureTab,
    animated_bones: &Vec<Bone>,
    camera: &Camera,
    config: &Config,
    opacity: f32,
    offset: Vec2,
    buffer: &RenderBuffer,
) {
    let mut new_arm = Armature {
        bones: animated_bones.clone(),
        animated_bones: Some(animated_bones.clone()),
        ..Default::default()
    };

    for bone in new_arm.animated_bones.as_mut().unwrap() {
        if bone.parent_id == -1 {
            bone.pos += offset;
        }
    }
    renderer::construction(&mut new_arm.bones);
    let sel = &tab.selections;
    let armature = &tab.armature;
    let tint = TintColor::new(1., 1., 1., opacity);
    renderer::setup_world_verts(&mut new_arm, armature, &camera, &config, sel, &vec![], tint);

    new_arm.bones.sort_by(|a, b| a.zindex.cmp(&b.zindex));
    draw_armature(
        &new_arm,
        &tab.armature,
        false,
        &tab.selections,
        &queue,
        render_pass,
        &buffer,
        &mut vec![],
        true,
    );
}
