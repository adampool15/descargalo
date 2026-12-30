//! Acción al terminar la cola: avisar, suspender o apagar.
use crate::i18n::{t, tf};
use super::*;

/// Suspende o apaga el equipo con las herramientas del propio sistema.
pub(super) fn power(action: usize) {
    let shutdown = action == 2;
    let mut command;
    if cfg!(windows) {
        if shutdown {
            command = Command::new("shutdown");
            command.args(["/s", "/t", "0"]);
        } else {
            command = Command::new("powershell");
            command.args(["-NoProfile", "-Command", "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)"]);
        }
    } else if cfg!(target_os = "macos") {
        command = Command::new("osascript");
        command.args(["-e", if shutdown { "tell application \"System Events\" to shut down" } else { "tell application \"System Events\" to sleep" }]);
    } else {
        command = Command::new("systemctl");
        command.arg(if shutdown { "poweroff" } else { "suspend" });
    }
    let _ = hidden(&mut command).spawn();
}

impl App {
    /// Avisos al terminar y suspensión o apagado con cuenta atrás.
    pub(super) fn when_finished(&mut self, ctx: &egui::Context) {
        let (done, busy, running) = {
            let jobs = self.manager.jobs.lock().unwrap();
            (
                jobs.iter().filter(|j| j.state() == DONE).count(),
                jobs.iter().any(|j| matches!(j.state(), QUEUED | RUNNING)),
                jobs.iter().any(|j| j.state() == RUNNING),
            )
        };
        if done > self.finished && !ctx.input(|i| i.focused) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
        self.finished = done;
        if self.after == 0 {
            self.armed = false;
            self.countdown = None;
            self.watched.clear();
            return;
        }
        self.armed |= running;
        {
            let jobs = self.manager.jobs.lock().unwrap();
            self.watched.extend(jobs.iter().filter(|j| matches!(j.state(), RUNNING | QUEUED)).map(|j| j.id));
            if self.armed && !busy {
                let states: Vec<u8> = jobs.iter().filter(|j| self.watched.contains(&j.id)).map(|j| j.state()).collect();
                if !crate::manager::all_done(&states) {
                    // Algo quedó pausado, fallido o cancelado: no se apaga y se desarma.
                    self.after = 0;
                    self.armed = false;
                    self.countdown = None;
                    self.watched.clear();
                    self.notice = t("No se hará la acción final: hubo descargas pausadas, fallidas o canceladas").into();
                    return;
                }
            }
        }
        if self.armed && !busy && self.countdown.is_none() {
            self.countdown = Some(Instant::now() + Duration::from_secs(60));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if busy {
            self.countdown = None;
        }
        let Some(end) = self.countdown else { return };
        let left = end.saturating_duration_since(Instant::now()).as_secs();
        let mut cancel = false;
        egui::Window::new(t("Descargas terminadas")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.label(tf("{} en {} s", &[&t(AFTER[self.after]), &left]));
            cancel = ui.add(primary(t("Cancelar"))).clicked();
        });
        if cancel || Instant::now() >= end {
            if !cancel {
                self.manager.save_history();
                power(self.after);
            }
            self.after = 0;
            self.armed = false;
            self.countdown = None;
        }
    }
}
