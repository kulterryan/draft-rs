use std::path::PathBuf;

use eframe::egui;

#[derive(Default)]
struct NotesApp {
    text: String,
    path: Option<PathBuf>,
    dirty: bool,
    status: String,
}

impl NotesApp {
    fn new_file(&mut self) {
        self.text.clear();
        self.path = None;
        self.dirty = false;
        self.status = "New untitled note".to_owned();
    }

    fn open_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            self.load_path(path);
        }
    }

    fn load_path(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.text = text;
                self.path = Some(path.clone());
                self.dirty = false;
                self.status = format!("Opened {}", path.display());
            }
            Err(err) => {
                self.status = format!("Failed to open {}: {err}", path.display());
            }
        }
    }

    fn save_file(&mut self) {
        match self.path.clone() {
            Some(path) => self.write_to_path(path),
            None => self.save_file_as(),
        }
    }

    fn save_file_as(&mut self) {
        if let Some(path) = rfd::FileDialog::new().save_file() {
            self.write_to_path(path);
        }
    }

    fn write_to_path(&mut self, path: PathBuf) {
        match std::fs::write(&path, &self.text) {
            Ok(()) => {
                self.path = Some(path.clone());
                self.dirty = false;
                self.status = format!("Saved {}", path.display());
            }
            Err(err) => {
                self.status = format!("Failed to save {}: {err}", path.display());
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let save_as_shortcut = egui::KeyboardShortcut::new(
            egui::Modifiers {
                command: true,
                shift: true,
                ..Default::default()
            },
            egui::Key::S,
        );

        let (new, open, save_as, save) = ctx.input_mut(|input| {
            let new = input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::N,
            ));

            let open = input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::O,
            ));

            let save_as = input.consume_shortcut(&save_as_shortcut);
            let save = input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::S,
            ));

            (new, open, save_as, save)
        });

        if new {
            self.new_file();
        }
        if open {
            self.open_file();
        }
        if save_as {
            self.save_file_as();
        } else if save {
            self.save_file();
        }
    }
}

impl eframe::App for NotesApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Some(path) = &self.path {
            storage.set_string("last_file", path.to_string_lossy().to_string());
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);

        egui::TopBottomPanel::top("toolbar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("New").clicked() {
                    self.new_file();
                }
                if ui.button("Open").clicked() {
                    self.open_file();
                }
                if ui.button("Save").clicked() {
                    self.save_file();
                }
                if ui.button("Save As").clicked() {
                    self.save_file_as();
                }

                ui.separator();
                if self.dirty {
                    ui.label("Unsaved changes");
                } else {
                    ui.label("Saved");
                }
            });
        });

        egui::TopBottomPanel::bottom("status").show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let name = self
                    .path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "Untitled".to_owned());
                let marker = if self.dirty { "*" } else { "" };

                ui.label(format!("{name}{marker}"));
                if !self.status.is_empty() {
                    ui.separator();
                    ui.label(&self.status);
                }
            });
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let editor = egui::TextEdit::multiline(&mut self.text)
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .lock_focus(true);

            if ui.add_sized(ui.available_size(), editor).changed() {
                self.dirty = true;
            }
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 650.0])
            .with_title("Better Notes"),
        ..Default::default()
    };

    eframe::run_native(
        "Better Notes",
        options,
        Box::new(|cc| {
            let mut app = NotesApp::default();
            if let Some(storage) = cc.storage {
                if let Some(last) = storage.get_string("last_file") {
                    let path = PathBuf::from(last);
                    if path.exists() {
                        app.load_path(path);
                    }
                }
            }
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    )
}
