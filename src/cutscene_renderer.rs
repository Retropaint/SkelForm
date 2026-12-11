use wgpu::{Queue, RenderPass};

use crate::*;

pub fn render(
    renderer: &mut Renderer,
    cutscene: &Cutscene,
    camera: &Camera,
    config: &Config,
    queue: &Queue,
    render_pass: &mut RenderPass,
    tabs: &Vec<ArmatureTab>,
) {
    renderer::draw_gridline(render_pass, renderer, camera, config, queue);
    for a in 0..cutscene.armatures.len() {
        let tab = &tabs[cutscene.armatures[a].arm_idx];
        let camera = &cutscene.editor_camera;
        utils::render_armature(queue, render_pass, tab, camera, &config, 1.);
    }
}
