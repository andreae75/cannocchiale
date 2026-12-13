//! Mette l'icona dentro il programma. `cannocchiale.ico` è ricavata da `data/cannocchiale.svg` (16–256 pixel).

fn main() {
    println!("cargo:rerun-if-changed=cannocchiale.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut risorse = winresource::WindowsResource::new();
    risorse.set_icon("cannocchiale.ico");
    // Il nome che Windows mostra in "Apri con" e in Gestione attività.
    risorse.set("FileDescription", "Cannocchiale");
    risorse.set("ProductName", "Cannocchiale");
    risorse
        .compile()
        .expect("impossibile aggiungere l'icona al programma");
}
