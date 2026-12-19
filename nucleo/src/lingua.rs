//! I testi dell'interfaccia nelle sei lingue di Rustbox. La lingua la sceglie
//! `rustbox::lingua` (Plancia o il sistema).

pub use rustbox::{Lingua, lingua};

/// Ogni testo dell'interfaccia ha una voce qui.
#[derive(Clone, Copy)]
pub enum Testo {
    TrascinaQui,
    CosaApre,
    ApriDocumento,
    Apri,
    Stampa,
    NonStampa,
    Ricarica,
    SchermoIntero,
    Ingrandisci,
    Riduci,
    PaginaIntera,
    DocumentiPdf,
    NonSiApre,
    Apro,
    Impostazioni,
    NonPdf,
    Protetto,
}

pub fn t(testo: Testo) -> &'static str {
    use Lingua::*;
    use Testo::*;
    let l = lingua();
    match testo {
        TrascinaQui => match l {
            It => "Trascina qui un documento",
            En => "Drop a document here",
            De => "Dokument hierher ziehen",
            Es => "Arrastra aquí un documento",
            Fr => "Déposez un document ici",
            Pt => "Arraste para aqui um documento",
        },
        CosaApre => match l {
            It => "Documenti PDF (.pdf).",
            En => "PDF documents (.pdf).",
            De => "PDF-Dokumente (.pdf).",
            Es => "Documentos PDF (.pdf).",
            Fr => "Documents PDF (.pdf).",
            Pt => "Documentos PDF (.pdf).",
        },
        ApriDocumento => match l {
            It => "Apri un documento…",
            En => "Open a document…",
            De => "Dokument öffnen…",
            Es => "Abrir un documento…",
            Fr => "Ouvrir un document…",
            Pt => "Abrir um documento…",
        },
        Apri => match l {
            It => "Apri (Ctrl+O)",
            En => "Open (Ctrl+O)",
            De => "Öffnen (Strg+O)",
            Es => "Abrir (Ctrl+O)",
            Fr => "Ouvrir (Ctrl+O)",
            Pt => "Abrir (Ctrl+O)",
        },
        Stampa => match l {
            It => "Stampa (Ctrl+P)",
            En => "Print (Ctrl+P)",
            De => "Drucken (Strg+P)",
            Es => "Imprimir (Ctrl+P)",
            Fr => "Imprimer (Ctrl+P)",
            Pt => "Imprimir (Ctrl+P)",
        },
        NonStampa => match l {
            It => "Non riesco a stampare il documento",
            En => "Can't print the document",
            De => "Das Dokument lässt sich nicht drucken",
            Es => "No se puede imprimir el documento",
            Fr => "Impossible d'imprimer le document",
            Pt => "Não é possível imprimir o documento",
        },
        Ricarica => match l {
            It => "Ricarica (F5)",
            En => "Reload (F5)",
            De => "Neu laden (F5)",
            Es => "Recargar (F5)",
            Fr => "Recharger (F5)",
            Pt => "Recarregar (F5)",
        },
        SchermoIntero => match l {
            It => "Schermo intero (F11)",
            En => "Full screen (F11)",
            De => "Vollbild (F11)",
            Es => "Pantalla completa (F11)",
            Fr => "Plein écran (F11)",
            Pt => "Ecrã inteiro (F11)",
        },
        Ingrandisci => match l {
            It => "Ingrandisci (Ctrl+)",
            En => "Zoom in (Ctrl+)",
            De => "Vergrößern (Strg+)",
            Es => "Ampliar (Ctrl+)",
            Fr => "Agrandir (Ctrl+)",
            Pt => "Ampliar (Ctrl+)",
        },
        Riduci => match l {
            It => "Riduci (Ctrl−)",
            En => "Zoom out (Ctrl−)",
            De => "Verkleinern (Strg−)",
            Es => "Reducir (Ctrl−)",
            Fr => "Réduire (Ctrl−)",
            Pt => "Reduzir (Ctrl−)",
        },
        PaginaIntera => match l {
            It => "Larghezza della finestra (Ctrl+0)",
            En => "Fit to window (Ctrl+0)",
            De => "An Fenster anpassen (Strg+0)",
            Es => "Ajustar a la ventana (Ctrl+0)",
            Fr => "Ajuster à la fenêtre (Ctrl+0)",
            Pt => "Ajustar à janela (Ctrl+0)",
        },
        DocumentiPdf => match l {
            It => "Documenti PDF",
            En => "PDF documents",
            De => "PDF-Dokumente",
            Es => "Documentos PDF",
            Fr => "Documents PDF",
            Pt => "Documentos PDF",
        },
        NonSiApre => match l {
            It => "Non riesco ad aprire il documento",
            En => "Can't open the document",
            De => "Das Dokument lässt sich nicht öffnen",
            Es => "No se puede abrir el documento",
            Fr => "Impossible d'ouvrir le document",
            Pt => "Não é possível abrir o documento",
        },
        Apro => match l {
            It => "Apro…",
            En => "Opening…",
            De => "Wird geöffnet…",
            Es => "Abriendo…",
            Fr => "Ouverture…",
            Pt => "A abrir…",
        },
        NonPdf => match l {
            It => "Il file non è un PDF, o è rovinato.",
            En => "The file is not a PDF, or it is damaged.",
            De => "Die Datei ist kein PDF oder beschädigt.",
            Es => "El archivo no es un PDF o está dañado.",
            Fr => "Le fichier n'est pas un PDF, ou il est endommagé.",
            Pt => "O ficheiro não é um PDF, ou está danificado.",
        },
        Protetto => match l {
            It => "Il PDF è protetto da una password.",
            En => "The PDF is protected by a password.",
            De => "Das PDF ist durch ein Passwort geschützt.",
            Es => "El PDF está protegido con una contraseña.",
            Fr => "Le PDF est protégé par un mot de passe.",
            Pt => "O PDF está protegido por uma palavra-passe.",
        },
        Impostazioni => match l {
            It => "Impostazioni (Plancia)",
            En => "Settings (Plancia)",
            De => "Einstellungen (Plancia)",
            Es => "Ajustes (Plancia)",
            Fr => "Réglages (Plancia)",
            Pt => "Definições (Plancia)",
        },
    }
}

/// «Stampo 3 di 12»
pub fn stampo(pagina: usize, quante: usize) -> String {
    match lingua() {
        Lingua::It => format!("Stampo {pagina} di {quante}"),
        Lingua::En => format!("Printing {pagina} of {quante}"),
        Lingua::De => format!("Drucke {pagina} von {quante}"),
        Lingua::Es => format!("Imprimiendo {pagina} de {quante}"),
        Lingua::Fr => format!("Impression {pagina} sur {quante}"),
        Lingua::Pt => format!("A imprimir {pagina} de {quante}"),
    }
}

/// «12 pagine»
pub fn n_pagine(n: usize) -> String {
    let uno = n == 1;
    match lingua() {
        Lingua::It => format!("{n} {}", if uno { "pagina" } else { "pagine" }),
        Lingua::En => format!("{n} {}", if uno { "page" } else { "pages" }),
        Lingua::De => format!("{n} {}", if uno { "Seite" } else { "Seiten" }),
        Lingua::Es => format!("{n} {}", if uno { "página" } else { "páginas" }),
        Lingua::Fr => format!("{n} {}", if uno { "page" } else { "pages" }),
        Lingua::Pt => format!("{n} {}", if uno { "página" } else { "páginas" }),
    }
}
