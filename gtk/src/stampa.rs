//! La stampa con il dialogo di GTK: stampante, pagine, copie, fronte e retro.
//! Le pagine escono a grandezza vera, rimpicciolite solo se non stanno nel foglio; quelle
//! larghe girano il foglio da sole. Alla stampante arrivano come immagini a 300 punti per
//! pollice, come su Windows.

use std::sync::Arc;

use cannocchiale_nucleo::Documento;
use gtk::cairo;
use gtk::prelude::*;

const PUNTI_PER_POLLICE: f64 = 300.0;

pub fn stampa(finestra: &gtk::ApplicationWindow, documento: Arc<Documento>, nome: &str) -> Result<(), String> {
    let op = gtk::PrintOperation::new();
    op.set_n_pages(documento.quante() as i32);
    op.set_unit(gtk::Unit::Points);
    op.set_job_name(nome);
    op.set_embed_page_setup(true);
    op.set_show_progress(true);

    let d = documento.clone();
    op.connect_request_page_setup(move |_, _, n, impostazione| {
        let (larga, alta) = d.misure(n as usize);
        impostazione.set_orientation(if larga > alta {
            gtk::PageOrientation::Landscape
        } else {
            gtk::PageOrientation::Portrait
        });
    });

    let d = documento;
    op.connect_draw_page(move |_, contesto, n| {
        let n = n as usize;
        let (pl, pa) = d.misure(n);
        let (fl, fa) = (contesto.width(), contesto.height());
        let riduci = (fl / pl).min(fa / pa).min(1.0);
        let (dl, da) = (pl * riduci, pa * riduci);
        let per_punto = (PUNTI_PER_POLLICE / 72.0 * riduci) as f32;
        let im = d.pixel(n, per_punto, per_punto);
        if im.larga == 0 || im.alta == 0 {
            return;
        }
        let Ok(mut superficie) = cairo::ImageSurface::create(cairo::Format::Rgb24, im.larga as i32, im.alta as i32) else {
            return;
        };
        let passo = superficie.stride() as usize;
        if let Ok(mut dati) = superficie.data() {
            // Cairo vuole blu, verde, rosso, (niente) per pixel.
            for y in 0..im.alta {
                for x in 0..im.larga {
                    let s = (y * im.larga + x) * 4;
                    let o = y * passo + x * 4;
                    dati[o] = im.rgba[s + 2];
                    dati[o + 1] = im.rgba[s + 1];
                    dati[o + 2] = im.rgba[s];
                    dati[o + 3] = 255;
                }
            }
        }
        superficie.mark_dirty();
        let cr = contesto.cairo_context();
        cr.translate((fl - dl) / 2.0, (fa - da) / 2.0);
        cr.scale(dl / im.larga as f64, da / im.alta as f64);
        if cr.set_source_surface(&superficie, 0.0, 0.0).is_ok() {
            let _ = cr.paint();
        }
    });

    op.run(gtk::PrintOperationAction::PrintDialog, Some(finestra))
        .map(|_| ())
        .map_err(|e| e.to_string())
}
