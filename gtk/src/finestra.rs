//! La finestra: le pagine una sotto l'altra, larghe come la finestra; i comandi nella barra in alto.
//! PagSu/PagGiù, Home e Fine scorrono; Ctrl+rotella, Ctrl+ e Ctrl− ingrandiscono.
//!
//! Le pagine si disegnano in sottofondo (al massimo due alla volta) e solo quelle vicine a
//! quello che si vede; quelle lontane si buttano, così anche un PDF di centinaia di pagine
//! occupa poca memoria. Ogni pagina ha già la sua misura prima di essere disegnata, così la
//! barra di scorrimento è giusta da subito.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use cannocchiale_nucleo::lingua::n_pagine;
use cannocchiale_nucleo::{Documento, Testo, t};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

pub const APP_ID: &str = "io.github.andreae75.Cannocchiale";

/// Lo spazio attorno alle pagine e tra una e l'altra, in pixel.
const MARGINE: i32 = 20;
/// Quante pagine si disegnano insieme.
const INSIEME: usize = 2;

const CSS: &str = "
.cannocchiale-fondo { background-color: #5c5c5c; }
.cannocchiale-pagina { background-color: white; box-shadow: 0 1px 5px alpha(black, 0.4); }
";

#[derive(Default)]
struct Stato {
    documento: Option<Arc<Documento>>,
    percorso: Option<PathBuf>,
    pagine: Vec<gtk::Picture>,
    /// Le misure delle pagine in punti.
    misure: Vec<(f64, f64)>,
    /// Per ogni pagina, a quanti pixel per punto è disegnata (0: non lo è).
    disegnate: Vec<f64>,
    in_corso: HashSet<usize>,
    /// Cresce a ogni documento aperto o riaperto: i disegni di prima si buttano.
    generazione: u64,
    /// 1: le pagine larghe come la finestra.
    zoom: f64,
    /// La larghezza dello spazio delle pagine quando le si è misurate.
    larghezza: i32,
}

pub struct Finestra {
    finestra: gtk::ApplicationWindow,
    pila: gtk::Stack,
    scorre: gtk::ScrolledWindow,
    colonna: gtk::Box,
    titolo: gtk::Label,
    sotto: gtk::Label,
    /// I comandi che servono solo con un documento aperto.
    col_documento: Vec<gtk::Button>,
    stato: RefCell<Stato>,
    /// Dove riportare la barra di scorrimento (una frazione) quando le misure cambiano.
    ancora: Cell<Option<f64>>,
}

fn bottone(icona: &str, aiuto: &str, azione: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icona);
    b.set_tooltip_text(Some(aiuto));
    b.set_action_name(Some(azione));
    b
}

fn stile() {
    thread_local! { static FATTO: Cell<bool> = const { Cell::new(false) }; }
    if FATTO.replace(true) {
        return;
    }
    if let Some(schermo) = gdk::Display::default() {
        let css = gtk::CssProvider::new();
        css.load_from_string(CSS);
        gtk::style_context_add_provider_for_display(&schermo, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

fn scorciatoie(app: &gtk::Application) {
    for (azione, tasti) in [
        ("win.apri", &["<Control>o"][..]),
        ("win.stampa", &["<Control>p"]),
        ("win.ricarica", &["F5"]),
        ("win.intero", &["F11", "<Alt>Return"]),
        ("win.piu", &["<Control>plus", "<Control>equal", "<Control>KP_Add"]),
        ("win.meno", &["<Control>minus", "<Control>KP_Subtract"]),
        ("win.larghezza", &["<Control>0", "<Control>KP_0"]),
        ("win.close", &["<Control>w"]),
    ] {
        app.set_accels_for_action(azione, tasti);
    }
}

/// Una finestra nuova, vuota.
pub fn nuova(app: &gtk::Application) -> Rc<Finestra> {
    stile();
    scorciatoie(app);

    // L'accoglienza, quando non c'è ancora un documento.
    let accoglienza = gtk::Box::new(gtk::Orientation::Vertical, 10);
    accoglienza.set_valign(gtk::Align::Center);
    accoglienza.set_halign(gtk::Align::Center);
    let icona = gtk::Image::from_icon_name(APP_ID);
    icona.set_pixel_size(96);
    accoglienza.append(&icona);
    let invito = gtk::Label::new(Some(t(Testo::TrascinaQui)));
    invito.add_css_class("title-2");
    accoglienza.append(&invito);
    let cosa = gtk::Label::new(Some(t(Testo::CosaApre)));
    cosa.add_css_class("dim-label");
    accoglienza.append(&cosa);
    let scegli = gtk::Button::with_label(t(Testo::ApriDocumento));
    scegli.add_css_class("suggested-action");
    scegli.add_css_class("pill");
    scegli.set_halign(gtk::Align::Center);
    scegli.set_margin_top(8);
    scegli.set_action_name(Some("win.apri"));
    accoglienza.append(&scegli);

    // Le pagine.
    let colonna = gtk::Box::new(gtk::Orientation::Vertical, MARGINE);
    colonna.set_halign(gtk::Align::Center);
    colonna.set_margin_top(MARGINE);
    colonna.set_margin_bottom(MARGINE);
    colonna.set_margin_start(MARGINE);
    colonna.set_margin_end(MARGINE);
    let scorre = gtk::ScrolledWindow::new();
    scorre.set_child(Some(&colonna));
    scorre.add_css_class("cannocchiale-fondo");

    let pila = gtk::Stack::new();
    pila.add_named(&accoglienza, Some("accoglienza"));
    pila.add_named(&scorre, Some("documento"));
    pila.set_visible_child_name("accoglienza");

    // La barra in alto.
    let titolo = gtk::Label::new(Some("Cannocchiale"));
    titolo.add_css_class("title");
    titolo.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    let sotto = gtk::Label::new(None);
    sotto.add_css_class("subtitle");
    sotto.set_visible(false);
    let titoli = gtk::Box::new(gtk::Orientation::Vertical, 0);
    titoli.set_valign(gtk::Align::Center);
    titoli.append(&titolo);
    titoli.append(&sotto);
    let barra = gtk::HeaderBar::new();
    barra.set_title_widget(Some(&titoli));

    let apri = bottone("document-open-symbolic", t(Testo::Apri), "win.apri");
    let meno = bottone("zoom-out-symbolic", t(Testo::Riduci), "win.meno");
    let piu = bottone("zoom-in-symbolic", t(Testo::Ingrandisci), "win.piu");
    let larghezza = bottone("zoom-fit-best-symbolic", t(Testo::PaginaIntera), "win.larghezza");
    let stampa = bottone("document-print-symbolic", t(Testo::Stampa), "win.stampa");
    let ricarica = bottone("view-refresh-symbolic", t(Testo::Ricarica), "win.ricarica");
    let intero = bottone("view-fullscreen-symbolic", t(Testo::SchermoIntero), "win.intero");
    let impostazioni = bottone("emblem-system-symbolic", t(Testo::Impostazioni), "win.impostazioni");
    barra.pack_start(&apri);
    let zoom = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    zoom.add_css_class("linked");
    zoom.append(&meno);
    zoom.append(&larghezza);
    zoom.append(&piu);
    barra.pack_start(&zoom);
    barra.pack_end(&impostazioni);
    barra.pack_end(&intero);
    barra.pack_end(&stampa);
    barra.pack_end(&ricarica);

    let finestra = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Cannocchiale")
        .icon_name(APP_ID)
        .default_width(900)
        .default_height(1000)
        .child(&pila)
        .build();
    finestra.set_titlebar(Some(&barra));

    let f = Rc::new(Finestra {
        finestra,
        pila,
        scorre,
        colonna,
        titolo,
        sotto,
        col_documento: vec![meno, piu, larghezza, stampa, ricarica],
        stato: RefCell::new(Stato { zoom: 1.0, ..Default::default() }),
        ancora: Cell::new(None),
    });
    for b in &f.col_documento {
        b.set_sensitive(false);
    }

    // Le azioni della barra e delle scorciatoie.
    let azione = |nome: &str, fai: fn(&Rc<Finestra>)| {
        let a = gio::SimpleAction::new(nome, None);
        let debole = Rc::downgrade(&f);
        a.connect_activate(move |_, _| {
            if let Some(f) = debole.upgrade() {
                fai(&f);
            }
        });
        f.finestra.add_action(&a);
    };
    azione("apri", |f| f.scegli());
    azione("stampa", |f| f.stampa());
    azione("ricarica", |f| f.ricarica());
    azione("intero", |f| f.schermo_intero());
    azione("piu", |f| f.zooma(1.25));
    azione("meno", |f| f.zooma(1.0 / 1.25));
    azione("larghezza", |f| f.zoom_a(1.0));
    azione("impostazioni", |_| {
        rustbox::plancia::apri("cannocchiale");
    });

    // Esc esce dallo schermo intero.
    let tasti = gtk::EventControllerKey::new();
    let debole = Rc::downgrade(&f);
    tasti.connect_key_pressed(move |_, tasto, _, _| {
        let Some(f) = debole.upgrade() else { return glib::Propagation::Proceed };
        if tasto == gdk::Key::Escape && f.finestra.is_fullscreen() {
            f.finestra.unfullscreen();
            return glib::Propagation::Stop;
        }
        // PagSu/PagGiù, Home e Fine scorrono anche se niente ha il fuoco.
        let v = f.scorre.vadjustment();
        let passo = v.page_size() * 0.9;
        let dove = match tasto {
            gdk::Key::Page_Down => v.value() + passo,
            gdk::Key::Page_Up => v.value() - passo,
            gdk::Key::Home => v.lower(),
            gdk::Key::End => v.upper(),
            _ => return glib::Propagation::Proceed,
        };
        v.set_value(dove.clamp(v.lower(), v.upper() - v.page_size()));
        glib::Propagation::Stop
    });
    f.finestra.add_controller(tasti);

    // Ctrl+rotella ingrandisce e rimpicciolisce.
    let rotella = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    rotella.set_propagation_phase(gtk::PropagationPhase::Capture);
    let debole = Rc::downgrade(&f);
    rotella.connect_scroll(move |c, _, dy| {
        let Some(f) = debole.upgrade() else { return glib::Propagation::Proceed };
        if !c.current_event_state().contains(gdk::ModifierType::CONTROL_MASK) || dy == 0.0 {
            return glib::Propagation::Proceed;
        }
        f.zooma(if dy < 0.0 { 1.1 } else { 1.0 / 1.1 });
        glib::Propagation::Stop
    });
    f.scorre.add_controller(rotella);

    // Scorrendo si disegnano le pagine che arrivano; cambiando le misure si torna al punto di prima.
    let v = f.scorre.vadjustment();
    let debole = Rc::downgrade(&f);
    v.connect_value_changed(move |_| {
        if let Some(f) = debole.upgrade() {
            f.disegna_visibili();
        }
    });
    let debole = Rc::downgrade(&f);
    v.connect_changed(move |v| {
        let Some(f) = debole.upgrade() else { return };
        if let Some(frazione) = f.ancora.get()
            && v.upper() > v.page_size()
        {
            f.ancora.set(None);
            v.set_value(frazione * v.upper());
        }
        f.disegna_visibili();
    });

    // La finestra non dice quando cambia larghezza: la si guarda ogni tanto.
    let debole = Rc::downgrade(&f);
    glib::timeout_add_local(Duration::from_millis(150), move || {
        let Some(f) = debole.upgrade() else { return glib::ControlFlow::Break };
        let larga = f.spazio();
        if f.stato.borrow().documento.is_some() && larga != f.stato.borrow().larghezza {
            f.impagina();
        }
        glib::ControlFlow::Continue
    });

    // Un file trascinato nella finestra si apre.
    let lascia = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let debole = Rc::downgrade(&f);
    lascia.connect_drop(move |_, valore, _, _| {
        let (Some(f), Ok(file)) = (debole.upgrade(), valore.get::<gdk::FileList>()) else {
            return false;
        };
        match file.files().first().and_then(|x| x.path()) {
            Some(p) => {
                f.apri(&p);
                true
            }
            None => false,
        }
    });
    f.finestra.add_controller(lascia);

    // Chiudendo la finestra si smette di disegnare.
    let debole = Rc::downgrade(&f);
    f.finestra.connect_close_request(move |_| {
        if let Some(f) = debole.upgrade() {
            let mut s = f.stato.borrow_mut();
            s.generazione += 1;
            s.documento = None;
            APERTE.with_borrow_mut(|a| a.retain(|x| !Rc::ptr_eq(x, &f)));
        }
        glib::Propagation::Proceed
    });

    APERTE.with_borrow_mut(|a| a.push(f.clone()));
    f.finestra.present();
    f
}

thread_local! {
    /// Le finestre aperte: le tiene in vita finché non le si chiude.
    static APERTE: RefCell<Vec<Rc<Finestra>>> = const { RefCell::new(Vec::new()) };
}

impl Finestra {
    /// La larghezza in cui stanno le pagine.
    fn spazio(&self) -> i32 {
        self.scorre.width() - 2 * MARGINE
    }

    /// Apre un documento in questa finestra; se ne ha già uno, in una finestra nuova.
    pub fn apri(self: &Rc<Self>, percorso: &Path) {
        if self.stato.borrow().documento.is_some() {
            if let Some(app) = self.finestra.application() {
                nuova(&app).carica(percorso.to_path_buf(), 1.0, 0.0);
            }
            return;
        }
        self.carica(percorso.to_path_buf(), 1.0, 0.0);
    }

    /// Legge il PDF in sottofondo e prepara le pagine, con lo zoom e il punto della barra di scorrimento.
    fn carica(self: &Rc<Self>, percorso: PathBuf, zoom: f64, frazione: f64) {
        self.sotto.set_label(t(Testo::Apro));
        self.sotto.set_visible(true);
        let f = self.clone();
        glib::spawn_future_local(async move {
            let p = percorso.clone();
            let esito = gio::spawn_blocking(move || Documento::apri(&p)).await;
            match esito {
                Ok(Ok(documento)) => f.mostra(Arc::new(documento), percorso, zoom, frazione),
                Ok(Err(e)) => f.avviso(t(Testo::NonSiApre), &format!("{e:#}")),
                Err(_) => f.avviso(t(Testo::NonSiApre), &percorso.display().to_string()),
            }
            if f.stato.borrow().documento.is_none() {
                f.sotto.set_visible(false);
            }
        });
    }

    fn mostra(self: &Rc<Self>, documento: Arc<Documento>, percorso: PathBuf, zoom: f64, frazione: f64) {
        while let Some(figlio) = self.colonna.first_child() {
            self.colonna.remove(&figlio);
        }
        let quante = documento.quante();
        let misure: Vec<_> = (0..quante).map(|i| documento.misure(i)).collect();
        let pagine: Vec<gtk::Picture> = (0..quante)
            .map(|_| {
                let p = gtk::Picture::new();
                p.set_can_shrink(true);
                p.set_content_fit(gtk::ContentFit::Fill);
                p.set_halign(gtk::Align::Center);
                p.add_css_class("cannocchiale-pagina");
                self.colonna.append(&p);
                p
            })
            .collect();
        {
            let mut s = self.stato.borrow_mut();
            s.generazione += 1;
            s.documento = Some(documento);
            s.pagine = pagine;
            s.misure = misure;
            s.disegnate = vec![0.0; quante];
            s.in_corso.clear();
            s.zoom = zoom;
            s.percorso = Some(percorso.clone());
        }
        let nome = percorso.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.titolo.set_label(&nome);
        self.finestra.set_title(Some(&nome));
        self.sotto.set_label(&n_pagine(quante));
        self.sotto.set_visible(true);
        for b in &self.col_documento {
            b.set_sensitive(true);
        }
        self.pila.set_visible_child_name("documento");
        self.ancora.set(Some(frazione));
        self.impagina();
    }

    /// Pixel (logici) per punto tipografico, con lo zoom: a 1 la pagina più larga sta nella finestra.
    fn per_punto(s: &Stato, spazio: i32) -> f64 {
        let piu_larga = s.misure.iter().map(|m| m.0).fold(1.0, f64::max);
        (spazio.max(100) as f64 / piu_larga) * s.zoom
    }

    /// Dà a ogni pagina la sua misura per la larghezza e lo zoom di adesso.
    fn impagina(self: &Rc<Self>) {
        let spazio = self.spazio();
        let misure: Vec<(i32, i32)> = {
            let mut s = self.stato.borrow_mut();
            s.larghezza = spazio;
            let ppp = Self::per_punto(&s, spazio);
            s.misure.iter().map(|(l, a)| ((l * ppp).round() as i32, (a * ppp).round() as i32)).collect()
        };
        let pagine = self.stato.borrow().pagine.clone();
        for (p, (l, a)) in pagine.iter().zip(misure) {
            p.set_size_request(l, a);
        }
        self.disegna_visibili();
    }

    /// Chiede i disegni delle pagine vicine a quello che si vede e butta quelli lontani.
    fn disegna_visibili(self: &Rc<Self>) {
        let v = self.scorre.vadjustment();
        let (sopra, alto) = (v.value(), v.page_size().max(1.0));
        let scala = self.finestra.scale_factor() as f64;
        let mut da_fare: Vec<(f64, usize)> = Vec::new();
        {
            let mut s = self.stato.borrow_mut();
            // Prima che la finestra abbia una misura non si sa quanto grandi disegnarle.
            if s.documento.is_none() || s.larghezza < 100 {
                return;
            }
            let voluti = Self::per_punto(&s, s.larghezza) * scala;
            for i in 0..s.pagine.len() {
                let p = &s.pagine[i];
                let Some(b) = p.compute_bounds(&self.colonna) else { continue };
                let (y, h) = (b.y() as f64 + MARGINE as f64, b.height() as f64);
                if y + h < sopra - 4.0 * alto || y > sopra + 5.0 * alto {
                    if s.disegnate[i] != 0.0 {
                        p.set_paintable(None::<&gdk::Paintable>);
                        s.disegnate[i] = 0.0;
                    }
                } else if y + h >= sopra - alto
                    && y <= sopra + 2.0 * alto
                    && (s.disegnate[i] - voluti).abs() > 0.01
                    && !s.in_corso.contains(&i)
                {
                    da_fare.push(((y + h / 2.0 - (sopra + alto / 2.0)).abs(), i));
                }
            }
            da_fare.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        for (_, i) in da_fare {
            if self.stato.borrow().in_corso.len() >= INSIEME {
                break;
            }
            self.disegna(i);
        }
    }

    fn disegna(self: &Rc<Self>, i: usize) {
        let (documento, generazione, ppp, pagina) = {
            let mut s = self.stato.borrow_mut();
            let Some(d) = s.documento.clone() else { return };
            s.in_corso.insert(i);
            let ppp = Self::per_punto(&s, s.larghezza) * self.finestra.scale_factor() as f64;
            (d, s.generazione, ppp, s.pagine[i].clone())
        };
        // La finestra serve solo debole: se la si chiude il disegno si butta.
        let io = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let immagine = gio::spawn_blocking(move || documento.pixel(i, ppp as f32, ppp as f32)).await;
            let Some(f) = io.upgrade() else { return };
            {
                let mut s = f.stato.borrow_mut();
                if s.generazione != generazione {
                    return;
                }
                s.in_corso.remove(&i);
                if let Ok(im) = immagine
                    && im.larga > 0
                {
                    let trama = gdk::MemoryTexture::new(
                        im.larga as i32,
                        im.alta as i32,
                        gdk::MemoryFormat::R8g8b8a8,
                        &glib::Bytes::from_owned(im.rgba),
                        im.larga * 4,
                    );
                    pagina.set_paintable(Some(&trama));
                    s.disegnate[i] = ppp;
                }
            }
            f.disegna_visibili();
        });
    }

    fn zooma(self: &Rc<Self>, quanto: f64) {
        let z = self.stato.borrow().zoom * quanto;
        self.zoom_a(z);
    }

    fn zoom_a(self: &Rc<Self>, zoom: f64) {
        if self.stato.borrow().documento.is_none() {
            return;
        }
        let zoom = zoom.clamp(0.2, 8.0);
        let v = self.scorre.vadjustment();
        if v.upper() > 0.0 {
            self.ancora.set(Some(v.value() / v.upper()));
        }
        self.stato.borrow_mut().zoom = zoom;
        self.impagina();
    }

    /// Rilegge il file (cambiato fuori), restando allo stesso punto.
    fn ricarica(self: &Rc<Self>) {
        let (percorso, zoom) = {
            let s = self.stato.borrow();
            (s.percorso.clone(), s.zoom)
        };
        let Some(percorso) = percorso else { return };
        let v = self.scorre.vadjustment();
        let frazione = if v.upper() > 0.0 { v.value() / v.upper() } else { 0.0 };
        self.carica(percorso, zoom, frazione);
    }

    fn schermo_intero(&self) {
        if self.finestra.is_fullscreen() {
            self.finestra.unfullscreen();
        } else {
            self.finestra.fullscreen();
        }
    }

    fn scegli(self: &Rc<Self>) {
        let filtro = gtk::FileFilter::new();
        filtro.set_name(Some(t(Testo::DocumentiPdf)));
        filtro.add_mime_type("application/pdf");
        filtro.add_suffix("pdf");
        let filtri = gio::ListStore::new::<gtk::FileFilter>();
        filtri.append(&filtro);
        let dialogo = gtk::FileDialog::builder()
            .title(t(Testo::ApriDocumento))
            .filters(&filtri)
            .build();
        let f = self.clone();
        dialogo.open(Some(&self.finestra), gio::Cancellable::NONE, move |esito| {
            if let Some(p) = esito.ok().and_then(|file| file.path()) {
                f.apri(&p);
            }
        });
    }

    fn stampa(&self) {
        let (documento, percorso) = {
            let s = self.stato.borrow();
            (s.documento.clone(), s.percorso.clone())
        };
        let Some(documento) = documento else { return };
        let nome = percorso
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Cannocchiale".into());
        if let Err(e) = crate::stampa::stampa(&self.finestra, documento, &nome) {
            self.avviso(t(Testo::NonStampa), &e);
        }
    }

    fn avviso(&self, titolo: &str, testo: &str) {
        gtk::AlertDialog::builder()
            .message(titolo)
            .detail(testo)
            .modal(true)
            .build()
            .show(Some(&self.finestra));
    }
}
