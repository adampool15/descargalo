#![cfg_attr(windows, windows_subsystem = "windows")]
mod batch;
mod components;
mod transcript;
mod convert;
mod gallery;
mod whisper;
mod remote;
mod vault;
mod watch;
mod zip;
mod history;
mod i18n;
mod http;
mod job;
mod manager;
mod private;
mod record;
mod mcp;
mod security;
mod server;
mod torrent;
mod tray;
mod ui;
mod update;
mod util;
mod ytdlp;

#[cfg(test)]
pub fn test_env() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| std::env::set_var("APPDATA", std::env::temp_dir().join(format!("dl-test-{}", std::process::id()))));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Lo arranca un agente de IA; habla con la aplicación, no abre ventana.
    if args.first().is_some_and(|a| a == "mcp") {
        mcp::run();
        return;
    }
    // Si el puerto está ocupado, ya hay una copia abierta.
    let Some(listener) = server::bind() else {
        eprintln!("Descárgalo ya está abierto (o el puerto {} está ocupado)", server::PORT);
        if !args.iter().any(|a| a == "--headless" || a == "--minimized") {
            server::show_running();
        }
        return;
    };
    let manager = manager::Manager::new();
    i18n::set(&manager.config.lock().unwrap().language);
    let m = manager.clone();
    if args.iter().any(|a| a == "--headless") {
        watch::start(manager.clone());
        remote::start(manager);
        server::serve(listener, m);
        return;
    }
    std::thread::spawn(move || server::serve(listener, m));
    update::daily(manager.clone());
    watch::start(manager.clone());
    remote::start(manager.clone());
    if let Err(e) = ui::run(manager, args.iter().any(|a| a == "--minimized")) {
        eprintln!("No pude abrir la ventana: {e}");
    }
}
