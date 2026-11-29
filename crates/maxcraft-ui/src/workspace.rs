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
            for (index, name) in menus::PANELS.iter().enumerate() {
                if ui.selectable_label(self.panel == index, locale.text(name)).clicked() {
                    self.panel = index;
                }
            }
        });
        ui.separator();
        if self.panel == 0 {
            ui.horizontal_wrapped(|ui| {
                for (index, name) in menus::CATEGORIES.iter().enumerate() {
                    if ui.selectable_label(self.category == index, locale.text(name)).clicked() {
                        self.category = index;
                        self.primitive = None;
                    }
                }
            });
            ui.separator();
            if self.category == 0 {
                ui.label(locale.text("Standard Primitives"));
                egui::CollapsingHeader::new(locale.text("Object Type")).default_open(true).show(ui, |ui| {
                    egui::Grid::new("primitive_grid").num_columns(2).show(ui, |ui| {
                        for (i, name) in menus::PRIMITIVES.iter().enumerate() {
                            if ui.selectable_label(self.primitive == Some(*name), locale.text(name)).clicked() {
                                self.primitive = Some(*name);
                                self.pending(name);
                            }
                            if i % 2 == 1 { ui.end_row(); }
                        }
                        ui.end_row();
                    });
                });
                egui::CollapsingHeader::new(locale.text("Name and Color")).default_open(true).show(ui, |ui| {
                    ui.text_edit_singleline(&mut self.object_name);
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
        if response.clicked() { self.active_view = index; }
        if response.double_clicked() {
            self.active_view = index;
            self.maximized = !self.maximized;
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, if index == 3 { theme::VIEW_PERSPECTIVE } else { theme::VIEW_ORTHOGRAPHIC });
        let center = rect.center();
        if self.grid && rect.width() > 40.0 && rect.height() > 40.0 {
            let grid = Stroke::new(theme::GRID_STROKE, theme::GRID);
            if index == 3 {
                let horizon = rect.top() + rect.height() * 0.40;
                for i in -12..=12 {
                    painter.line_segment([Pos2::new(center.x + i as f32 * 5.0, horizon),
                        Pos2::new(center.x + i as f32 * 55.0, rect.bottom())], grid);
                }
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    let y = horizon + (rect.bottom() - horizon) * t * t;
                    painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], grid);
                }
            } else {
                for i in -40..=40 {
                    let x = center.x + i as f32 * theme::GRID_STEP;
                    let y = center.y + i as f32 * theme::GRID_STEP;
                    if x >= rect.left() && x <= rect.right() {
                        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], grid);
                    }
                    if y >= rect.top() && y <= rect.bottom() {
                        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], grid);
                    }
                }
            }
        }
        let border = if self.active_view == index { theme::ACTIVE_BORDER } else { theme::INACTIVE_BORDER };
        painter.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(theme::VIEW_BORDER, border), egui::StrokeKind::Inside);
        let label = format!("[+] [{}] [{}] [{}]", locale.text(names[index]), locale.text("Standard"),
            locale.text(if index == 3 { "Default Shading" } else { "Wireframe" }));
        painter.text(rect.left_top() + Vec2::new(7.0, 5.0), egui::Align2::LEFT_TOP,
            label, egui::FontId::proportional(theme::VIEW_LABEL_SIZE), theme::TEXT);
        let origin = rect.left_bottom() + Vec2::new(21.0, -21.0);
        for (v, color, name) in [
            (Vec2::new(16.0, 0.0), theme::AXIS_X, "X"),
            (Vec2::new(0.0, -16.0), theme::AXIS_YZ, if index == 0 { "Y" } else { "Z" }),
        ] {
            painter.line_segment([origin, origin + v], Stroke::new(theme::AXIS_STROKE, color));
            painter.text(origin + v, egui::Align2::CENTER_CENTER, name, egui::FontId::monospace(theme::AXIS_LABEL_SIZE), color);
        }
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
            ui.horizontal_wrapped(|ui| {
                for name in menus::TOOLS {
                    if ui.selectable_label(self.selected_tool == *name, locale.text(name)).clicked() {
                        self.selected_tool = name;
                        self.pending(name);
                    }
                }
                ui.checkbox(&mut self.ribbon, locale.text("Ribbon"));
            });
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
                    let x = rect.left() + rect.width() * i as f32 / 100.0;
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
