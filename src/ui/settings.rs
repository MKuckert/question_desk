use std::net::IpAddr;

use eframe::egui::{self, Key, RichText, TextEdit, class::HasClasses as _};

use crate::{
    config::{self, Config},
    server::{DEFAULT_HOST, DEFAULT_PORT},
};

use super::{
    App,
    dialogs::{Dialog, modal},
    home_relative,
    icons::{self, icon},
    server_status,
    theme::{self, SPACE_L, SPACE_M, SPACE_S, SPACE_XS},
};

impl App {
    pub(super) fn open_settings(&mut self) {
        self.settings = Some(SettingsForm::new(&self.config));
    }

    pub(super) fn settings_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.settings.take() else {
            return;
        };
        let mut decision = None;
        let mut clear_history = false;
        let confirming = self.dialog.is_some();
        let modal = modal(ctx, "settings", |ui| {
            let p = theme::of(ui);
            ui.set_width(theme::SETTINGS_WIDTH);
            ui.heading("Settings");
            ui.add_space(SPACE_XS);
            ui.label(
                RichText::new(
                    "Where Agents reach the MCP server. Changing it restarts the server; \
                         Agents already waiting for answers stay connected.",
                )
                .color(p.muted),
            );
            ui.add_space(SPACE_L);
            egui::Grid::new("settings-fields")
                .num_columns(2)
                .spacing([SPACE_M, SPACE_S])
                .show(ui, |ui| {
                    ui.label("Host");
                    ui.add(
                        TextEdit::singleline(&mut form.host)
                            .hint_text(DEFAULT_HOST)
                            .desired_width(f32::INFINITY),
                    );
                    ui.end_row();
                    ui.label("Port");
                    ui.add(
                        TextEdit::singleline(&mut form.port)
                            .hint_text(DEFAULT_PORT.to_string())
                            .desired_width(theme::PORT_FIELD),
                    );
                    ui.end_row();
                    ui.label("Access token");
                    ui.horizontal(|ui| {
                        let copy_width = theme::COPY_BUTTON_MIN.x + ui.spacing().item_spacing.x;
                        ui.add(
                            TextEdit::singleline(&mut form.token)
                                .password(!form.show_token)
                                .hint_text("None: every local client may connect")
                                .desired_width(ui.available_width() - copy_width),
                        );
                        let token = form.token.trim();
                        let copy = egui::Button::new("Copy").min_size(theme::COPY_BUTTON_MIN);
                        if ui.add_enabled(!token.is_empty(), copy).clicked() {
                            ui.ctx().copy_text(token.to_owned());
                        }
                    });
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut form.show_token, "Show token");
                    ui.end_row();
                });
            ui.add_space(SPACE_L);
            ui.label(
                RichText::new("STORED ROUNDS")
                    .font(theme::semibold(theme::TEXT_SMALL))
                    .color(p.muted),
            );
            ui.add_space(SPACE_XS);
            ui.checkbox(
                &mut form.persistence,
                "Keep rounds on disk, so they survive a quit and form the History",
            );
            ui.add_space(SPACE_XS);
            egui::Grid::new("storage-fields")
                .num_columns(2)
                .spacing([SPACE_M, SPACE_S])
                .show(ui, |ui| {
                    ui.label("Keep for");
                    ui.horizontal(|ui| {
                        ui.add_enabled(
                            form.persistence,
                            TextEdit::singleline(&mut form.retention_days)
                                .hint_text(config::DEFAULT_RETENTION_DAYS.to_string())
                                .desired_width(theme::DAYS_FIELD),
                        );
                        ui.label(
                            RichText::new("days after finishing (0 = forever)").color(p.muted),
                        );
                    });
                    ui.end_row();
                    ui.label("Folder");
                    let default = crate::store::default_data_dir()
                        .map(|d| home_relative(&d))
                        .unwrap_or_default();
                    ui.add_enabled(
                        form.persistence,
                        TextEdit::singleline(&mut form.data_dir)
                            .hint_text(default)
                            .desired_width(f32::INFINITY),
                    );
                    ui.end_row();
                });
            ui.add_space(SPACE_S);
            if ui
                .add(egui::Button::new("Clear all History…").with_class(theme::DANGER))
                .clicked()
            {
                clear_history = true;
            }
            let mut warnings = Vec::new();
            if !is_loopback(&form.host) {
                let mut warning = "Other machines can reach this address.".to_owned();
                if form.token.trim().is_empty() {
                    warning.push_str(" Set an access token.");
                }
                warnings.push(warning);
            }
            if form
                .config()
                .is_ok_and(|config| config.storage() != self.storage)
            {
                warnings.push(
                    "Stored rounds: restart Question Desk to use the changed settings.".to_owned(),
                );
            }
            warnings.extend(form.error.clone());
            for warning in warnings {
                ui.add_space(SPACE_S);
                ui.horizontal_wrapped(|ui| {
                    ui.add(icon(icons::WARN, theme::ICON, p.warn));
                    ui.label(RichText::new(warning).color(p.warn));
                });
            }
            ui.add_space(SPACE_L);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new("Save").with_class(theme::PRIMARY))
                    .clicked()
                {
                    decision = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    decision = Some(false);
                }
            });
            ui.add_space(SPACE_S);
            if let Some(path) = &self.config_path {
                ui.label(
                    RichText::new(format!("Saved in {}", home_relative(path)))
                        .size(theme::TEXT_SMALL)
                        .color(p.muted),
                );
            }
            ui.label(
                RichText::new(format!("Question Desk {}", env!("CARGO_PKG_VERSION")))
                    .size(theme::TEXT_SMALL)
                    .color(p.muted),
            );
            if !confirming && ui.input(|i| i.key_pressed(Key::Enter)) {
                decision = Some(true);
            }
        });
        if clear_history {
            self.dialog = Some(Dialog::ClearHistory);
        }
        if modal.should_close() && decision.is_none() && !confirming {
            decision = Some(false);
        }
        self.settings = Some(form);
        match decision {
            Some(true) => self.save_settings(),
            Some(false) => self.settings = None,
            None => {}
        }
    }

    fn save_settings(&mut self) {
        let Some(form) = &mut self.settings else {
            return;
        };
        match form.config() {
            Err(e) => form.error = Some(e),
            Ok(config) if self.desk.prunable(config.retention_days) > 0 => {
                self.dialog = Some(Dialog::SavePruning(config));
            }
            Ok(config) => self.apply_settings(config),
        }
    }

    pub(super) fn apply_settings(&mut self, config: Config) {
        match self.run_and_save(config) {
            Ok(()) => self.settings = None,
            Err(e) => {
                if let Some(form) = &mut self.settings {
                    form.error = Some(e);
                }
            }
        }
    }

    fn run_and_save(&mut self, config: Config) -> Result<(), String> {
        let server_changed = (&config.host, config.port, &config.bearer_token)
            != (
                &self.config.host,
                self.config.port,
                &self.config.bearer_token,
            );
        if server_changed || !self.server.is_running() {
            let result = self.server.restart(config.server_settings());
            if let Err(e) = result {
                if !self.server.is_running() {
                    self.status = server_status(Err(e.clone()));
                }
                return Err(e);
            }
            self.status = server_status(result);
        }
        self.config = config.clone();
        let path = self
            .config_path
            .as_deref()
            .ok_or_else(|| "no home directory to save the settings in".to_owned())
            .and_then(|path| config::save_to(path, &config).map(|()| path))
            .map_err(|e| format!("The server runs with these settings, but saving failed: {e}"))?;
        log::info!("saved settings to {}", path.display());
        self.desk.prune(config.retention_days);
        Ok(())
    }
}

pub(super) struct SettingsForm {
    host: String,
    port: String,
    pub(super) token: String,
    pub(super) show_token: bool,
    persistence: bool,
    retention_days: String,
    data_dir: String,
    pub(super) error: Option<String>,
}

impl SettingsForm {
    fn new(config: &Config) -> Self {
        Self {
            host: config.host.clone(),
            port: config.port.to_string(),
            token: config.bearer_token.clone().unwrap_or_default(),
            show_token: false,
            persistence: config.persistence,
            retention_days: config.retention_days.to_string(),
            data_dir: config
                .data_dir
                .as_ref()
                .map(|d| d.display().to_string())
                .unwrap_or_default(),
            error: None,
        }
    }

    fn config(&self) -> Result<Config, String> {
        let port = self
            .port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&p| p != 0)
            .ok_or("The port must be a number between 1 and 65535.")?;
        let token = self.token.trim();
        let retention_days = match self.retention_days.trim() {
            "" => config::DEFAULT_RETENTION_DAYS,
            days => days
                .parse::<u32>()
                .map_err(|_| "Keep for: the days must be a whole number, 0 for forever.")?,
        };
        let data_dir = self.data_dir.trim();
        let config = Config {
            host: self.host.trim().to_owned(),
            port,
            bearer_token: (!token.is_empty()).then(|| token.to_owned()),
            retention_days,
            data_dir: (!data_dir.is_empty()).then(|| data_dir.into()),
            persistence: self.persistence,
        };
        config::validate(&config)?;
        Ok(config)
    }
}

fn is_loopback(host: &str) -> bool {
    let host = host.trim();
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}
