use wgpu::{Queue, RenderPass};

use crate::*;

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
    for a in 0..cutscene.armatures.len() {
        let scenearm = &cutscene.armatures[a];
        if scenearm.arm_idx == -1 {
            continue;
        }

        let tab = &tabs[scenearm.arm_idx as usize];
        let pos = scenearm.anim_pos;
        let buffer = &scenearm.bone_buffer;
        let anim_bones = &scenearm.animated_bones;
        utils::render_scene_arm(queue, rp, tab, anim_bones, camera, &config, 1., pos, buffer);
    }

    // move camera
    if input.right_down && !input.mouse_pressed_on_ui {
        let vel = renderer::mouse_vel(&input, &camera) * camera.zoom;
        events.edit_cutscene_editor_camera(camera.pos + vel, camera.zoom);
    }

    // move armature
    if input.left_down && !input.mouse_pressed_on_ui && cutscene.sel_arm() != None {
        let vel = renderer::mouse_vel(&input, &camera) * camera.zoom;
        let arm = cutscene.sel_arm().unwrap();
        let frame = cutscene.sel_anim_frame;
        type AE = AnimElement;
        events.edit_scene_arm(arm.id, &AE::PositionX, arm.pos.x - vel.x, &"", frame);
        events.edit_scene_arm(arm.id, &AE::PositionY, arm.pos.y - vel.y, &"", frame);
    }
}
