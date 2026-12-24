<p align="center"><img src="docs/cannocchiale.png" width="96" alt="L'ingranaggio di Rustbox con un foglio e un cannocchiale"></p>

# Cannocchiale

Visualizzatore di documenti PDF, semplice: le pagine una sotto l'altra, si scorre e si ingrandisce.
Le pagine le disegna [hayro](https://github.com/LaurenzV/hayro), scritto tutto in Rust, dentro il
programma: niente da installare, nessuna libreria di sistema.

Fa parte di **[Rustbox](https://github.com/andreae75/rustbox)**, una raccolta di programmini in Rust
che seguono le stesse regole.

Come gli altri: una parte comune (`nucleo/`, il PDF e i testi in sei lingue) e una finestra per
sistema. C'è quella per Windows (`winui/`, WinUI 3) e quella per Linux (`gtk/`, GTK4); per il Mac è da fare.

Le pagine si disegnano in sottofondo, dalla prima all'ultima; la finestra crea solo quelle che si
vedono, così anche un PDF di centinaia di pagine si apre subito e occupa poca memoria.

## Comandi

| Cosa | Come |
|---|---|
| Aprire | Trascinare il file sulla finestra, Ctrl+O, o «Apri con» |
| Scorrere | Rotella, barre di scorrimento, PagSu/PagGiù |
| Ingrandire / rimpicciolire | Ctrl+rotella, Ctrl+ e Ctrl−; Ctrl+0 torna alla larghezza della finestra |
| Stampare | Ctrl+P |
| Rileggere il file se è cambiato | F5 |
| Schermo intero | F11 o Alt+Invio; Esc per uscire |

## Stampa

Il dialogo è quello del sistema (Windows o GTK): stampante, pagine, copie, fronte e retro. Le pagine escono a
grandezza vera, rimpicciolite solo se non stanno nel foglio; quelle larghe girano il foglio da sole.
Alla stampante arrivano come immagini a 300 punti per pollice, non come testo.

## Cosa non fa

Niente modifica, firma, moduli o ricerca nel testo: solo guardare e stampare. I PDF protetti da una password
vera non si aprono; quelli solo «protetti dalla stampa» sì.

## Lingue

Italiano, inglese, tedesco, spagnolo, francese e portoghese: quella scelta in Plancia, o quella
del sistema. Per provarne un'altra: variabile `RUSTBOX_LINGUA=de`.

## Impostazioni

Stanno in [Plancia](https://github.com/andreae75/plancia), il pannello di Rustbox: l'icona con
l'ingranaggio in basso a destra la apre alla pagina di Cannocchiale. Per ora c'è solo «solo una
copia aperta».

## Installazione

`cargo build --release -p cannocchiale-winui` produce un solo `Cannocchiale.exe`, che usa il
Windows App Runtime 2 già installato; va con gli altri programmi di Rustbox nella stessa cartella.

Su Linux (GTK4) `./installa.sh` lo installa per l'utente in `~/.local`, senza sudo: programma,
lanciatore e icona. Per farne il programma dei PDF c'è «Associa le estensioni» nella pagina di
Cannocchiale in Plancia, oppure `xdg-mime default io.github.andreae75.Cannocchiale.desktop application/pdf`.

Il codice è scritto con l'aiuto dell'IA (Claude). Licenza MIT.
