use crate::{
    shared::{AnimElement, Armature, ArmatureTab, Cutscene, CutsceneArmature, EventState},
    ui::EguiUi,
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
                events.save_edited_scene_arm();
                events.edit_scene_arm(arm_id, &AnimElement::PositionY, value, "", frame);
            }

            // position X
            let (edited, value, _) =
                ui.float_input("scenearmX".to_string(), shared_ui, pos.x, 1., None);
            ui.label("X:");
            if edited {
                events.save_edited_scene_arm();
                events.edit_scene_arm(arm_id, &AnimElement::PositionX, value, "", frame);
            }
        });
    });

    // Scale fields
    ui.horizontal(|ui| {
        ui.label("Scale:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let scale = scenearm.anim_scale;

            // position Y
            let (edited, value, _) =
                ui.float_input("scaleY".to_string(), shared_ui, scale.y, 1., None);
            ui.label("Y:");
            if edited {
                events.save_edited_scene_arm();
                events.edit_scene_arm(arm_id, &AnimElement::ScaleY, value, "", frame);
            }

            // position X
            let (edited, value, _) =
                ui.float_input("scaleX".to_string(), shared_ui, scale.x, 1., None);
            ui.label("X:");
            if edited {
                events.save_edited_scene_arm();
                events.edit_scene_arm(arm_id, &AnimElement::ScaleX, value, "", frame);
            }
        });
    });

    // armature filename
    ui.horizontal(|ui| {
        ui.label("Armature:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut value = scenearm.filename.clone();
            let dropdown = egui::ComboBox::new("armfilename", "").selected_text(&scenearm.filename);
            dropdown.show_ui(ui, |ui| {
                for t in 0..tabs.len() {
                    let filename = tabs[t].armature.filename();
                    let button = ui.selectable_value(&mut value, filename.clone(), &filename);
                    if button.clicked() {
                        let af = &AnimElement::ArmFilename;
                        events.save_edited_scene_arm();
                        events.edit_scene_arm(arm_id, af, 0., &value, frame);
                    };
                }
            });
        });
    });

    // animation dropdown
    ui.add_enabled_ui(cutscene.animating, |ui| {
        ui.horizontal(|ui| {
            ui.label("Animation:");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut value = scenearm.anim_playing_anim;
                let tab_arm = if tabs.get(scenearm.arm_idx as usize) != None {
                    &tabs[scenearm.arm_idx as usize].armature
                } else {
                    &Armature::default()
                };
                let name = if tab_arm.animations.get(value as usize) != None {
                    tab_arm.animations[value as usize].name.to_string()
                } else {
                    "None".to_string()
                };
                let dropdown = egui::ComboBox::new("playinganim", "").selected_text(name);
                dropdown.show_ui(ui, |ui| {
                    for a in 0..tab_arm.animations.len() {
                        let button =
                            ui.selectable_value(&mut value, a as i32, &tab_arm.animations[a].name);
                        if button.clicked() {
                            let pa = &AnimElement::PlayingAnim;
                            events.save_edited_scene_arm();
                            events.edit_scene_arm(arm_id, pa, value as f32, "", frame);
                        };
                    }
                });
            });
        });
    });
}
