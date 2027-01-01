use eframe::egui::{self, Frame, Key, RichText, class::HasClasses as _};

use crate::{
    config::Config,
    desk::RoundView,
    shown_text::one_line,
    store::{RoundId, Status},
};

use super::{
    App,
    theme::{self, SPACE_L, SPACE_S, SPACE_XS},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Dialog {
    Cancel,
    SubmitUnanswered,
    Close,
    CloseUnsaved(usize),
    DeleteRound(RoundId),
    DeleteSession(String),
    ClearHistory,
    SavePruning(Config),
}

struct Confirmation {
    title: String,
    text: String,
    confirm: &'static str,
    dismiss: &'static str,
    destructive: bool,
}

impl App {
    pub(super) fn modal_open(&self) -> bool {
        self.dialog.is_some() || self.settings.is_some() || self.notice.is_some()
    }

    pub(super) fn notice_dialog(&mut self, ctx: &egui::Context) {
        let Some(notice) = &self.notice else { return };
        let mut close = false;
        let modal = modal(ctx, "notice", |ui| {
            ui.set_max_width(theme::DIALOG_WIDTH);
            egui::ScrollArea::vertical()
                .max_height(ctx.content_rect().height() / 2.0)
                .show(ui, |ui| ui.label(notice.as_str()));
            ui.add_space(SPACE_L);
            close = ui.button("OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter));
        });
        if close || modal.should_close() {
            self.notice = None;
        }
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context, round: Option<&RoundView>) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        let Confirmation {
            title,
            text,
            confirm,
            dismiss,
            destructive,
        } = self.confirmation(&dialog, round);
        let confirm_class = if destructive {
            theme::DANGER
        } else {
            theme::PRIMARY
        };
        let mut decision = None;
        let modal = modal(ctx, "dialog", |ui| {
            ui.set_max_width(theme::DIALOG_WIDTH);
            ui.heading(title);
            ui.add_space(SPACE_XS);
            ui.label(RichText::new(text).color(theme::of(ui).muted));
            ui.add_space(SPACE_L);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(confirm).with_class(confirm_class))
                    .clicked()
                {
                    decision = Some(true);
                }
                if ui.button(dismiss).clicked() {
                    decision = Some(false);
                }
            });
            if !destructive && ui.input(|i| i.key_pressed(Key::Enter)) {
                decision = Some(true);
            }
        });
        if modal.should_close() && decision.is_none() {
            decision = Some(false);
        }
        if let Some(confirmed) = decision {
            self.dialog = None;
            if confirmed {
                self.carry_out(ctx, dialog);
            }
        }
    }

    fn confirmation(&self, dialog: &Dialog, round: Option<&RoundView>) -> Confirmation {
        match dialog {
            Dialog::Cancel => Confirmation {
                title: "Cancel this round?".to_owned(),
                text: "The Agent receives the answers you gave so far, marked as cancelled."
                    .to_owned(),
                confirm: "Cancel round",
                dismiss: "Keep answering",
                destructive: true,
            },
            Dialog::SubmitUnanswered => Confirmation {
                title: "Submit with unanswered questions?".to_owned(),
                text: format!(
                    "{} question(s) have no answer. The Agent is told which ones.",
                    round.map_or(0, |r| r.unanswered().len())
                ),
                confirm: "Submit anyway",
                dismiss: "Keep answering",
                destructive: false,
            },
            Dialog::CloseUnsaved(failed) => Confirmation {
                title: "Quit without saving?".to_owned(),
                text: format!(
                    "The latest changes to {failed} round(s) could not be written to disk, \
                     e.g. because it is full; they are lost when you quit. Free up space \
                     and close again to retry."
                ),
                confirm: "Quit anyway",
                dismiss: "Keep open",
                destructive: true,
            },
            Dialog::Close => Confirmation {
                title: "Close the Question Desk?".to_owned(),
                text:
                    "All open rounds are cancelled; their Agents receive the answers given so far."
                        .to_owned(),
                confirm: "Cancel rounds and quit",
                dismiss: "Keep answering",
                destructive: true,
            },
            Dialog::DeleteRound(id) => {
                let round = self.desk.export(id);
                let name = round
                    .as_ref()
                    .and_then(|r| r.title.as_deref().map(one_line))
                    .map_or_else(|| "The round".to_owned(), |t| format!("“{t}”"));
                let open = round.is_some_and(|r| r.status == Status::Open);
                Confirmation {
                    title: "Delete this round?".to_owned(),
                    text: format!(
                        "{name} is removed from this list and from disk.{}",
                        if open {
                            " It is still open: its Agent receives it as cancelled."
                        } else {
                            ""
                        }
                    ),
                    confirm: "Delete round",
                    dismiss: "Cancel",
                    destructive: true,
                }
            }
            Dialog::DeleteSession(session) => Confirmation {
                title: "Delete this Agent Session?".to_owned(),
                text: format!(
                    "All rounds of “{}”, open and finished, are removed from this list \
                     and from disk. Open ones are cancelled first.",
                    one_line(session)
                ),
                confirm: "Delete all its rounds",
                dismiss: "Cancel",
                destructive: true,
            },
            Dialog::ClearHistory => Confirmation {
                title: "Clear all History?".to_owned(),
                text: format!(
                    "All {} finished round(s) are removed from this list and from disk. Open \
                     rounds stay.",
                    self.desk.finished_count()
                ),
                confirm: "Clear History",
                dismiss: "Cancel",
                destructive: true,
            },
            Dialog::SavePruning(config) => {
                let days = config.retention_days;
                let count = self.desk.prunable(days);
                Confirmation {
                    title: format!("Delete {count} finished round(s)?"),
                    text: format!(
                        "They finished more than {days} day(s) ago, so the new retention \
                         removes them from History and from disk when the settings are saved. \
                         This cannot be undone."
                    ),
                    confirm: "Delete",
                    dismiss: "Cancel",
                    destructive: true,
                }
            }
        }
    }

    fn carry_out(&mut self, ctx: &egui::Context, dialog: Dialog) {
        match dialog {
            Dialog::Cancel => self.desk.cancel(),
            Dialog::SubmitUnanswered => self.desk.submit(),
            Dialog::CloseUnsaved(_) => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Dialog::Close => {
                self.desk.cancel_all();
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Dialog::DeleteRound(id) => self.desk.delete(&id),
            Dialog::DeleteSession(session) => self.desk.delete_session(&session),
            Dialog::ClearHistory => self.desk.clear_history(),
            Dialog::SavePruning(config) => self.apply_settings(config),
        }
    }
}

pub(super) fn modal<R>(
    ctx: &egui::Context,
    id: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::ModalResponse<R> {
    let frame = Frame::window(&ctx.global_style()).inner_margin(SPACE_L + SPACE_S);
    egui::Modal::new(egui::Id::unique(id))
        .frame(frame)
        .show(ctx, add_contents)
}
