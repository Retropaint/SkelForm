//! Reading uploaded images to turn into textures.

use std::fs::read_dir;
use std::io::Cursor;
use std::sync::Mutex;

use egui::TextureHandle;
use wgpu::*;

use crate::*;
use image::Rgba;

use image::{GenericImageView, ImageBuffer};

// web-only imports
#[cfg(target_arch = "wasm32")]
mod web {
    pub use std::io::Read;
    pub use wasm_bindgen::prelude::wasm_bindgen;
    pub use web_sys::*;
}
#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(not(target_arch = "wasm32"))]
use std::fs::File;

pub const EXPORT_VID_DONE: &str = "Done!";
pub const IMPORT_IMG_ERR: &str = "Could not extract image data.";

pub fn read(
    shared: &mut Shared,
    backend_renderer: &Option<BackendRenderer>,
    context: &egui::Context,
) {
    // load images as textures
    if let Some((images, names)) = read_image_loaders(shared) {
        let tab = &mut shared.tabs[shared.ui.sel_tab];
        let br = &backend_renderer.as_ref();
        add_images_as_textures(tab, &mut shared.events, &images, &names, br, Some(&context));

        // clear file buffer
        *shared.ui.file_paths.lock().unwrap() = vec![];
        *shared.ui.file_type.lock().unwrap() = ImportedFileType::None;

        // open atlas modal
        shared.ui.atlas_modal = images.len() == 1;
    }

    // read other file imports
    if let Some((file, filepath)) = read_import(shared) {
        // reset editor state, but keep selected tab
        let sel_tab = shared.ui.sel_tab;
        shared.sel_tab_mut().selections = SelectionState::init();
        shared.ui.sel_tab = sel_tab;
        shared.ui.last_selected = "".to_string();

        let br = &backend_renderer.as_ref();
        import_file(&filepath, shared, file, br, &Some(context));

        // don't replicate new user behavior for imported files
        shared.ui.selected_bone_first_time = true;

        // clear file buffer
        shared.ui.file_paths.lock().unwrap().pop();
        if shared.ui.file_paths.lock().unwrap().len() == 0 {
            *shared.ui.file_type.lock().unwrap() = ImportedFileType::None;
        }

        #[cfg(target_arch = "wasm32")]
        removeFile();
    }

    if shared.ui.done_pending {
        add_pending_textures(shared, &backend_renderer.as_ref(), Some(context));
        shared.ui.done_pending = false;
    }
}

/// read temporary files created from file dialogs (native & WASM)
pub fn read_image_loaders(_shared: &mut Shared) -> Option<(Vec<image::DynamicImage>, Vec<String>)> {
    let mut images: Vec<image::DynamicImage> = vec![];
    #[allow(unused_assignments, unused_mut)]
    let mut names: Vec<String> = vec![];

    #[cfg(not(target_arch = "wasm32"))]
    {
        if *_shared.ui.file_type.lock().unwrap() != ImportedFileType::Image {
            return None;
        }
        *_shared.ui.file_type.lock().unwrap() = ImportedFileType::None;
        let len = _shared.ui.file_paths.lock().unwrap().len();
        for f in 0..len {
            // extract all imported images
            let file = &_shared.ui.file_paths.lock().unwrap()[f];
            let raw_name = file.as_path().file_name().unwrap();
            let name = raw_name.to_str().unwrap().to_string();
            if name.contains(".") {
                names.push(name.split('.').collect::<Vec<_>>()[0].to_string());
            } else {
                names.push(name.clone());
            }

            let path = file.as_path().to_str().unwrap().to_string();
            let buf = fs::read(path).unwrap();
            images.push(image::load_from_memory(&buf).unwrap());
        }
    }

    #[cfg(target_arch = "wasm32")]
    {
        if !hasLoadedAllImages() {
            return None;
        }

        // extract all imported images
        let mut idx = 0;
        while idx < getLoadedImageLen() {
            let img = getLoadedImage(idx as u32);
            images.push(image::load_from_memory(&img).unwrap());

            if getImgName(idx).contains(".") {
                names.push(getImgName(idx).split('.').collect::<Vec<_>>()[0].to_string());
            } else {
                names.push(getImgName(idx))
            }
            idx += 1;
        }

        removeImage();
    }

    Some((images, names))
}

pub fn add_images_as_textures(
    tab: &mut ArmatureTab,
    events: &mut EventState,
    images: &Vec<image::DynamicImage>,
    names: &Vec<String>,
    backend_renderer: &Option<&BackendRenderer>,
    ctx: Option<&egui::Context>,
) {
    tab.new_undo_style(tab.selections.style_id);
    for i in 0..images.len() {
        if images[i].clone().into_rgba8().to_vec().len() == 0 {
            // this image is empty; something went wrong
            events.open_modal("img_err", false);
            return;
        }

        // add image as texture
        let dims = Vec2::new(images[i].width() as f32, images[i].height() as f32);
        let style_id = tab.selections.style_id;
        let arm = &mut tab.armature;
        let br = &backend_renderer;
        add_texture(images[i].clone(), style_id, dims, &names[i], arm, br, ctx);
    }
}

pub fn trim_transparent(img: &image::DynamicImage) -> image::DynamicImage {
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();

    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0;
    let mut max_y = 0;

    let mut found = false;

    for y in 0..height {
        for x in 0..width {
            let alpha = rgba.get_pixel(x, y)[3];
            if alpha > 125 {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }

    if !found {
        return img.clone();
    }

    image::imageops::crop_imm(&rgba, min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
        .to_image()
        .into()
}

pub fn add_pending_textures(
    shared: &mut Shared,
    backend_renderer: &Option<&BackendRenderer>,
    ctx: Option<&egui::Context>,
) {
    // get last texture of selected style (will be the atlas)
    let armature = &shared.sel_tab().armature;
    let style = armature.sel_style(&shared.sel_tab().selections).unwrap();
    let textures = style.textures.last().unwrap().clone();
    let tex_data = shared.sel_tab().armature.tex_data(&textures);
    let image = tex_data.unwrap().image.clone();

    // now that we have the atlas, remove it from the list
    shared.sel_tab_mut().sel_style_mut().unwrap().textures.pop();
    shared.sel_tab_mut().armature.tex_data.pop();

    for tex in &shared.ui.pending_textures {
        let crop = image
            .crop_imm(
                tex.offset.x as u32,
                tex.offset.y as u32,
                tex.size.x as u32,
                tex.size.y as u32,
            )
            .clone();
        let crop_size = Vec2::new(crop.width() as f32, crop.height() as f32);
        let style_id = shared.tabs[shared.ui.sel_tab].selections.style_id;
        let armature = &mut shared.tabs[shared.ui.sel_tab].armature;
        let br = &backend_renderer;
        add_texture(crop, style_id, crop_size, &tex.name, armature, br, ctx);
    }

    shared.ui.pending_textures = vec![];
}

pub fn read_psd(
    cursor: Cursor<Vec<u8>>,
    shared: &mut Shared,
    backend_renderer: &Option<&BackendRenderer>,
    ctx: Option<&egui::Context>,
) {
    let bytes: Vec<u8> = cursor.bytes().map(|b| b.unwrap()).collect();
    let psd = psd::Psd::from_bytes(&bytes).unwrap();

    // save armature to undo stack
    shared.sel_tab_mut().new_undo_armature();

    // reset armature (but not all of it) to make way for the psd rig
    shared.psd_armature.bones = vec![];
    shared.psd_armature.styles = shared.sel_tab().armature.styles.clone();
    shared.psd_armature.tex_data = shared.sel_tab().armature.tex_data.clone();

    // create root bone, where all except targets will go
    shared.psd_armature.new_bone(-1);
    shared.psd_armature.bones[0].name = "Root".to_string();
    shared.psd_armature.bones[0].folded = true;

    // collect group ids, to be used later
    let mut group_ids: Vec<u32> = vec![];
    for l in 0..psd.layers().len() {
        let layer = &psd.layers()[l];
        if !layer.visible() || layer.parent_id() == None {
            continue;
        }
        if !group_ids.contains(&layer.parent_id().unwrap()) {
            group_ids.push(layer.parent_id().unwrap());
        }
    }

    // add Default style, if it doesn't already exist
    let styles = &shared.psd_armature.styles;
    let str_default = shared.ui.loc("settings_modal.default");
    if styles.iter().find(|s| s.name == str_default) == None {
        let ids = shared.psd_armature.styles.iter().map(|s| s.id).collect();
        shared.psd_armature.styles.push(Style {
            id: generate_id(ids),
            name: str_default.clone(),
            textures: vec![],
            active: true,
        });
    }

    let mut bone_psd_id: std::collections::HashMap<u32, i32> = Default::default();
    let mut start_eff_ids: Vec<i32> = vec![];
    let mut ik_family_ids: Vec<i32> = vec![];
    let dimensions = Vec2::new(psd.width() as f32, psd.height() as f32);

    type ImageType = (ImageBuffer<Rgba<u8>, Vec<u8>>, Vec2);
    let _images: Arc<Mutex<Vec<ImageType>>> = Arc::new(vec![].into());

    // add images via threads (native only)
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut processes = vec![];
        let cgroup_ids = group_ids.clone();
        let cimages = Arc::clone(&_images);
        processes.push(std::thread::spawn(move || {
            for g in (0..cgroup_ids.len()).rev() {
                let psd = psd::Psd::from_bytes(&bytes).unwrap();
                let group = psd.groups()[&cgroup_ids[g]].clone();
                cimages.lock().unwrap().push(load_psd_tex(psd, group));
            }
        }));
        for process in processes {
            process.join().unwrap();
        }
    }

    group_ids.reverse();
    for g in 0..group_ids.len() {
        let group = &psd.groups()[&group_ids[g]];
        let image: (image::ImageBuffer<Rgba<u8>, Vec<u8>>, Vec2);

        #[cfg(not(target_arch = "wasm32"))]
        {
            image = _images.lock().unwrap()[g].clone();
        }

        // load image one-by-one (web only)
        #[cfg(target_arch = "wasm32")]
        {
            let cpsd = psd::Psd::from_bytes(&bytes).unwrap();
            let cgroup = group.clone();
            image = load_psd_tex(cpsd, cgroup.clone());
        }

        let mut dims = Vec2::new(image.0.width() as f32, image.0.height() as f32);

        // add tex if not a duplicate
        let mut tex_idx = usize::MAX;
        for t in 0..shared.psd_armature.styles[0].textures.len() {
            let tex = &shared.psd_armature.styles[0].textures[t];
            let img = &shared.psd_armature.tex_data(tex);
            if *img == None {
                continue;
            }
            if img.unwrap().image.to_rgba8().to_vec() == image.0.to_vec() {
                tex_idx = t;
                break;
            }
        }

        if tex_idx == usize::MAX {
            let styles = &shared.psd_armature.styles;
            let str_default = str_default.clone();
            let mut style_id = styles.iter().find(|s| s.name == str_default).unwrap().id;
            let mut tex_name = group.name();

            if group.name().contains("$\"") {
                let split: Vec<&str> = group.name().split('"').collect();

                let parent_id = &group.parent_id().unwrap();
                tex_name = psd.groups().get(parent_id).unwrap().name();

                let low = split[1].to_lowercase().trim().to_string();

                // find this style. Create if it doesn't exist
                if let Some(style) = styles.iter().find(|s| s.name.to_lowercase().trim() == low) {
                    style_id = style.id;
                } else {
                    let name = split[1].to_string();
                    let ids = shared.psd_armature.styles.iter().map(|s| s.id).collect();
                    shared.psd_armature.styles.push(Style {
                        id: generate_id(ids),
                        name,
                        active: true,
                        textures: vec![],
                    });
                    style_id = shared.psd_armature.styles.last().unwrap().id;
                }
            }

            let styles = &mut shared.psd_armature.styles;
            let style = &mut styles.iter_mut().find(|s| s.id == style_id).unwrap();
            let tex_name = utils::without_unicode(tex_name);

            // remove existing texture with same name
            style.textures.retain(|t| t.name != tex_name);

            let mut img = image::DynamicImage::ImageRgba8(image.0.clone());

            // create empty image (1x1) if layer is empty
            if img.dimensions().0 == 0 || img.dimensions().0 == 0 {
                img = image::DynamicImage::new(1, 1, image::ColorType::Rgba8);
                dims = Vec2::new(1., 1.);
            }

            let arm = &mut shared.psd_armature;
            add_texture(img, style_id, dims, tex_name, arm, backend_renderer, ctx);

            let styles = &shared.psd_armature.styles;
            let str_default = str_default.clone();
            let default_style = &styles.iter().find(|s| s.name == str_default).unwrap();
            tex_idx = default_style.textures.len() - 1;
        }

        if group.name().contains("$\"") {
            continue;
        }

        // create texture bone
        let bone_id = shared.psd_armature.new_bone(-1).0.id;
        bone_psd_id.insert(group_ids[g] as u32, bone_id);

        let styles = &shared.psd_armature.styles;
        let str_default = str_default.clone();
        let default_style = &styles.iter().find(|s| s.name == str_default).unwrap();
        let tex = default_style.textures[tex_idx].clone();
        let bone = shared.psd_armature.find_bone_mut(bone_id).unwrap();
        bone.parent_id = 0;
        bone.name = group.name().to_string();
        bone.tex = tex.name.clone();
        shared
            .psd_armature
            .set_bone_tex(bone_id, tex.name.clone(), usize::MAX, -1);

        // check if this group has a pivot, and create it if so
        for l in 0..psd.layers().len() {
            let layer = &psd.layers()[l];
            if layer.parent_id() != Some(group_ids[g]) || !layer.name().contains("$pivot") {
                continue;
            }

            let pivot_pos = Vec2::new(
                layer.layer_left() as f32 + layer.width() as f32 / 2.,
                layer.layer_top() as f32 + layer.height() as f32 / 2.,
            );
            let bone = shared.psd_armature.find_bone_mut(bone_id).unwrap();
            let pivot = Vec2::new(
                -(pivot_pos.x - image.1.x - image.0.width() as f32 / 2.) / image.0.width() as f32,
                (pivot_pos.y - image.1.y - image.0.height() as f32 / 2.) / image.0.height() as f32,
            );
            bone.pivot_pos = pivot;
        }

        // process inverse kinematics layers ($ik_)
        for l in 0..psd.layers().len() {
            let layer = &psd.layers()[l];
            if layer.parent_id() != Some(group_ids[g]) || !layer.name().contains("$ik_") {
                continue;
            }

            let bone = shared.psd_armature.find_bone_mut(bone_id).unwrap();

            if layer.name().contains("counterclockwise") {
                bone.ik_constraint = JointConstraint::CounterClockwise;
            } else if layer.name().contains("clockwise") {
                bone.ik_constraint = JointConstraint::Clockwise;
            } else {
                let num = utils::without_unicode(utils::after_underscore(layer.name()));
                match num.parse::<i32>() {
                    Ok(id) => {
                        bone.ik_family_id = id;
                        if !ik_family_ids.contains(&id) {
                            start_eff_ids.push(bone.id);
                            ik_family_ids.push(id);
                        }
                    }
                    Err(err) => println!("{}", err),
                }
            }
        }

        let new_bone = shared.psd_armature.find_bone_mut(bone_id).unwrap();
        new_bone.pivot_scale = Vec2::new(1., 1.);

        // layers start from top-left, so push bone down and right to reflect that
        new_bone.pos = Vec2::new(image.0.width() as f32 / 2., image.0.height() as f32 / -2.);

        // push bone to wherever it would have been on the canvas
        new_bone.pos.x += image.1.x;
        new_bone.pos.y -= image.1.y;

        new_bone.pos -= Vec2::new(dimensions.x / 2., -dimensions.y / 2.);
        new_bone.pos -= new_bone.pivot_pos * dims;

        // add this bone to parent, if appropriate
        if group.parent_id() != None {
            if let Some(parent_id) = bone_psd_id.get(&group.parent_id().unwrap()) {
                let parent = shared.psd_armature.find_bone_mut(bone_id).unwrap();
                parent.parent_id = *parent_id;
                parent.folded = true;

                // since child pos is relative to parent, offset against it
                let bones = &shared.psd_armature.bones;
                let mut nb = bones.iter().find(|bo| bo.id == bone_id).unwrap().clone();
                while nb.parent_id != -1 {
                    let bones = &shared.psd_armature.bones;
                    let id = nb.parent_id;
                    nb = bones.iter().find(|bo| bo.id == id).unwrap().clone();
                    shared.psd_armature.find_bone_mut(bone_id).unwrap().pos -= nb.pos;
                }
            }
        }
    }

    // add IK targets
    for eff_id in &start_eff_ids {
        let target_id = shared.psd_armature.new_bone(-1).0.id;
        let start_eff_bone = &mut shared.psd_armature.find_bone_mut(*eff_id).unwrap();
        let ik_id = start_eff_bone.ik_family_id;

        start_eff_bone.ik_target_id = target_id;
        let target_name = format!("{} Target", start_eff_bone.name);

        // determine target's base position
        let bones = &shared.psd_armature.bones;
        let effs = bones.iter().filter(|bone| bone.ik_family_id == ik_id);
        let mut pos = effs.clone().last().unwrap().pos;
        let psd_arm = &shared.psd_armature;
        let parents = psd_arm.get_all_parents(false, effs.last().unwrap().id);
        for bone in parents {
            pos += bone.pos;
        }

        let target_bone = shared.psd_armature.find_bone_mut(target_id).unwrap();
        target_bone.name = target_name;
        target_bone.pos = pos;
        target_bone.zindex = 0;
    }

    // adjust IK bones' distance (position X)
    for b in 0..shared.psd_armature.bones.len() {
        let bone = &mut shared.psd_armature.bones[b];
        if bone.ik_family_id == -1 || start_eff_ids.contains(&bone.id) {
            continue;
        }
        bone.pos.x = bone.pos.mag();
        bone.pos.y = 0.;
    }

    // point IK bones in the correct direction
    for b in 0..shared.psd_armature.bones.len() {
        let bone = &shared.psd_armature.bones[b];
        let bones = &shared.psd_armature.bones;
        if bone.ik_family_id == -1 {
            continue;
        }

        // get starting bone of this family
        let start_bone_raw = bones.iter().find(|b| b.ik_family_id == bone.ik_family_id);
        if start_bone_raw == None {
            continue;
        }
        let start_bone = start_bone_raw.unwrap();

        // get target bone of this family
        let target_raw = bones.iter().find(|b| b.id == start_bone.ik_target_id);
        if target_raw == None {
            continue;
        }
        let target = target_raw.unwrap();

        // rotate this bone to point correctly
        let diff = target.pos - start_bone.pos;
        let angle = diff.y.atan2(diff.x);
        let bone = &mut shared.psd_armature.bones[b];
        bone.pivot_rot = -angle;

        // adjust pivot based on its rotation
        let styles = &shared.psd_armature.styles;
        let str_default = str_default.clone();
        let default_style = &styles.iter().find(|s| s.name == str_default).unwrap();
        let textures = &default_style.textures;
        let tex = textures.iter().find(|t| t.name == bone.tex).unwrap();
        let size = utils::rotate(&tex.size, -angle);
        bone.pivot_pos = utils::rotate(&bone.pivot_pos, angle) * (size / tex.size);
    }

    // remove unused texture data
    shared.psd_armature.tex_data.retain(|d| {
        let mut retain = false;
        for style in &shared.psd_armature.styles {
            retain |= style.textures.iter().find(|t| t.data_id == d.id) != None;
        }
        retain
    });

    // immediately import textures to real armature
    shared.psd_armature.styles.reverse();
    shared.sel_tab_mut().armature.styles = shared.psd_armature.styles.clone();
    shared.sel_tab_mut().armature.tex_data = shared.psd_armature.tex_data.clone();

    // show polar modal to replace real armature bones as well
    let str = shared.ui.loc("psd_imported");
    shared.events.open_polar_modal(PolarId::ImportedPsd, str);

    shared.ui.startup_window = false;
}

pub fn create_texture(
    image: &image::DynamicImage,
    dimensions: Vec2,
    backend_renderer: &Option<&BackendRenderer>,
    ctx: Option<&egui::Context>,
) -> (Option<BindGroup>, Option<TextureHandle>) {
    let img_buf = <image::ImageBuffer<image::Rgba<u8>, _>>::from_raw(
        dimensions.x as u32,
        dimensions.y as u32,
        image.clone().into_rgba8().to_vec(),
    )
    .unwrap();

    let mut bind_group = None;
    if backend_renderer.is_some() {
        bind_group = Some(renderer::create_texture_bind_group(
            image.clone().into_rgba8().to_vec(),
            dimensions,
            backend_renderer,
        ));
    }

    let mut ui_img = None;
    if ctx != None {
        let str = &format!("{}_{}", dimensions.x, dimensions.y);
        let size = Vec2::new(300., 300.);
        ui_img = Some(utils::add_texture_img(&ctx.unwrap(), img_buf, size, str));
    }

    (bind_group, ui_img)
}

/// add texture to style, including it's bind group and UI image.
pub fn add_texture(
    image: image::DynamicImage,
    style_id: i32,
    dimensions: Vec2,
    tex_name: &str,
    armature: &mut Armature,
    backend_renderer: &Option<&BackendRenderer>,
    ctx: Option<&egui::Context>,
) {
    let (bind_group, ui_img) = create_texture(&image, dimensions, backend_renderer, ctx);

    let ids = armature.tex_data.iter().map(|td| td.id).collect();
    let id = generate_id(ids);
    armature.tex_data.push(TextureData {
        id,
        image,
        bind_group,
        ui_img,
    });

    let style = &mut armature.styles.iter_mut().find(|set| set.id == style_id);
    if *style == None {
        return;
    }
    let tex_len = style.as_ref().unwrap().textures.len();
    style.as_mut().unwrap().textures.push(crate::Texture {
        offset: Vec2::ZERO,
        id: tex_len as i32 + 1,
        size: dimensions,
        name: tex_name.to_string(),
        ser_offset: Vec2I::new(0, 0),
        ser_size: Vec2I::new(0, 0),
        data_id: id,
        atlas_idx: 0,
    });
}

pub fn read_import(_shared: &mut Shared) -> Option<(Vec<u8>, PathBuf)> {
    let file;
    #[allow(unused_mut)]
    let mut filepath: PathBuf;

    #[cfg(not(target_arch = "wasm32"))]
    {
        if *_shared.ui.file_type.lock().unwrap() != ImportedFileType::Other {
            return None;
        }
        *_shared.ui.file_type.lock().unwrap() = ImportedFileType::None;

        let file_paths = _shared.ui.file_paths.lock().unwrap();
        filepath = file_paths.last().unwrap().clone();
        let raw_file = File::open(filepath.as_path().to_str().unwrap().to_string());
        if let Err(err) = raw_file {
            _shared.events.open_file_err_modal(err.to_string());
            return None;
        }

        file = raw_file.unwrap().bytes().map(|b| b.unwrap()).collect();
    }

    #[cfg(target_arch = "wasm32")]
    {
        filepath = PathBuf::new();
        filepath.push(getFileName());
        if getFileName() == "" {
            return None;
        }
        file = getFile();
    }

    Some((file, filepath))
}

pub fn import_file(
    filepath: &PathBuf,
    shared: &mut Shared,
    file: Vec<u8>,
    backend_renderer: &Option<&BackendRenderer>,
    context: &Option<&egui::Context>,
) {
    let filename = filepath.file_name().unwrap().to_str().unwrap();
    let ext = filename.split('.').last().unwrap();
    let cursor = std::io::Cursor::new(file);
    match ext {
        "swf" => shared.events.open_modal("import_swf", false),
        "psd" => read_psd(cursor, shared, backend_renderer, *context),
        "skfcs" => match load_cutscene(filepath, cursor, shared, backend_renderer, context) {
            Ok(_) => {
                shared.cutscene.set_arm_idx(&shared.tabs);
                shared.cutscene.sel_arm_idx = -1;
                shared.cutscene.open = true;
                shared.ui.changed_window_name = false;
                shared.ui.add_to_recent_paths(filepath)
            }
            Err(e) => shared.events.open_modal_raw(&e.to_string(), false),
        },
        "skf" | "skfe" | "skf~" => {
            match utils::import(cursor, shared, backend_renderer, *context, &filepath) {
                Ok(_) => shared.ui.add_to_recent_paths(filepath),
                Err(e) => shared.events.open_modal_raw(&e.to_string(), false),
            }
        }
        _ => shared.events.open_modal("import_unrecognized", false),
    };
}

pub fn load_cutscene(
    filepath: &PathBuf,
    cursor: Cursor<Vec<u8>>,
    shared: &mut Shared,
    backend_renderer: &Option<&BackendRenderer>,
    context: &Option<&egui::Context>,
) -> std::io::Result<()> {
    let mut zip = zip::ZipArchive::new(cursor)?;
    let armature_file = zip.by_name("cutscene.json")?;
    shared.cutscene = serde_json::from_reader(armature_file)?;

    // attempt to load all armatures
    let parent = &filepath.parent().unwrap().to_path_buf();
    read_dir_for_skf(parent, 0, shared, backend_renderer, context)?;

    // populate bone_id in keyframes
    for kf in &mut shared.cutscene.animation.keyframes {
        let arms = &shared.cutscene.armatures;
        kf.bone_id = arms.iter().position(|a| a.name == kf.bone_name).unwrap() as i32;
    }

    shared.cutscene.path = Some(filepath.clone());

    shared.ui.startup_window = false;

    Ok(())
}

// recursively reads directories and loads SKF files
// that are part of the loaded cutscene
pub fn read_dir_for_skf(
    filepath: &PathBuf,
    nesting: u32,
    shared: &mut Shared,
    backend_renderer: &Option<&BackendRenderer>,
    context: &Option<&egui::Context>,
) -> std::io::Result<()> {
    // stop searching after this many nestings
    if nesting == 3 {
        return Ok(());
    }

    for file in read_dir(filepath)? {
        let path = &file?.path();

        if path.is_dir() {
            read_dir_for_skf(path, nesting + 1, shared, backend_renderer, context)?;
            continue;
        }

        if path.extension() == None {
            continue;
        }

        let ext = path.extension().unwrap();
        if ext == "skf" || ext == "skf~" {
            let filename = path.file_name().unwrap().to_str().unwrap().to_string();
            let scene_arms = &shared.cutscene.armatures;
            let used_by_cutscene = scene_arms.iter().find(|arm| arm.filename == filename) != None;
            if used_by_cutscene {
                let tabs = &shared.tabs;
                let already_loaded =
                    tabs.iter().find(|tab| tab.armature.filename() == filename) != None;
                if !already_loaded {
                    let file: Vec<u8> = File::open(path)?.bytes().map(|b| b.unwrap()).collect();
                    import_file(path, shared, file, backend_renderer, context);
                }
            };
        }
    }

    Ok(())
}

fn load_psd_tex(
    psd: psd::Psd,
    group: psd::PsdGroup,
) -> (image::ImageBuffer<Rgba<u8>, Vec<u8>>, Vec2) {
    let (pixels, width, height, tl_x, tl_y) = psd
        .flatten_layers_rgba(&|(_d, layer)| {
            if layer.parent_id() == None || layer.name().contains("$") {
                return false;
            }
            let parent_group = &psd.groups()[&layer.parent_id().unwrap()];
            parent_group.id() == group.id()
        })
        .unwrap();

    let img_buf =
        <image::ImageBuffer<image::Rgba<u8>, _>>::from_raw(width, height, pixels).unwrap();

    (img_buf, Vec2::new(tl_x as f32, tl_y as f32))
}
