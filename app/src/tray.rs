//! Icono en la bandeja (Windows) o en la barra de menús (macOS).
#[cfg(any(windows, target_os = "macos"))]
use crate::i18n::t;
use crate::manager::Manager;
use std::sync::Arc;

#[cfg(any(windows, target_os = "macos"))]
mod os {
    use super::*;
    use eframe::egui;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    /// Ventana principal en Windows. Con la ventana oculta egui puede dejar de
    /// repintar, así que se muestra y se oculta hablando con el sistema.
    static WINDOW: AtomicIsize = AtomicIsize::new(0);

    #[cfg(windows)]
    fn native(show: bool) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW};
        let window = WINDOW.load(Ordering::SeqCst) as windows_sys::Win32::Foundation::HWND;
        if window.is_null() {
            return;
        }
        unsafe {
            if show {
                ShowWindow(window, if IsIconic(window) != 0 { SW_RESTORE } else { SW_SHOW });
                SetForegroundWindow(window);
            } else {
                ShowWindow(window, SW_HIDE);
            }
        }
    }

    pub fn show(ctx: &egui::Context) {
        #[cfg(windows)]
        native(true);
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// En Windows desaparece de la barra de tareas; en macOS va al Dock.
    pub fn hide(ctx: &egui::Context) {
        #[cfg(windows)]
        {
            let _ = ctx;
            native(false);
        }
        #[cfg(not(windows))]
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    pub fn create(cc: &eframe::CreationContext, manager: Arc<Manager>, icon: image::RgbaImage) -> Option<TrayIcon> {
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
                WINDOW.store(h.hwnd.get(), Ordering::SeqCst);
            }
        }
        let menu = Menu::new();
        let open = MenuItem::new(t("Abrir Descárgalo"), true, None);
        let pause = MenuItem::new(t("Pausar todo"), true, None);
        let resume = MenuItem::new(t("Reanudar todo"), true, None);
        let quit = MenuItem::new(t("Salir"), true, None);
        menu.append_items(&[&open, &PredefinedMenuItem::separator(), &pause, &resume, &PredefinedMenuItem::separator(), &quit]).ok()?;
        let ids = [open.id().clone(), pause.id().clone(), resume.id().clone(), quit.id().clone()];
        let ctx = cc.egui_ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| match ids.iter().position(|i| *i == e.id) {
            Some(0) => show(&ctx),
            Some(1) => manager.pause_all(),
            Some(2) => manager.resume_all(),
            Some(3) => {
                manager.stop_all();
                manager.save_history();
                std::process::exit(0);
            }
            _ => {}
        })));
        let (width, height) = icon.dimensions();
        TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Descárgalo")
            .with_icon(Icon::from_rgba(icon.into_raw(), width, height).ok()?)
            .build()
            .ok()
    }
}

#[cfg(any(windows, target_os = "macos"))]
pub use os::{create, hide, show};

#[cfg(not(any(windows, target_os = "macos")))]
mod other {
    use super::*;
    use eframe::egui;

    pub struct NoTray;

    pub fn create(_: &eframe::CreationContext, _: Arc<Manager>, _: image::RgbaImage) -> Option<NoTray> {
        None
    }

    pub fn show(ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub fn hide(ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub use other::{create, hide, show};

#[cfg(any(windows, target_os = "macos"))]
pub type Handle = tray_icon::TrayIcon;
#[cfg(not(any(windows, target_os = "macos")))]
pub type Handle = other::NoTray;
