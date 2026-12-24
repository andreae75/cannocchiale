//! Cannocchiale per Linux: la finestra GTK4. Il PDF e i testi stanno in `cannocchiale-nucleo`.
//! Ogni documento aperto («Apri con», trascinato, Ctrl+O da una finestra vuota) ha la sua finestra.

#[cfg(target_os = "linux")]
mod finestra;
#[cfg(target_os = "linux")]
mod stampa;

#[cfg(target_os = "linux")]
fn main() -> gtk::glib::ExitCode {
    use gtk::prelude::*;
    use gtk::gio;

    let app = gtk::Application::builder()
        .application_id(finestra::APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_activate(|app| {
        finestra::nuova(app);
    });
    app.connect_open(|app, file, _| {
        for f in file {
            if let Some(p) = f.path() {
                finestra::nuova(app).apri(&p);
            }
        }
    });
    app.run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("Questa è la finestra per Linux.");
}
