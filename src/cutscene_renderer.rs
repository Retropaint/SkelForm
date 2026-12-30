use wgpu::{Queue, RenderPass};

use crate::{renderer::world_vert, *};

pub fn render(
    renderer: &mut Renderer,
    cutscene: &Cutscene,
    config: &Config,
    queue: &Queue,
    render_pass: &mut RenderPass,
    tabs: &Vec<ArmatureTab>,
    input: &InputStates,
    events: &mut EventState,
) {
    let camera = &cutscene.editor_camera;

    renderer::draw_gridline(render_pass, renderer, camera, config, queue);
    let rp = render_pass;

    // render armatures
    for a in 1..cutscene.armatures.len() {
        let scenearm = &cutscene.armatures[a];
        if scenearm.arm_idx == -1 {
            continue;
        }

        let tab = &tabs[scenearm.arm_idx as usize];
        let pos = scenearm.anim_pos;
        let buffer = &scenearm.bone_buffer;
        let anim_bones = &scenearm.animated_bones;
        let scale = scenearm.anim_scale;
        utils::render_scene_arm(
            queue, rp, tab, anim_bones, camera, &config, 1., pos, scale, buffer,
        );
    }

    render_camera(cutscene, renderer, rp, queue);

    // move editor camera
    if input.right_down && !input.mouse_pressed_on_ui {
        let vel = renderer::mouse_vel(&input, &camera) * camera.zoom;
        events.edit_cutscene_editor_camera(camera.pos + vel, camera.zoom);
    }

    if input.left_down && !input.mouse_pressed_on_ui {
        if !renderer.editing_bone {
            events.save_edited_scene_arm();
            renderer.editing_bone = true;
        }

        let vel = renderer::mouse_vel(&input, &camera) * camera.zoom;
        let frame = cutscene.sel_anim_frame;
        type AE = AnimElement;
        if cutscene.sel_cam() {
            let new_pos = cutscene.cam().anim_pos - vel;
            events.edit_scene_arm(0, &AE::PositionX, new_pos.x, &"", frame);
            events.edit_scene_arm(0, &AE::PositionY, new_pos.y, &"", frame);
        } else if cutscene.sel_arm() != None {
            let arm = cutscene.sel_arm().unwrap();
            events.edit_scene_arm(arm.id, &AE::PositionX, arm.anim_pos.x - vel.x, &"", frame);
            events.edit_scene_arm(arm.id, &AE::PositionY, arm.anim_pos.y - vel.y, &"", frame);
        }
    } else {
        renderer.editing_bone = false;
    }
}

fn render_camera(
    cutscene: &Cutscene,
    renderer: &mut Renderer,
    render_pass: &mut RenderPass,
    queue: &Queue,
) {
    let mut verts = vec![];
    let mut indices = vec![];
    let cs = &cutscene;
    let cam = &cutscene.cam();
    macro_rules! vert {
        ($p1:expr, $p2:expr) => {
            let pos = cam.anim_pos;
            let p1 = pos + $p1 / cam.anim_zoom;
            let p2 = pos + $p2 / cam.anim_zoom;
            add_line_vert(p1, p2, &cs.editor_camera, &mut verts, &mut indices);
        };
    }
    vert!(
        Vec2::new(-cam.anim_scale.x / 2., cam.anim_scale.y / 2.),
        Vec2::new(cam.anim_scale.x / 2., cam.anim_scale.y / 2.)
    );
    vert!(
        Vec2::new(cam.anim_scale.x / 2., -cam.anim_scale.y / 2.),
        Vec2::new(cam.anim_scale.x / 2., cam.anim_scale.y / 2.)
    );
    vert!(
        Vec2::new(-cam.anim_scale.x / 2., -cam.anim_scale.y / 2.),
        Vec2::new(cam.anim_scale.x / 2., -cam.anim_scale.y / 2.)
    );
    vert!(
        Vec2::new(-cam.anim_scale.x / 2., -cam.anim_scale.y / 2.),
        Vec2::new(-cam.anim_scale.x / 2., cam.anim_scale.y / 2.)
    );

    render_pass.set_bind_group(0, &renderer.generic_bindgroup, &[]);
    renderer::setup_render_buffer(&renderer.ring_buffer, &verts, &indices, queue);
    let buffer = &mut renderer.ring_buffer;
    renderer::draw(buffer, render_pass, 0, indices.len());
}

pub fn add_line_vert(
    p1: Vec2,
    p2: Vec2,
    camera: &Camera,
    line_verts: &mut Vec<Vertex>,
    line_indices: &mut Vec<u32>,
) {
    let v1 = renderer::vert(Some(p1), None, None);
    let v2 = renderer::vert(Some(p2), None, None);
    let aspect_ratio = camera.aspect_ratio();
    let wv1 = world_vert(v1, &camera, aspect_ratio, Vec2::default());
    let wv2 = world_vert(v2, &camera, aspect_ratio, Vec2::default());
    let (mut verts, mut indices) = renderer::draw_line(wv1.pos, wv2.pos);
    line_verts.append(&mut verts);
    renderer::add_offseted_indices(&mut indices, line_indices);
}

pub fn draw_rect(
    top_left: Vec2,
    bottom_right: Vec2,
    color: Color,
    camera: &Camera,
    indices: &mut Vec<u32>,
) -> Vec<Vertex> {
    renderer::add_offseted_indices(&mut vec![0, 1, 2, 1, 2, 3], indices);

    macro_rules! vert {
        ($pos:expr) => {
            renderer::vert(Some($pos), Some(color), Some(Vec2::new(0., 0.)))
        };
    }

    let aspect_ratio = camera.aspect_ratio();
    let verts = vec![
        vert!(Vec2::new(top_left.x, bottom_right.y)),
        vert!(Vec2::new(bottom_right.x, bottom_right.y)),
        vert!(Vec2::new(top_left.x, top_left.y)),
        vert!(Vec2::new(bottom_right.x, top_left.y)),
    ];
    vec![
        world_vert(verts[0], &camera, aspect_ratio, Vec2::default()),
        world_vert(verts[1], &camera, aspect_ratio, Vec2::default()),
        world_vert(verts[2], &camera, aspect_ratio, Vec2::default()),
        world_vert(verts[3], &camera, aspect_ratio, Vec2::default()),
    ]
}

pub fn render_stage(
    renderer: &Renderer,
    cutscene: &Cutscene,
    config: &Config,
    queue: &Queue,
    rp: &mut RenderPass,
    tabs: &Vec<ArmatureTab>,
    window: Vec2,
    screenshot: bool,
) {
    let res = cutscene.cam().scale;
    let res_ratio = res.x / res.y;
    let ratio_scale = window.x / (window.y * res_ratio);
    let camera = &Camera {
        pos: cutscene.cam().anim_pos,
        zoom: res.y / cutscene.cam().anim_zoom / 2.,
        on_ui: false,
        window: if screenshot {
            res
        } else {
            if window.x < window.y * res_ratio {
                res / window.x
            } else {
                window / res.y
            }
        },
    };

    for a in 1..cutscene.armatures.len() {
        let scenearm = &cutscene.armatures[a];
        if tabs.get(scenearm.arm_idx as usize) == None {
            continue;
        }

        let tab = &tabs[scenearm.arm_idx as usize];
        let mut pos = scenearm.anim_pos;
        let buffer = &scenearm.bone_buffer;
        let anim_bones = &scenearm.animated_bones;
        let mut scale = Vec2::new(scenearm.anim_scale.x, scenearm.anim_scale.y);
        if !screenshot && ratio_scale < 1. {
            // squash everything
            scale.y *= ratio_scale;
            pos.y *= ratio_scale;
        }
        utils::render_scene_arm(
            queue, rp, tab, anim_bones, camera, &config, 1., pos, scale, buffer,
        );
    }

    if !screenshot && cutscene.stage && cutscene.boundaries {
        let cam = &cutscene.cam();

        // camera should be at origin, for black bars to stay still
        let bb_cam = Camera {
            pos: Vec2::new(0., 0.),
            ..camera.clone()
        };

        rp.set_bind_group(0, &renderer.generic_bindgroup, &[]);
        let buf = &renderer.ring_buffer;
        let scale = (cam.scale) / cam.anim_zoom / 2.;
        let indices = &mut vec![];
        let mut verts = vec![];

        if cutscene.black_bars {
            if screenshot || ratio_scale > 1. {
                // vertical bars
                let aspect_ratio = window.x / window.y;
                let edge = window.x * aspect_ratio / cam.anim_zoom;
                let black = Color::new(0, 0, 0, 255);
                let left = (Vec2::new(-edge, 9999.), Vec2::new(-scale.x, -9999.));
                verts.extend_from_slice(&draw_rect(left.0, left.1, black, &bb_cam, indices));
                let right = (Vec2::new(scale.x, 9999.), Vec2::new(edge, -9999.));
                verts.extend_from_slice(&draw_rect(right.0, right.1, black, &bb_cam, indices));
            } else {
                // horizontal bars
                let aspect_ratio = window.x / window.y;
                let edge = window.x / aspect_ratio / cam.anim_zoom;
                let black = Color::new(0, 0, 0, 255);
                let scale_y = scale.y * ratio_scale;
                let top = (Vec2::new(-edge, 9999.), Vec2::new(edge, scale_y));
                verts.extend_from_slice(&draw_rect(top.0, top.1, black, &bb_cam, indices));
                let bottom = (Vec2::new(-edge, -9999.), Vec2::new(edge, -scale_y));
                verts.extend_from_slice(&draw_rect(bottom.0, bottom.1, black, &bb_cam, indices));
            }
        } else {
            macro_rules! vert {
                ($p1:expr, $p2:expr) => {
                    add_line_vert($p1, $p2, &bb_cam, &mut verts, indices);
                };
            }
            if ratio_scale > 1. {
                vert!(Vec2::new(scale.x, -scale.y), Vec2::new(scale.x, scale.y));
                vert!(Vec2::new(-scale.x, -scale.y), Vec2::new(-scale.x, scale.y));
            } else {
                let scale_y = scale.y * ratio_scale;
                vert!(Vec2::new(-scale.x, scale_y), Vec2::new(scale.x, scale_y));
                vert!(Vec2::new(-scale.x, -scale_y), Vec2::new(scale.x, -scale_y));
            }
        }

        renderer::setup_render_buffer(&buf, &verts, &indices, queue);
        renderer::draw(buf, rp, 0, indices.len());
    }
}
