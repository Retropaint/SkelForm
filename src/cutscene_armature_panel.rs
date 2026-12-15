use crate::{shared::CutsceneArmature, ui::EguiUi};

pub fn draw(ui: &mut egui::Ui, shared_ui: &mut crate::Ui, scenearm: &CutsceneArmature) {
    ui.heading("Armature");
    ui.separator();

    ui.horizontal(|ui| {
        ui.label("Position:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.float_input("scenearmY".to_string(), shared_ui, scenearm.pos.y, 1., None);
            ui.label("Y:");
            ui.float_input("scenearmX".to_string(), shared_ui, scenearm.pos.x, 1., None);
            ui.label("X:");
        });
    });
}
