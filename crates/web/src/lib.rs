//! Web demo of Commander (plan F1 item 15): the same UI over the practice files, in the browser.
//! State is kept in the browser's local storage.

#[cfg(target_arch = "wasm32")]
mod web {
    use commander_core::model::Model;
    use commander_core::text::Lang;
    use commander_ui::{CommanderUi, Prefs};
    use wasm_bindgen::prelude::*;

    const KEY: &str = "commander-demo-v1";

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Saved {
        model: Model,
        prefs: Prefs,
    }

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    struct App {
        ui: CommanderUi,
        last_save: f64,
    }

    impl eframe::App for App {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            self.ui.show(ui);
            let now = ui.ctx().input(|i| i.time);
            if self.ui.dirty && now - self.last_save > 1.0 {
                let mut m = self.ui.model.clone();
                m.settings.clear_one_shot();
                let saved = Saved { model: m, prefs: self.ui.prefs.clone() };
                if let (Some(st), Ok(j)) = (storage(), serde_json::to_string(&saved)) {
                    let _ = st.set_item(KEY, &j);
                }
                self.ui.dirty = false;
                self.last_save = now;
            }
        }
    }

    fn browser_lang() -> Lang {
        web_sys::window().and_then(|w| w.navigator().language()).map(|l| Lang::from_code(&l)).unwrap_or(Lang::En)
    }

    #[wasm_bindgen(start)]
    pub fn start() {
        let saved: Option<Saved> = storage().and_then(|s| s.get_item(KEY).ok().flatten()).and_then(|j| serde_json::from_str(&j).ok());
        let (model, prefs) = match saved {
            Some(s) => (s.model, s.prefs),
            None => (commander_core::practice_model(browser_lang()), Prefs::default()),
        };
        let ui = CommanderUi::new(model, prefs);
        wasm_bindgen_futures::spawn_local(async move {
            let canvas = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("commander"))
                .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
                .expect("canvas #commander");
            let r = eframe::WebRunner::new()
                .start(canvas, eframe::WebOptions::default(), Box::new(|_cc| Ok(Box::new(App { ui, last_save: 0.0 }))))
                .await;
            if let Err(e) = r {
                web_sys::console::error_1(&e);
            }
        });
    }
}
