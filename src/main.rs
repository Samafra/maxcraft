use maxcraft_ui::Workspace;
mod layout_storage;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    eframe::run_native(
        "Untitled - MaxCraft",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            let stored = layout_storage::load();
            Ok(Box::new(Workspace::with_layout_storage(cc, stored.as_deref(), layout_storage::save)))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .expect("browser window")
            .document()
            .expect("document")
            .get_element_by_id("maxcraft_canvas")
            .expect("MaxCraft canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("canvas element");
        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| {
                    let stored = layout_storage::load();
                    Ok(Box::new(Workspace::with_layout_storage(cc, stored.as_deref(), layout_storage::save)))
                }),
            )
            .await
            .expect("MaxCraft web initialization");
    });
}
