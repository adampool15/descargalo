#![cfg_attr(windows, windows_subsystem = "windows")]
mod batch;
mod history;
mod http;
mod job;
mod manager;
mod mcp;
mod security;
mod server;
mod ui;
mod update;
mod util;
mod ytdlp;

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
        return;
    };
    let manager = manager::Manager::new();
    let m = manager.clone();
    if args.iter().any(|a| a == "--headless") {
        server::serve(listener, m);
        return;
    }
    std::thread::spawn(move || server::serve(listener, m));
    update::daily(manager.clone());
    if let Err(e) = ui::run(manager, args.iter().any(|a| a == "--minimized")) {
        eprintln!("No pude abrir la ventana: {e}");
    }
}
