use crate::{
    shared::{CutsceneArmature, EventState, Vec2},
    ui::EguiUi,
};

pub fn draw(
    ui: &mut egui::Ui,
    shared_ui: &mut crate::Ui,
    scenearm: &CutsceneArmature,
    events: &mut EventState,
) {
    ui.heading("Armature");
    ui.separator();

    ui.horizontal(|ui| {
        ui.label("Position:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // position X
            let (edited, value, _) =
                ui.float_input("scenearmY".to_string(), shared_ui, scenearm.pos.y, 1., None);
            ui.label("Y:");
            if edited {
                events.move_cutscene_armature(Vec2::new(scenearm.pos.x, value));
            }

            // position Y
            let (edited, value, _) =
                ui.float_input("scenearmX".to_string(), shared_ui, scenearm.pos.x, 1., None);
            ui.label("X:");
            if edited {
                events.move_cutscene_armature(Vec2::new(value, scenearm.pos.y));
            }
        });
    });
}
