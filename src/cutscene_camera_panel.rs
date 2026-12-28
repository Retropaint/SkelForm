use crate::{
    shared::{AnimElement, Cutscene, EventState},
    ui::EguiUi,
};

pub fn draw(
    ui: &mut egui::Ui,
    shared_ui: &mut crate::Ui,
    cutscene: &Cutscene,
    events: &mut EventState,
) {
    let frame = cutscene.sel_anim_frame;

    ui.heading("Camera");
    ui.separator();

    // Position fields
    ui.horizontal(|ui| {
        ui.label("Position:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let pos = cutscene.cam().anim_pos;

            // position Y
            let (edited, value, _) = ui.float_input("posX".to_string(), shared_ui, pos.y, 1., None);
            ui.label("Y:");
            if edited {
                events.save_edited_scene_arm();
                events.edit_scene_arm(0, &AnimElement::PositionY, value, "", frame);
            }

            // position X
            let (edited, value, _) = ui.float_input("posY".to_string(), shared_ui, pos.x, 1., None);
            ui.label("X:");
            if edited {
                events.save_edited_scene_arm();
                events.edit_scene_arm(0, &AnimElement::PositionX, value, "", frame);
            }
        });
    });

    // Size fields
    ui.horizontal(|ui| {
        ui.label("Resolution:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let size = cutscene.cam().anim_scale;

            // position Y
            let (edited, value, _) =
                ui.float_input("sizeY".to_string(), shared_ui, size.y, 1., None);
            ui.label("Y:");
            if edited {
                events.save_edited_scene_arm();
                events.edit_scene_arm(0, &AnimElement::ScaleY, value, "", frame);
            }

            // position X
            let (edited, value, _) =
                ui.float_input("sizeX".to_string(), shared_ui, size.x, 1., None);
            ui.label("X:");
            if edited {
                events.save_edited_scene_arm();
                events.edit_scene_arm(0, &AnimElement::ScaleX, value, "", frame);
            }
        });
    });

    // Zoom
    ui.horizontal(|ui| {
        ui.label("Zoom:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let zoom = cutscene.cam().anim_zoom;

            // position Y
            let (edited, value, _) = ui.float_input("zoom".to_string(), shared_ui, zoom, 1., None);
            if edited {
                events.save_edited_scene_arm();
                events.edit_scene_arm(0, &AnimElement::Zindex, value, "", frame);
            }
        });
    });
}
