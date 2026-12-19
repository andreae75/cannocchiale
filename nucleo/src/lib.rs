//! La parte comune di Cannocchiale: il PDF letto e disegnato pagina per pagina da hayro
//! (tutto in Rust, senza librerie di sistema), e i testi dell'interfaccia nelle sei lingue.
//! Le finestre (WinUI su Windows, GTK4 su Linux e Mac) mostrano solo le pagine.

mod documento;
pub mod lingua;

pub use documento::{Documento, Immagine};
pub use lingua::{Testo, t};
