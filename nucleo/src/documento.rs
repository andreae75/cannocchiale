use std::path::Path;

use anyhow::{Context, Result, bail};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::Pixmap;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

use crate::{Testo, t};

/// Una pagina in pixel, quattro byte l'uno (rosso, verde, blu, 255), dalla prima riga in giù.
pub struct Immagine {
    pub larga: usize,
    pub alta: usize,
    pub rgba: Vec<u8>,
}

/// Un PDF aperto.
pub struct Documento {
    pdf: Pdf,
    impostazioni: InterpreterSettings,
}

impl Documento {
    pub fn apri(percorso: &Path) -> Result<Self> {
        let dati = std::fs::read(percorso).with_context(|| format!("{}", percorso.display()))?;
        Self::leggi(dati)
    }

    pub fn leggi(dati: Vec<u8>) -> Result<Self> {
        // hayro prova da solo la password vuota, che basta ai PDF solo «protetti dalla stampa».
        let pdf = match Pdf::new(dati) {
            Ok(pdf) => pdf,
            Err(LoadPdfError::Decryption(_)) => bail!(t(Testo::Protetto)),
            Err(LoadPdfError::Invalid) => bail!(t(Testo::NonPdf)),
        };
        Ok(Self {
            pdf,
            impostazioni: InterpreterSettings::default(),
        })
    }

    pub fn quante(&self) -> usize {
        self.pdf.pages().len()
    }

    /// Larghezza e altezza della pagina in punti tipografici, già girata se il PDF la vuole girata.
    pub fn misure(&self, pagina: usize) -> (f64, f64) {
        let (larga, alta) = self.pdf.pages()[pagina].render_dimensions();
        (larga.into(), alta.into())
    }

    /// La pagina come PNG su fondo bianco, con `pixel_per_punto` pixel per ogni punto tipografico.
    pub fn immagine(&self, pagina: usize, pixel_per_punto: f32) -> Vec<u8> {
        self.disegna(pagina, pixel_per_punto, pixel_per_punto)
            .into_png()
            .unwrap_or_default()
    }

    /// La pagina in pixel su fondo bianco, per la stampa: le stampanti possono avere
    /// più punti in un verso che nell'altro.
    pub fn pixel(&self, pagina: usize, per_punto_x: f32, per_punto_y: f32) -> Immagine {
        let disegno = self.disegna(pagina, per_punto_x, per_punto_y);
        Immagine {
            larga: disegno.width().into(),
            alta: disegno.height().into(),
            rgba: disegno.data_as_u8_slice().to_vec(),
        }
    }

    fn disegna(&self, pagina: usize, x_scale: f32, y_scale: f32) -> Pixmap {
        render(
            &self.pdf.pages()[pagina],
            &RenderCache::new(),
            &self.impostazioni,
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale,
                y_scale,
                bg_color: WHITE,
            },
        )
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    /// Un PDF di una pagina A4 con un quadrato nero, scritto a mano.
    fn pdf_minimo() -> Vec<u8> {
        let oggetti = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>",
            "<< /Length 26 >>\nstream\n100 100 200 200 re f\nendstream",
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut posizioni = Vec::new();
        for (i, o) in oggetti.iter().enumerate() {
            posizioni.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
        }
        let xref = pdf.len();
        pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", oggetti.len() + 1).bytes());
        for p in posizioni {
            pdf.extend(format!("{p:010} 00000 n \n").bytes());
        }
        pdf.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                oggetti.len() + 1
            )
            .bytes(),
        );
        pdf
    }

    #[test]
    fn disegna_una_pagina() {
        let d = Documento::leggi(pdf_minimo()).unwrap();
        assert_eq!(d.quante(), 1);
        assert_eq!(d.misure(0), (595.0, 842.0));
        assert!(d.immagine(0, 1.0).starts_with(b"\x89PNG"));
    }

    #[test]
    fn rifiuta_chi_non_e_un_pdf() {
        assert!(Documento::leggi(b"ciao".to_vec()).is_err());
    }
}
