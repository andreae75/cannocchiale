//! La finestra: le pagine una sotto l'altra su fondo scuro, i comandi in una barra in fondo.
//! La rotella scorre, Ctrl+rotella ingrandisce.
//!
//! Le pagine si disegnano su un altro thread, dalla prima all'ultima, e arrivano man mano:
//! intanto al loro posto c'è un foglio bianco della misura giusta. L'elenco crea solo le
//! pagine che si vedono, così anche un PDF di mille pagine non riempie la memoria.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use cannocchiale_nucleo::lingua::{n_pagine, stampo};
use cannocchiale_nucleo::{Documento, Testo, t};
use windows_reactor::*;

use crate::sistema::{self, Comando};
use crate::stampa;

const SFONDO: Color = Color::argb(255, 40, 40, 40);
/// Pixel per punto tipografico: 2,5 = 180 dpi, nitido anche ingrandito di un po'.
const NITIDEZZA: f32 = 2.5;
/// Le pagine non si allargano oltre questa misura a zoom 100%, anche a finestra grande.
const LARGHEZZA_MASSIMA: f64 = 900.0;
/// Lo spazio fra una pagina e l'altra.
const STACCO: f64 = 16.0;

#[derive(Clone)]
struct Pagina {
    /// In punti tipografici.
    larga: f64,
    alta: f64,
    /// `None` finché il disegno non è pronto.
    immagine: Option<EncodedImage>,
}

/// Quello che mandano i thread che disegnano e stampano. `u64` è il numero del documento:
/// le pagine di un documento chiuso nel frattempo si buttano.
enum Disegno {
    Aperto(u64, Result<Vec<(f64, f64)>, String>),
    Pagina(u64, usize, Vec<u8>),
    /// La pagina che si sta stampando, e quante sono.
    Stampo(usize, usize),
    Stampato(Result<(), String>),
}

#[derive(Clone)]
enum Messaggio {
    /// Dalla tastiera o dalla rotella; `None` se l'ascolto è finito.
    Comando(Option<Comando>),
    /// Lo stesso comando, da un clic nella finestra.
    Clic(Comando),
    /// Quello che il thread del disegno ha pronto; vuoto se il canale è chiuso.
    Disegni(Arc<Mutex<Vec<Disegno>>>),
    Pronta,
    Apri,
    Scelto(Option<PathBuf>),
    Rilasciato(DroppedData),
    ChiudiErrore,
    /// L'icona delle impostazioni: apre Plancia alla pagina di Cannocchiale.
    Impostazioni,
}

type Coda<T> = Arc<Mutex<mpsc::Receiver<T>>>;

struct Cannocchiale {
    percorso: Option<PathBuf>,
    /// Il numero del documento mostrato; il thread del disegno smette quando cambia.
    numero: Arc<AtomicU64>,
    pagine: Rc<Vec<Pagina>>,
    apro: bool,
    /// Il titolo e la spiegazione.
    errore: Option<(Testo, String)>,
    /// C'è una stampa in corso (o il suo dialogo): la pagina e quante sono.
    stampa: Option<(usize, usize)>,
    intero: bool,
    /// 1 = le pagine larghe quanto la finestra (fino a `LARGHEZZA_MASSIMA`).
    zoom: f64,
    /// Lo spazio della finestra, misurato quando serve.
    area: (f64, f64),
    comandi: Coda<Comando>,
    disegni: Coda<Disegno>,
    manda: mpsc::Sender<Disegno>,
}

impl Cannocchiale {
    fn apri(&mut self, percorso: PathBuf) {
        let numero = self.numero.fetch_add(1, Ordering::SeqCst) + 1;
        self.percorso = Some(percorso.clone());
        self.pagine = Rc::default();
        self.apro = true;
        self.errore = None;
        let attuale = self.numero.clone();
        let manda = self.manda.clone();
        std::thread::spawn(move || {
            let documento = match Documento::apri(&percorso) {
                Ok(d) => d,
                Err(e) => {
                    let _ = manda.send(Disegno::Aperto(numero, Err(format!("{e:#}"))));
                    return;
                }
            };
            let misure = (0..documento.quante())
                .map(|i| documento.misure(i))
                .collect();
            if manda.send(Disegno::Aperto(numero, Ok(misure))).is_err() {
                return;
            }
            for i in 0..documento.quante() {
                if attuale.load(Ordering::SeqCst) != numero {
                    return;
                }
                let png = documento.immagine(i, NITIDEZZA);
                if manda.send(Disegno::Pagina(numero, i, png)).is_err() {
                    return;
                }
            }
        });
    }

    fn stampa(&mut self) {
        let (None, Some(percorso)) = (self.stampa, self.percorso.clone()) else {
            return;
        };
        if self.pagine.is_empty() {
            return;
        }
        self.stampa = Some((0, 0));
        self.errore = None;
        let padrona = sistema::finestra().map_or(0, |h| h.0 as isize);
        let manda = self.manda.clone();
        std::thread::spawn(move || {
            let nome = percorso.file_name().unwrap_or_default().to_string_lossy();
            let esito = Documento::apri(&percorso).and_then(|d| {
                stampa::stampa(padrona, &d, &nome, |pagina, quante| {
                    let _ = manda.send(Disegno::Stampo(pagina, quante));
                })
            });
            let _ = manda.send(Disegno::Stampato(esito.map_err(|e| format!("{e:#}"))));
        });
    }

    fn zooma(&mut self, zoom: f64) {
        let zoom = zoom.clamp(0.4, 4.0);
        self.zoom = if (zoom - 1.0).abs() < 0.05 { 1.0 } else { zoom };
        if let Some(area) = sistema::area() {
            self.area = area;
        }
    }

    fn comando(&mut self, c: Comando, contesto: &ComponentContext<Self>) {
        match c {
            Comando::SchermoIntero => self.intero = sistema::schermo_intero(!self.intero),
            Comando::Esci => {
                if self.intero {
                    self.intero = sistema::schermo_intero(false);
                }
            }
            Comando::Apri => Self::scegli(contesto),
            Comando::Stampa => self.stampa(),
            Comando::Ricarica => {
                if let Some(p) = self.percorso.clone() {
                    self.apri(p);
                }
            }
            Comando::Rilasciato(percorso) => self.apri(percorso),
            Comando::ZoomPiu => self.zooma(self.zoom * 1.25),
            Comando::ZoomMeno => self.zooma(self.zoom / 1.25),
            Comando::ZoomVia => self.zooma(1.0),
        }
    }

    /// Aspetta il prossimo comando su un altro thread; ne arriva uno per giro.
    fn aspetta(contesto: &ComponentContext<Self>, comandi: &Coda<Comando>) {
        let comandi = comandi.clone();
        contesto.spawn_background(move |_| {
            Messaggio::Comando(comandi.lock().ok().and_then(|rx| rx.recv().ok()))
        });
    }

    /// Aspetta il prossimo disegno e prende anche quelli già pronti dopo di lui,
    /// così la finestra si ridisegna una volta per gruppo e non per pagina.
    fn aspetta_disegni(contesto: &ComponentContext<Self>, disegni: &Coda<Disegno>) {
        let disegni = disegni.clone();
        contesto.spawn_background(move |_| {
            let mut pronti = Vec::new();
            if let Ok(rx) = disegni.lock()
                && let Ok(primo) = rx.recv()
            {
                pronti.push(primo);
                std::thread::sleep(Duration::from_millis(30));
                pronti.extend(rx.try_iter());
            }
            Messaggio::Disegni(Arc::new(Mutex::new(pronti)))
        });
    }

    fn ricevi(&mut self, disegno: Disegno) {
        let attuale = self.numero.load(Ordering::SeqCst);
        match disegno {
            Disegno::Aperto(n, _) | Disegno::Pagina(n, ..) if n != attuale => {}
            Disegno::Aperto(_, Ok(misure)) => {
                self.apro = false;
                self.zooma(self.zoom);
                self.pagine = Rc::new(
                    misure
                        .into_iter()
                        .map(|(larga, alta)| Pagina {
                            larga,
                            alta,
                            immagine: None,
                        })
                        .collect(),
                );
            }
            Disegno::Aperto(_, Err(e)) => {
                self.apro = false;
                self.errore = Some((Testo::NonSiApre, e));
            }
            Disegno::Stampo(pagina, quante) => self.stampa = Some((pagina, quante)),
            Disegno::Stampato(esito) => {
                self.stampa = None;
                if let Err(e) = esito {
                    self.errore = Some((Testo::NonStampa, e));
                }
            }
            Disegno::Pagina(_, i, png) => {
                if let Some(p) = Rc::make_mut(&mut self.pagine).get_mut(i) {
                    p.immagine = Some(EncodedImage::new(png));
                }
            }
        }
    }

    // La finestra di scelta gira su un altro thread: dentro il ciclo della finestra la farebbe rientrare in sé stessa.
    fn scegli(contesto: &ComponentContext<Self>) {
        contesto.spawn_background(|_| {
            Messaggio::Scelto(
                rfd::FileDialog::new()
                    .set_title(t(Testo::ApriDocumento))
                    .add_filter(t(Testo::DocumentiPdf), &["pdf"])
                    .pick_file(),
            )
        });
    }

    fn pulsante(icona: Symbol, descrizione: &str, al_clic: Callback<()>) -> View {
        Button::new()
            .style(ButtonStyle::Subtle)
            .on_click(al_clic)
            .automation_name(descrizione)
            .content(SymbolIcon::new().symbol(icona))
            .tooltip(descrizione)
    }

    fn accoglienza(&self, vista: &mut ViewContext<Self>) -> View {
        if self.apro {
            return StackPanel::new()
                .spacing(12.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .children((
                    ProgressRing::new().is_active(true),
                    TextBlock::new()
                        .text(t(Testo::Apro))
                        .foreground(Color::argb(255, 220, 220, 220)),
                ))
                .into();
        }
        StackPanel::new()
            .spacing(12.0)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .children((
                TextBlock::new()
                    .text(t(Testo::TrascinaQui))
                    .font_size(22.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .foreground(Color::argb(255, 240, 240, 240))
                    .horizontal_alignment(HorizontalAlignment::Center),
                TextBlock::new()
                    .text(t(Testo::CosaApre))
                    .foreground(Color::argb(255, 190, 190, 190))
                    .horizontal_alignment(HorizontalAlignment::Center),
                Button::new()
                    .style(ButtonStyle::Accent)
                    .on_click(vista.message(Messaggio::Apri))
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .content(t(Testo::ApriDocumento)),
            ))
            .into()
    }

    fn documento(&self) -> View {
        // A zoom 100% la pagina più larga riempie la finestra, lasciando un margine.
        let larga = self.pagine.iter().map(|p| p.larga).fold(1.0, f64::max);
        let spazio = (self.area.0 - 48.0).clamp(200.0, LARGHEZZA_MASSIMA);
        let scala = spazio / larga * self.zoom;
        let pagine = self.pagine.clone();
        let numero = self.numero.load(Ordering::SeqCst);
        let elenco = VirtualSource::new(
            numero,
            pagine.len(),
            |i| i as u64,
            move |i| {
                let p = &pagine[i];
                let foglio = match &p.immagine {
                    Some(immagine) => Image::new()
                        .source_data(immagine.clone())
                        .stretch(Stretch::Fill)
                        .into(),
                    None => View::empty(),
                };
                // Tutte larghe uguali, così quelle più strette stanno al centro.
                Grid::new().width(larga * scala).children((Border::new()
                    .background(Color::argb(255, 255, 255, 255))
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .margin(Thickness::new(0.0, 0.0, 0.0, STACCO))
                    .width(p.larga * scala)
                    .height(p.alta * scala)
                    .content(foglio),))
            },
        );
        // Una chiave per documento: un PDF nuovo riparte dall'inizio, non da dove era il vecchio.
        Grid::new().keyed_children([(
            numero,
            ScrollViewer::new()
                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .content(
                    ItemsRepeater::new()
                        .virtual_source(elenco)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .margin(Thickness::new(24.0, 24.0, 24.0, 24.0 - STACCO)),
                ),
        )])
    }

    fn barra(&self, vista: &mut ViewContext<Self>) -> View {
        let titolo = self
            .percorso
            .as_deref()
            .and_then(Path::file_name)
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let mut stato = if self.pagine.is_empty() {
            String::new()
        } else {
            format!(
                "{} · {:.0}%",
                n_pagine(self.pagine.len()),
                self.zoom * 100.0
            )
        };
        if let Some((pagina @ 1.., quante)) = self.stampa {
            stato = format!("{stato} · {}", stampo(pagina, quante));
        }
        let cmd = |c: Comando| vista.message(Messaggio::Clic(c));
        Border::new()
            .grid_row(2)
            .background(ThemeBrush::SolidBackground)
            .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto, GridLength::STAR])
                    .children((
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children((
                                Self::pulsante(
                                    Symbol::OpenFile,
                                    t(Testo::Apri),
                                    vista.message(Messaggio::Apri),
                                ),
                                TextBlock::new()
                                    .text(titolo)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .margin(Thickness::new(8.0, 0.0, 0.0, 0.0))
                                    .text_trimming(TextTrimming::CharacterEllipsis)
                                    .max_lines(1)
                                    .max_width(260.0),
                            )),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .grid_column(1)
                            .spacing(4.0)
                            .children((
                                Self::pulsante(
                                    Symbol::ZoomOut,
                                    t(Testo::Riduci),
                                    cmd(Comando::ZoomMeno),
                                ),
                                TextBlock::new()
                                    .text(stato)
                                    .margin(Thickness::new(8.0, 0.0, 8.0, 0.0))
                                    .vertical_alignment(VerticalAlignment::Center),
                                Self::pulsante(
                                    Symbol::ZoomIn,
                                    t(Testo::Ingrandisci),
                                    cmd(Comando::ZoomPiu),
                                ),
                                Self::pulsante(
                                    Symbol::Page,
                                    t(Testo::PaginaIntera),
                                    cmd(Comando::ZoomVia),
                                ),
                            )),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .horizontal_alignment(HorizontalAlignment::Right)
                            .grid_column(2)
                            .children((
                                Self::pulsante(
                                    Symbol::Print,
                                    t(Testo::Stampa),
                                    cmd(Comando::Stampa),
                                ),
                                Self::pulsante(
                                    Symbol::Refresh,
                                    t(Testo::Ricarica),
                                    cmd(Comando::Ricarica),
                                ),
                                Self::pulsante(
                                    Symbol::FullScreen,
                                    t(Testo::SchermoIntero),
                                    cmd(Comando::SchermoIntero),
                                ),
                                Self::pulsante(
                                    Symbol::Setting,
                                    t(Testo::Impostazioni),
                                    vista.message(Messaggio::Impostazioni),
                                ),
                            )),
                    )),
            )
            .into()
    }
}

impl Component for Cannocchiale {
    type Input = ();
    type Message = Messaggio;

    fn create(_: &(), contesto: &ComponentContext<Self>) -> Self {
        let comandi = Arc::new(Mutex::new(sistema::ascolta()));
        Self::aspetta(contesto, &comandi);
        let (manda, ricevi) = mpsc::channel();
        let disegni = Arc::new(Mutex::new(ricevi));
        Self::aspetta_disegni(contesto, &disegni);
        contesto.spawn_background(|_| {
            std::thread::sleep(Duration::from_millis(250));
            Messaggio::Pronta
        });
        let mut cannocchiale = Cannocchiale {
            percorso: None,
            numero: Arc::default(),
            pagine: Rc::default(),
            apro: false,
            errore: None,
            stampa: None,
            intero: false,
            zoom: 1.0,
            area: (900.0, 1000.0),
            comandi,
            disegni,
            manda,
        };
        if let Some(percorso) = std::env::args_os().nth(1) {
            cannocchiale.apri(percorso.into());
        }
        cannocchiale
    }

    fn update(&mut self, messaggio: Messaggio, contesto: &ComponentContext<Self>) {
        match messaggio {
            Messaggio::Comando(Some(c)) => {
                self.comando(c, contesto);
                Self::aspetta(contesto, &self.comandi);
            }
            Messaggio::Clic(c) => self.comando(c, contesto),
            Messaggio::Comando(None) => {}
            Messaggio::Disegni(pronti) => {
                let pronti = std::mem::take(&mut *pronti.lock().unwrap_or_else(|e| e.into_inner()));
                // Vuoto solo se il canale si è chiuso: allora non c'è più niente da aspettare.
                if !pronti.is_empty() {
                    for d in pronti {
                        self.ricevi(d);
                    }
                    Self::aspetta_disegni(contesto, &self.disegni);
                }
            }
            Messaggio::Pronta => {
                rustbox::finestra::icona();
                rustbox::unica::aggancia(|file| {
                    if let Some(f) = file.into_iter().next() {
                        sistema::invia(Comando::Rilasciato(f.into()));
                    }
                });
                sistema::accetta_file();
                self.zooma(self.zoom);
            }
            Messaggio::Apri => Self::scegli(contesto),
            Messaggio::Scelto(Some(p)) => self.apri(p),
            Messaggio::Scelto(None) => {}
            Messaggio::Rilasciato(DroppedData::StorageItems(file)) => {
                if let Some(f) = file.into_iter().next() {
                    self.apri(f.path.into());
                }
            }
            Messaggio::Rilasciato(_) => {}
            Messaggio::ChiudiErrore => self.errore = None,
            Messaggio::Impostazioni => {
                rustbox::plancia::apri("cannocchiale");
            }
        }
    }

    fn view(&self, _: &(), vista: &mut ViewContext<Self>) -> View {
        vista.window_title(match self.percorso.as_deref().and_then(Path::file_name) {
            Some(n) => format!("{} — Cannocchiale", n.to_string_lossy()),
            None => "Cannocchiale".into(),
        });
        vista.window_visuals(WindowVisuals::new().client_size(900.0, 1000.0));

        let errore: View = match &self.errore {
            Some((titolo, e)) => InfoBar::new()
                .severity(InfoBarSeverity::Error)
                .title(t(*titolo))
                .message(e.clone())
                .is_open(true)
                .is_closable(true)
                .on_closed(vista.callback(|_| Messaggio::ChiudiErrore))
                .grid_row(1)
                .into(),
            None => View::empty(),
        };
        let barra: View = if self.intero {
            View::empty()
        } else {
            self.barra(vista)
        };
        let contenuto = if self.pagine.is_empty() || self.apro {
            self.accoglienza(vista)
        } else {
            self.documento()
        };

        Border::new()
            .background(SFONDO)
            .drop_policy(
                DragDropPolicy::new().storage_items(DragDropAction::new(DragDropOperation::Copy)),
            )
            .on_drop(vista.callback(Messaggio::Rilasciato))
            .content(
                Grid::new()
                    .rows([GridLength::STAR, GridLength::Auto, GridLength::Auto])
                    .children((contenuto, errore, barra)),
            )
    }
}

pub fn avvia() {
    if rustbox::impostazioni::una_copia(&rustbox::impostazioni::Ini::di(
        "cannocchiale",
        "Cannocchiale",
    )) {
        let file: Vec<String> = std::env::args_os()
            .skip(1)
            .take(1)
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if rustbox::unica::passata_a_quella_aperta("cannocchiale", &file) {
            return;
        }
    }
    if let Err(e) = App::run_component::<Cannocchiale>(()) {
        eprintln!("Impossibile aprire la finestra: {e}");
    }
    stampa::aspetta_la_fine();
}
