use crate::{
    shared::{AnimElement, ArmatureTab, Cutscene, CutsceneArmature, EventState, Vec2},
    ui::{EguiUi, TextInputOptions},
};

pub fn draw(
    ui: &mut egui::Ui,
    shared_ui: &mut crate::Ui,
    cutscene: &Cutscene,
    scenearm: &CutsceneArmature,
    events: &mut EventState,
    tabs: &Vec<ArmatureTab>,
) {
    let frame = cutscene.sel_anim_frame;
    let arm_id = cutscene.sel_arm().unwrap().id;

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

            // position Y
            let (edited, value, _) =
                ui.float_input("scenearmY".to_string(), shared_ui, pos.y, 1., None);
            ui.label("Y:");
            if edited {
                events.edit_scene_arm(arm_id, &AnimElement::PositionY, value, "", frame);
            }

            // position X
            let (edited, value, _) =
                ui.float_input("scenearmX".to_string(), shared_ui, pos.x, 1., None);
            ui.label("X:");
            if edited {
                events.edit_scene_arm(arm_id, &AnimElement::PositionX, value, "", frame);
            }
        });
    });

    ui.horizontal(|ui| {
        ui.label("Animation:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut value = scenearm.anim_playing_anim;
            let tab_arm = &tabs[scenearm.arm_idx as usize].armature;
            let name = if scenearm.anim_playing_anim == -1 {
                "None".to_string()
            } else {
                tab_arm.animations[value as usize].name.to_string()
            };
            let dropdown = egui::ComboBox::new("playinganim", "").selected_text(name);
            dropdown.show_ui(ui, |ui| {
                for a in 0..tab_arm.animations.len() {
                    let button =
                        ui.selectable_value(&mut value, a as i32, &tab_arm.animations[a].name);
                    if button.clicked() {
                        let pa = &AnimElement::PlayingAnim;
                        events.edit_scene_arm(arm_id, pa, value as f32, "", frame);
                    };
                }
            });
        });
    });
}
