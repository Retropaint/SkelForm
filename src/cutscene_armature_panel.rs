use crate::{
    shared::{Cutscene, CutsceneArmature, EventState, Vec2},
    ui::{EguiUi, TextInputOptions},
};

pub fn draw(
    ui: &mut egui::Ui,
    shared_ui: &mut crate::Ui,
    cutscene: &Cutscene,
    scenearm: &CutsceneArmature,
    events: &mut EventState,
) {
    ui.heading("Armature");
    ui.separator();

    ui.horizontal(|ui| {
        ui.label("Name:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let name = scenearm.name.clone();

            let (edited, value, _) =
                ui.text_input("scenearmname".to_string(), shared_ui, name, None);
            if edited {
                events.rename_scene_arm(cutscene.sel_arm_idx, value);
            }
        });
    });

    // Position fields
    ui.horizontal(|ui| {
        ui.label("Position:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let pos = scenearm.anim_pos;

            // position X
            let (edited, value, _) =
                ui.float_input("scenearmY".to_string(), shared_ui, pos.y, 1., None);
            ui.label("Y:");
            if edited {
                events.move_cutscene_armature(Vec2::new(pos.x, value));
            }

            // position Y
            let (edited, value, _) =
                ui.float_input("scenearmX".to_string(), shared_ui, pos.x, 1., None);
            ui.label("X:");
            if edited {
                events.move_cutscene_armature(Vec2::new(value, pos.y));
            }
        });
    });
}
