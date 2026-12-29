//! UI cutscene panel.

use egui::*;

use crate::{
    shared::Vec2,
    ui::{self, EguiUi},
    utils,
};

use crate::shared::*;

const HIGHLIGHT: Color = Color::new(50, 50, 50, 0);

pub fn draw(
    egui_ctx: &Context,
    events: &mut EventState,
    config: &Config,
    cutscene: &Cutscene,
    shared_ui: &mut crate::Ui,
    camera: &Camera,
) {
    let min_default_size = 175.;
    let panel_id = "Armature";
    let side_panel: egui::SidePanel;
    match config.layout {
        UiLayout::Split | UiLayout::Left => {
            side_panel = egui::SidePanel::left(panel_id)
                .default_width(min_default_size)
                .min_width(min_default_size)
                .max_width(min_default_size + 100.)
                .resizable(true);
        }
        UiLayout::Right => {
            side_panel = egui::SidePanel::right(panel_id)
                .default_width(min_default_size)
                .min_width(min_default_size)
                .max_width(min_default_size + 100.)
                .resizable(true);
        }
    }

    let panel = side_panel.resizable(true).show(egui_ctx, |ui| {
        if shared_ui.startup_window || shared_ui.armature_panel_rect == None {
            shared_ui.armature_panel_rect = Some(ui.min_rect());
            return;
        }

        let gradient = config.colors.gradient.into();
        ui.gradient(ui.ctx().content_rect(), Color32::TRANSPARENT, gradient);
        ui.add_space(3.);

        ui.horizontal(|ui| {
            ui.heading("Scene");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let combo_box = egui::ComboBox::new("new_tex", "")
                    .selected_text(shared_ui.loc("new"))
                    .width(40.);
                combo_box.show_ui(ui, |ui| {
                    let mut selected = -1;
                    ui.selectable_value(&mut selected, 0, shared_ui.loc("style_panel.import"));
                    ui.selectable_value(&mut selected, 1, shared_ui.loc("style_panel.empty"));
                    if selected == 0 {
                        #[cfg(target_arch = "wasm32")]
                        crate::clickFileInput(false);
                        #[cfg(not(target_arch = "wasm32"))]
                        utils::open_import_dialog(&shared_ui.file_paths, &shared_ui.file_type);
                    } else if selected == 1 {
                        events.new_scene_arm();
                        //shared_ui.rename_id = "texture_".to_owned() + &len.to_string();
                    }
                });
            });
        });
        ui.add_space(3.);

        let scroll_area = egui::ScrollArea::both()
            .min_scrolled_height(0.)
            .max_height(ui.available_height() - 15.);
        let area = scroll_area.show(ui, |ui| {
            // hierarchy
            let frame = Frame::default().inner_margin(5.);
            let (zone, _) = ui.dnd_drop_zone::<i32, _>(frame, |ui| {
                ui.set_width(ui.available_width());

                // make frame always take up available top-side space
                ui.set_min_height(ui.available_height());
                draw_hierarchy(ui, shared_ui, &cutscene, &config, events);
                ui.add_space(4.);
            });

            zone
        });

        shared_ui.pointer_on_armature = area.inner.response.contains_pointer();
        ui.add_space(2.);
        shared_ui.armature_panel_rect = Some(ui.min_rect());
    });

    ui::draw_resizable_panel(panel_id, panel, events, &egui_ctx, camera);
}

pub fn draw_hierarchy(
    ui: &mut egui::Ui,
    shared_ui: &mut crate::Ui,
    cutscene: &Cutscene,
    config: &Config,
    events: &mut EventState,
) {
    ui.set_min_width(ui.available_width());
    let mut def_line_col = config.colors.dark_accent;
    def_line_col += Color::new(20, 20, 20, 0);
    let mut hovering = false;

    for a in 0..cutscene.armatures.len() {
        let mut selected_col = config.colors.dark_accent;
        if shared_ui.hovering_scene_arm == a as i32 {
            selected_col += Color::new(20, 20, 20, 0);
        }
        if cutscene.sel_arm_idx == a as i32 {
            selected_col += Color::new(20, 20, 20, 0);
        }

        // armature button
        let is_hovering = shared_ui.hovering_scene_arm == a as i32;
        let is_selected = cutscene.sel_arm_idx == a as i32;
        let name = if cutscene.armatures[a].name != "" {
            &cutscene.armatures[a].name
        } else {
            "New Armature"
        };
        let button = panel_button(is_hovering, is_selected, name, config, ui);
        if button.hovered() {
            hovering = true;
            shared_ui.hovering_scene_arm = a as i32;
        }
        if button.clicked() {
            events.select_cutscene_armature(a as i32);
        }
        if button.secondary_clicked() {
            shared_ui.context_menu.show(&format!("scenearm_{}", a));
        }
    }

    if !hovering {
        shared_ui.hovering_scene_arm = -1;
    }
}

pub fn panel_button(
    is_hovering: bool,
    is_selected: bool,
    label: &str,
    config: &Config,
    ui: &mut egui::Ui,
) -> egui::Response {
    let mut selected_col = config.colors.dark_accent;
    if is_hovering {
        selected_col += Color::new(20, 20, 20, 0);
    }
    if is_selected {
        selected_col += Color::new(20, 20, 20, 0);
    }

    let width = ui.available_width();

    egui::Frame::new()
        .fill(selected_col.into())
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_width(width);
                ui.set_height(21.);
                ui.add_space(5.);
                ui.label(label)
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

// returns whether this label was clicked on
pub fn bone_label(
    icon: &str,
    interactable: bool,
    ui: &mut egui::Ui,
    id: String,
    offset: Vec2,
    desc: &str,
    color: Color,
) -> bool {
    // draw icon
    let rect = ui.painter().text(
        ui.cursor().min + Vec2::new(offset.x, offset.y).into(),
        egui::Align2::LEFT_BOTTOM,
        icon,
        egui::FontId::default(),
        color.into(),
    );

    if !interactable {
        return false;
    }

    // set sense based on whether it should be interactable
    let sense = if interactable {
        egui::Sense::click()
    } else {
        egui::Sense::empty()
    };
    let rect = ui
        .interact(rect, id.into(), sense)
        .on_hover_cursor(egui::CursorIcon::PointingHand);

    // show tooltip if hovered
    if rect.contains_pointer() && desc != "" {
        rect.show_tooltip_text(desc);
    }

    // highlight if hovered/focused
    if interactable && (rect.hovered() || rect.has_focus()) {
        ui.painter().text(
            ui.cursor().min + Vec2::new(offset.x, offset.y).into(),
            egui::Align2::LEFT_BOTTOM,
            icon,
            egui::FontId::default(),
            (color + HIGHLIGHT).into(),
        );
    }
    rect.clicked()
}
