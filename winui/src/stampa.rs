//! La stampa: il dialogo di Windows, poi una pagina alla volta disegnata alla nitidezza
//! della stampante. Gira tutta su un suo thread, così intanto il documento si può guardare.

use std::ffi::c_void;
use std::sync::Mutex;

use anyhow::{Result, bail};
use cannocchiale_nucleo::{Documento, Immagine};
use windows::Win32::Foundation::{
    ERROR_CANCELLED, ERROR_PRINT_CANCELLED, GlobalFree, HGLOBAL, HWND,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DEVMODEW, DIB_RGB_COLORS, DM_ORIENTATION, DeleteDC,
    GetDeviceCaps, HDC, HORZRES, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX,
    PHYSICALOFFSETY, PHYSICALWIDTH, RGBQUAD, ResetDCW, SRCCOPY, StretchDIBits, VERTRES,
};
use windows::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, PD_ALLPAGES, PD_NOSELECTION, PD_PAGENUMS, PD_RETURNDC,
    PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGW, PrintDlgW,
};
use windows::core::{Error, HSTRING, PCWSTR};

/// Oltre questa nitidezza (punti per pollice) non si disegna: la stampante ripete i punti.
/// A 600 una pagina a colori peserebbe 100 MB nella coda di stampa.
const DPI_MASSIMI: i32 = 300;
/// Ogni pagina va alla stampante a strisce: quelle tutte bianche si saltano.
const ALTEZZA_STRISCIA: usize = 64;

/// Occupato finché si stampa: chi chiude la finestra aspetta la fine, o il foglio resterebbe a metà.
static IN_STAMPA: Mutex<()> = Mutex::new(());

pub fn aspetta_la_fine() {
    drop(IN_STAMPA.lock());
}

/// Chiede come stampare e stampa; `avanza` riceve il numero della pagina in corso e quante sono.
/// Se chi stampa ci ripensa non è un errore. `padrona` è la finestra sotto il dialogo.
pub fn stampa(
    padrona: isize,
    documento: &Documento,
    nome: &str,
    mut avanza: impl FnMut(usize, usize),
) -> Result<()> {
    unsafe {
        // I pannelli di alcune stampanti, nel dialogo, usano COM.
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let esito = chiedi_e_stampa(padrona, documento, nome, &mut avanza);
        if com {
            CoUninitialize();
        }
        esito
    }
}

unsafe fn chiedi_e_stampa(
    padrona: isize,
    documento: &Documento,
    nome: &str,
    avanza: &mut dyn FnMut(usize, usize),
) -> Result<()> {
    unsafe {
        let ultima = documento.quante().min(u16::MAX as usize) as u16;
        let mut scelte = PRINTDLGW {
            lStructSize: size_of::<PRINTDLGW>() as u32,
            hwndOwner: HWND(padrona as *mut c_void),
            // Copie e fascicoli li fa la stampante.
            Flags: PD_ALLPAGES | PD_NOSELECTION | PD_RETURNDC | PD_USEDEVMODECOPIESANDCOLLATE,
            nFromPage: 1,
            nToPage: ultima,
            nMinPage: 1,
            nMaxPage: ultima,
            nCopies: 1,
            ..Default::default()
        };
        let si = PrintDlgW(&mut scelte).as_bool();
        let errore = CommDlgExtendedError().0;
        let esito = if si {
            let _occupato = IN_STAMPA.lock();
            let pagine = if scelte.Flags.contains(PD_PAGENUMS) {
                let (a, b) = (scelte.nFromPage, scelte.nToPage);
                a.min(b).max(1) as usize - 1..a.max(b).min(ultima) as usize
            } else {
                0..documento.quante()
            };
            let modo = GlobalLock(scelte.hDevMode) as *mut DEVMODEW;
            let esito = manda(scelte.hDC, modo, documento, nome, pagine, avanza);
            let _ = GlobalUnlock(scelte.hDevMode);
            esito
        } else if errore != 0 {
            Err(anyhow::anyhow!("PrintDlg 0x{errore:X}"))
        } else {
            Ok(())
        };
        if !scelte.hDC.is_invalid() {
            let _ = DeleteDC(scelte.hDC);
        }
        for memoria in [scelte.hDevMode, scelte.hDevNames] {
            if memoria != HGLOBAL::default() {
                let _ = GlobalFree(Some(memoria));
            }
        }
        esito
    }
}

unsafe fn manda(
    dc: HDC,
    modo: *mut DEVMODEW,
    documento: &Documento,
    nome: &str,
    pagine: std::ops::Range<usize>,
    avanza: &mut dyn FnMut(usize, usize),
) -> Result<()> {
    unsafe {
        let nome = HSTRING::from(nome);
        let lavoro = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(nome.as_ptr()),
            ..Default::default()
        };
        let quante = pagine.len();
        let mut aperto = false;
        for (fatte, pagina) in pagine.enumerate() {
            avanza(fatte + 1, quante);
            gira_il_foglio(dc, modo, documento.misure(pagina));
            if !aperto {
                if StartDocW(dc, &lavoro) <= 0 {
                    return annullata_o_errore();
                }
                aperto = true;
            }
            if StartPage(dc) <= 0 || !disegna(dc, documento, pagina) || EndPage(dc) <= 0 {
                let esito = annullata_o_errore();
                AbortDoc(dc);
                return esito;
            }
        }
        if aperto && EndDoc(dc) <= 0 {
            return annullata_o_errore();
        }
        Ok(())
    }
}

/// «Stampa su PDF» chiuso senza scegliere il file, o la stampa tolta dalla coda: non sono errori.
fn annullata_o_errore() -> Result<()> {
    let errore = Error::from_thread();
    if [ERROR_CANCELLED, ERROR_PRINT_CANCELLED]
        .iter()
        .any(|e| e.to_hresult() == errore.code())
    {
        return Ok(());
    }
    bail!("{}", errore.message())
}

/// Mette il foglio per il lungo o per il largo, come la pagina. Solo se serve: cambiarlo
/// fa ricominciare da un foglio nuovo chi stampa fronte e retro.
unsafe fn gira_il_foglio(dc: HDC, modo: *mut DEVMODEW, (larga, alta): (f64, f64)) {
    unsafe {
        let foglio_largo =
            GetDeviceCaps(Some(dc), PHYSICALWIDTH) > GetDeviceCaps(Some(dc), PHYSICALHEIGHT);
        if modo.is_null() || larga == alta || (larga > alta) == foglio_largo {
            return;
        }
        let attuale = &mut (*modo).Anonymous1.Anonymous1.dmOrientation;
        // 1 = in piedi, 2 = sdraiato. Si scambia quello che c'è: un foglio può nascere largo.
        *attuale = if *attuale == 2 { 1 } else { 2 };
        (*modo).dmFields |= DM_ORIENTATION;
        ResetDCW(dc, modo);
    }
}

/// La pagina a grandezza vera al centro del foglio, rimpicciolita solo se non ci sta.
unsafe fn disegna(dc: HDC, documento: &Documento, pagina: usize) -> bool {
    unsafe {
        let chiedi = |cosa| GetDeviceCaps(Some(dc), cosa);
        let dpi = (chiedi(LOGPIXELSX).max(1), chiedi(LOGPIXELSY).max(1));
        let spazio = (chiedi(HORZRES), chiedi(VERTRES));
        let (larga, alta) = documento.misure(pagina);
        let (larga, alta) = (larga * dpi.0 as f64 / 72.0, alta * dpi.1 as f64 / 72.0);
        let scala = (spazio.0 as f64 / larga)
            .min(spazio.1 as f64 / alta)
            .min(1.0);
        // Quanti punti della stampante per ogni pixel: un numero intero, così il testo resta netto.
        let volte = (
            (dpi.0 + DPI_MASSIMI - 1) / DPI_MASSIMI,
            (dpi.1 + DPI_MASSIMI - 1) / DPI_MASSIMI,
        );
        let immagine = documento.pixel(
            pagina,
            (dpi.0 as f64 / 72.0 * scala / volte.0 as f64) as f32,
            (dpi.1 as f64 / 72.0 * scala / volte.1 as f64) as f32,
        );
        let posto = |foglio: i32, margine: i32, spazio: i32, lungo: i32| {
            ((foglio - lungo) / 2 - margine).clamp(0, (spazio - lungo).max(0))
        };
        let x = posto(
            chiedi(PHYSICALWIDTH),
            chiedi(PHYSICALOFFSETX),
            spazio.0,
            immagine.larga as i32 * volte.0,
        );
        let y = posto(
            chiedi(PHYSICALHEIGHT),
            chiedi(PHYSICALOFFSETY),
            spazio.1,
            immagine.alta as i32 * volte.1,
        );
        strisce(&immagine).iter().all(|s| {
            let testa = Testa::nuova(immagine.larga, s);
            StretchDIBits(
                dc,
                x,
                y + s.da as i32 * volte.1,
                immagine.larga as i32 * volte.0,
                s.righe as i32 * volte.1,
                0,
                0,
                immagine.larga as i32,
                s.righe as i32,
                Some(s.dati.as_ptr().cast()),
                (&testa as *const Testa).cast::<BITMAPINFO>(),
                DIB_RGB_COLORS,
                SRCCOPY,
            ) > 0
        })
    }
}

/// L'intestazione della bitmap, con i 256 grigi per le strisce senza colori.
#[repr(C)]
struct Testa {
    misure: BITMAPINFOHEADER,
    grigi: [RGBQUAD; 256],
}

impl Testa {
    fn nuova(larga: usize, striscia: &Striscia) -> Self {
        Self {
            misure: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: larga as i32,
                biHeight: striscia.righe as i32,
                biPlanes: 1,
                biBitCount: if striscia.grigia { 8 } else { 24 },
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            grigi: std::array::from_fn(|i| RGBQUAD {
                rgbBlue: i as u8,
                rgbGreen: i as u8,
                rgbRed: i as u8,
                rgbReserved: 0,
            }),
        }
    }
}

struct Striscia {
    da: usize,
    righe: usize,
    grigia: bool,
    /// Come li vuole Windows: dall'ultima riga alla prima, ognuna lunga un multiplo di 4 byte.
    dati: Vec<u8>,
}

fn strisce(immagine: &Immagine) -> Vec<Striscia> {
    let riga = immagine.larga * 4;
    immagine
        .rgba
        .chunks(riga * ALTEZZA_STRISCIA)
        .enumerate()
        .filter(|(_, pezzo)| pezzo.iter().any(|b| *b != 255))
        .map(|(i, pezzo)| {
            let grigia = pezzo.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2]);
            let mut dati = Vec::new();
            for r in pezzo.chunks_exact(riga).rev() {
                if grigia {
                    dati.extend(r.chunks_exact(4).map(|p| p[0]));
                } else {
                    dati.extend(r.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]));
                }
                dati.resize(dati.len().next_multiple_of(4), 0);
            }
            Striscia {
                da: i * ALTEZZA_STRISCIA,
                righe: pezzo.len() / riga,
                grigia,
                dati,
            }
        })
        .collect()
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn salta_il_bianco_e_riconosce_i_grigi() {
        // Larga 3, così le righe hanno bisogno del riempimento; tre strisce, l'ultima corta.
        let (larga, alta) = (3, ALTEZZA_STRISCIA * 2 + 2);
        let mut rgba = vec![255; larga * alta * 4];
        let riga = ALTEZZA_STRISCIA * larga * 4;
        rgba[riga..riga + 3].copy_from_slice(&[7, 7, 7]);
        rgba[riga * 2..riga * 2 + 3].copy_from_slice(&[1, 2, 3]);
        let s = strisce(&Immagine { larga, alta, rgba });
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].da, s[0].righe, s[0].grigia), (64, 64, true));
        assert_eq!(s[0].dati.len(), 4 * 64);
        assert_eq!(s[0].dati[4 * 63], 7);
        assert_eq!((s[1].da, s[1].righe, s[1].grigia), (128, 2, false));
        assert_eq!(s[1].dati.len(), 12 * 2);
        assert_eq!(s[1].dati[12..15], [3, 2, 1]);
    }
}
