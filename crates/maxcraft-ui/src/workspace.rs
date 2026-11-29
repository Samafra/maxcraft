use crate::menus::{self, Entry};
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

pub struct Workspace {
    panel: usize,
    category: usize,
    primitive: Option<&'static str>,
    active_view: usize,
    maximized: bool,
    scene: bool,
    ribbon: bool,
    commands: bool,
    track: bool,
    grid: bool,
    frame: i32,
    auto_key: bool,
    set_key: bool,
    coords: [f32; 3],
    locale: Locale,
    pending_action: Option<&'static str>,
    object_name: String,
    selected_tool: &'static str,
    main_toolbar: bool,
    selection_filter: &'static str,
    coordinate_system: &'static str,
    geometry_group: &'static str,
    object_color: [u8; 3],
}

impl Workspace {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            panel: 0, category: 0, primitive: None, active_view: 3,
            maximized: false, scene: true, ribbon: false, commands: true,
            track: true, grid: true, frame: 0, auto_key: false, set_key: false,
            coords: [0.0; 3], locale: Locale::default(), pending_action: None,
            object_name: String::new(), selected_tool: "Select",
            main_toolbar: true, selection_filter: "All", coordinate_system: "View",
            geometry_group: "Standard Primitives", object_color: theme::OBJECT_COLOR,
        }
    }

    fn pending(&mut self, label: &'static str) {
        self.pending_action = Some(label);
    }

    fn status(&self) -> String {
        match self.pending_action {
            Some(key) => format!("{} - {}", self.locale.text(key), self.locale.text("not implemented (UI phase)")),
            None => self.locale.text("UI prototype - no scene engine").to_owned(),
        }
    }

    fn dispatch(&mut self, label: &'static str) {
        match label {
            "Scene Explorer" => self.scene = !self.scene,
            "Ribbon" => self.ribbon = !self.ribbon,
            "Main Toolbar" => self.main_toolbar = !self.main_toolbar,
            "Command Panel" => self.commands = !self.commands,
            "Track Bar" => self.track = !self.track,
            "Show Grids" => self.grid = !self.grid,
            "Auto Key" => self.auto_key = !self.auto_key,
            "Set Key" => self.set_key = !self.set_key,
            _ => self.pending(label),
        }
    }

    fn menu_entries(&mut self, ui: &mut egui::Ui, entries: &[Entry]) {
        let locale = self.locale;
        for entry in entries {
            match *entry {
                Entry::Action(label) => {
                    if ui.button(locale.text(label)).clicked() {
                        self.dispatch(label);
                        ui.close_menu();
                    }
                }
                Entry::Submenu(label, children) => {
                    ui.menu_button(locale.text(label), |ui| self.menu_entries(ui, children));
                }
                Entry::Separator => { ui.separator(); }
            }
        }
    }

    fn command_panel(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
            for (index, name) in menus::PANELS.iter().enumerate() {
                if crate::icons::button(ui, name, locale.text(name), self.panel == index, Vec2::splat(theme::PANEL_TAB_SIZE)).clicked() {
                    self.panel = index;
                }
            }
        });
        ui.separator();
        if self.panel == 0 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
                for (index, name) in menus::CATEGORIES.iter().enumerate() {
                    if crate::icons::button(ui, name, locale.text(name), self.category == index, Vec2::splat(theme::CATEGORY_TAB_SIZE)).clicked() {
                        self.category = index;
                        self.primitive = None;
                    }
                }
            });
            ui.separator();
            if self.category == 0 {
                egui::ComboBox::from_id_salt("geometry_group")
                    .width(theme::GEOMETRY_SELECTOR_WIDTH)
                    .selected_text(locale.text(self.geometry_group))
                    .show_ui(ui, |ui| {
                        for group in menus::GEOMETRY_GROUPS {
                            if ui.selectable_value(&mut self.geometry_group, *group, locale.text(group)).changed() {
                                self.primitive = None;
                            }
                        }
                    });
                if self.geometry_group != "Standard Primitives" {
                    ui.label(locale.text("Category controls pending"));
                    return;
                }
                egui::CollapsingHeader::new(locale.text("Object Type")).default_open(true).show(ui, |ui| {
                    egui::Grid::new("primitive_grid").num_columns(2).show(ui, |ui| {
                        for (i, name) in menus::PRIMITIVES.iter().enumerate() {
                            let fill = if self.primitive == Some(*name) { theme::SELECTION } else { theme::INACTIVE_WIDGET };
                            if ui.add_sized(
                                [theme::PRIMITIVE_BUTTON_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT],
                                egui::Button::new(locale.text(name)).fill(fill),
                            ).clicked() {
                                self.primitive = Some(*name);
                                self.pending(name);
                            }
                            if i % 2 == 1 { ui.end_row(); }
                        }
                        ui.end_row();
                    });
                });
                egui::CollapsingHeader::new(locale.text("Name and Color")).default_open(true).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - theme::COLOR_CONTROL_RESERVE).max(theme::NAME_MIN_WIDTH);
                        ui.add_sized([width, theme::PRIMITIVE_BUTTON_HEIGHT], egui::TextEdit::singleline(&mut self.object_name));
                        ui.color_edit_button_srgb(&mut self.object_color).on_hover_text(locale.text("Object Color"));
                    });
                    ui.label(locale.text("No object selected"));
                });
                egui::CollapsingHeader::new(locale.text("Creation Method")).show(ui, |ui| {
                    ui.label(locale.text("Pending geometry engine"));
                });
                egui::CollapsingHeader::new(locale.text("Parameters")).default_open(true).show(ui, |ui| {
                    ui.label(locale.text("Parameters will appear when implemented."));
                });
            } else {
                ui.label(locale.text(menus::CATEGORIES[self.category]));
                ui.label(locale.text("Category controls pending"));
            }
        } else {
            ui.heading(locale.text(menus::PANELS[self.panel]));
            if self.panel == 1 {
                ui.label(locale.text("Modifier List"));
                ui.add_enabled(false, egui::Button::new(locale.text("Select a modifier")));
                ui.separator();
                ui.label(locale.text("Modifier stack - no object selected"));
            } else {
                ui.label(locale.text("Panel controls pending"));
            }
        }
    }

    fn draw_view(&mut self, ui: &mut egui::Ui, rect: Rect, index: usize) {
        let locale = self.locale;
        let names = ["Top", "Front", "Left", "Perspective"];
        let response = ui.interact(rect, ui.id().with(("viewport", index)), egui::Sense::click());
        if response.clicked() || response.secondary_clicked() { self.active_view = index; }
        if response.double_clicked() {
            self.active_view = index;
            self.maximized = !self.maximized;
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, if index == 3 { theme::VIEW_PERSPECTIVE } else { theme::VIEW_ORTHOGRAPHIC });
        if self.grid && rect.width() > 40.0 && rect.height() > 40.0 {
            crate::viewport_preview::draw_grid(&painter, rect, index);
        }
        let border = if self.active_view != index {
            theme::INACTIVE_BORDER
        } else if self.auto_key || self.set_key {
            theme::KEY_ACTIVE_BORDER
        } else {
            theme::ACTIVE_BORDER
        };
        painter.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(theme::VIEW_BORDER, border), egui::StrokeKind::Inside);
        let label = format!("[+] [{}] [{}] [{}]", locale.text(names[index]), locale.text("Standard"),
            locale.text(if index == 3 { "Default Shading" } else { "Wireframe" }));
        painter.text(rect.left_top() + Vec2::new(7.0, 5.0), egui::Align2::LEFT_TOP,
            label, egui::FontId::proportional(theme::VIEW_LABEL_SIZE), theme::TEXT);
        crate::viewport_preview::draw_axes(&painter, rect, index);
        response.context_menu(|ui| {
            for name in ["Move", "Rotate", "Scale", "Object Properties", "Hide Selection"] {
                if ui.button(locale.text(name)).clicked() { self.pending(name); ui.close_menu(); }
            }
        });
    }
}

impl eframe::App for Workspace {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let locale = self.locale;
        if !ctx.wants_keyboard_input() {
            if ctx.input(|input| input.modifiers.alt && !input.modifiers.ctrl
                && !input.modifiers.shift && !input.modifiers.mac_cmd
                && input.key_pressed(egui::Key::W)) {
                self.maximized = !self.maximized;
            }
            if ctx.input(|input| input.modifiers.is_none() && input.key_pressed(egui::Key::G)) {
                self.grid = !self.grid;
            }
        }
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.strong("MaxCraft");
                for (name, entries) in menus::MENUS {
                    ui.menu_button(locale.text(name), |ui| {
                        self.menu_entries(ui, entries);
                        if *name == "Customize" {
                            ui.separator();
                            ui.menu_button(locale.text("Language"), |ui| {
                                for language in Locale::ALL {
                                    if ui.selectable_label(self.locale == language, language.native_name()).clicked() {
                                        self.locale = language;
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                    });
                }
            });
            ui.separator();
            if self.main_toolbar {
                egui::ScrollArea::horizontal().id_salt("main_toolbar_scroll").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
                        for name in menus::TOOLS {
                            let is_mode = matches!(*name, "Select" | "Region" | "Move" | "Rotate" | "Scale");
                            if crate::icons::button(ui, name, locale.text(name), is_mode && self.selected_tool == *name, Vec2::splat(theme::TOOL_BUTTON_SIZE)).clicked() {
                                if is_mode { self.selected_tool = name; }
                                self.pending(name);
                            }
                            match *name {
                                "Redo" | "Region" | "Align" => { ui.separator(); }
                                "Unlink" => {
                                    ui.separator();
                                    egui::ComboBox::from_id_salt("selection_filter")
                                        .width(theme::FILTER_WIDTH)
                                        .selected_text(locale.text(self.selection_filter))
                                        .show_ui(ui, |ui| {
                                            for filter in menus::SELECTION_FILTERS {
                                                ui.selectable_value(&mut self.selection_filter, *filter, locale.text(filter));
                                            }
                                        }).response.on_hover_text(locale.text("Selection Filter"));
                                }
                                "Scale" => {
                                    egui::ComboBox::from_id_salt("reference_coordinates")
                                        .width(theme::COORDINATE_WIDTH)
                                        .selected_text(locale.text(self.coordinate_system))
                                        .show_ui(ui, |ui| {
                                            for system in menus::COORDINATE_SYSTEMS {
                                                ui.selectable_value(&mut self.coordinate_system, *system, locale.text(system));
                                            }
                                        }).response.on_hover_text(locale.text("Reference Coordinate System"));
                                    ui.separator();
                                }
                                _ => {}
                            }
                        }
                        ui.separator();
                        if crate::icons::button(ui, "Ribbon", locale.text("Ribbon"), self.ribbon, Vec2::splat(theme::TOOL_BUTTON_SIZE)).clicked() {
                            self.ribbon = !self.ribbon;
                        }
                    });
                });
            }
            if self.ribbon {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    for name in ["Modeling", "Freeform", "Selection", "Object Paint", "Populate"] {
                        if ui.button(locale.text(name)).clicked() { self.pending(name); }
                    }
                });
            }
        });
        egui::TopBottomPanel::bottom("animation_status").show(ctx, |ui| {
            if self.track {
                ui.add(egui::Slider::new(&mut self.frame, 0..=100).text(locale.text("Frame")));
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::TRACK_HEIGHT), egui::Sense::hover());
                let p = ui.painter_at(rect);
                p.rect_filled(rect, 0.0, theme::TRACK_BACKGROUND);
                for i in 0..=100 {
                    let x = rect.left() + theme::TRACK_END_PADDING
                        + (rect.width() - 2.0 * theme::TRACK_END_PADDING).max(0.0) * i as f32 / 100.0;
                    let h = if i % 10 == 0 { 9.0 } else { 4.0 };
                    p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.top() + h)], Stroke::new(theme::TRACK_TICK_STROKE, theme::TRACK_TICK));
                    if i % 10 == 0 {
                        p.text(Pos2::new(x, rect.top() + 10.0), egui::Align2::CENTER_TOP, i.to_string(), egui::FontId::monospace(theme::TRACK_LABEL_SIZE), theme::TEXT);
                    }
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(self.status());
                for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.add(egui::DragValue::new(&mut self.coords[i]).prefix(format!("{axis}: ")));
                }
                ui.toggle_value(&mut self.auto_key, locale.text("Auto Key"));
                ui.toggle_value(&mut self.set_key, locale.text("Set Key"));
                if ui.button("|<").clicked() { self.frame = 0; }
                if ui.button("<").clicked() { self.frame = (self.frame - 1).max(0); }
                if ui.button(">").clicked() { self.frame = (self.frame + 1).min(100); }
                if ui.button(">|").clicked() { self.frame = 100; }
                if ui.button(locale.text("Maximize Viewport")).clicked() { self.maximized = !self.maximized; }
            });
        });
        if self.scene {
            egui::SidePanel::left("scene_explorer").default_width(theme::EXPLORER_WIDTH).resizable(true).show(ctx, |ui| {
                ui.heading(locale.text("Scene Explorer"));
                ui.separator();
                ui.label(format!("{}                         {}", locale.text("Name"), locale.text("Type")));
                ui.weak(locale.text("Empty scene"));
                ui.separator();
                ui.label(locale.text("Viewport Layouts"));
                if ui.button(locale.text("Four Views")).clicked() { self.maximized = false; }
                if ui.button(locale.text("Single View")).clicked() { self.maximized = true; }
            });
        }
        if self.commands {
            egui::SidePanel::right("commands").default_width(theme::COMMAND_WIDTH).resizable(true).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.command_panel(ui));
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
            if self.maximized {
                self.draw_view(ui, rect, self.active_view);
            } else {
                let mid = rect.center();
                let regions = [
                    Rect::from_min_max(rect.min, mid),
                    Rect::from_min_max(Pos2::new(mid.x, rect.top()), Pos2::new(rect.right(), mid.y)),
                    Rect::from_min_max(Pos2::new(rect.left(), mid.y), Pos2::new(mid.x, rect.bottom())),
                    Rect::from_min_max(mid, rect.max),
                ];
                for (i, region) in regions.into_iter().enumerate() {
                    self.draw_view(ui, region, i);
                }
            }
        });
    }
}
