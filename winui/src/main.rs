//! Cannocchiale per Windows: la finestra WinUI 3. Il PDF e i testi stanno in `cannocchiale-nucleo`.

// Nella versione finale niente finestra nera del terminale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod finestra;
#[cfg(windows)]
mod sistema;
#[cfg(windows)]
mod stampa;

#[cfg(windows)]
fn main() {
    finestra::avvia();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Questa è la finestra per Windows.");
}
