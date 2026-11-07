# GeoRuggine — G47

Progetto universitario in Rust per simulare e monitorare una flotta di veicoli.
Server e client sono due eseguibili con interfaccia terminale **Ratatui**.

### Documentazione di progetto
- **Manuale Utente**: [Markdown](documents/deliverables/Manuale_Utente.md) | [LaTeX](documents/deliverables/Manuale_Utente.tex) — installazione, avvio e guida completa alle interfacce TUI di client e server.
- **Manuale del Progettista**: [Markdown](documents/deliverables/Manuale_Progettista.md) | [LaTeX](documents/deliverables/Manuale_Progettista.tex) — architettura interna, protocollo TCP/JSON, persistenza SQLite, macchina a stati e algoritmo di analisi.
- **Test e Benchmark**: [Markdown](documents/deliverables/Test_e_Benchmark.md) | [LaTeX](documents/deliverables/Test_e_Benchmark.tex) — catalogo dei 17 test automatici, dimensioni dei binari e misure del tempo CPU su macOS e Windows.

## Compilazione

Servono Rust/Cargo **1.88 o successivi**, un compilatore C (per SQLite incorporato)
e un terminale interattivo di almeno **60 colonne × 18 righe**; consigliato 100 × 30.
Il progetto è multipiattaforma (verificato su **macOS ARM64** e **Windows x86_64**, con workflow CI anche per **Linux Ubuntu**).

Su Windows installare *MSVC Build Tools*; su macOS *Xcode Command Line Tools*;
su Ubuntu i pacchetti `build-essential` e `pkg-config`.
Installare Rust tramite [rustup](https://rustup.rs/), poi dalla cartella del progetto:

```sh
cargo build --locked --release --bins
```

SQLite è incluso nell'eseguibile: non occorre installare o avviare un database.
Il primo build scarica le dipendenze; `Cargo.lock` ne conserva le versioni.

## Avvio

In un terminale:

```sh
./target/release/server
```

In un secondo terminale:

```sh
./target/release/client --scenario scenarios/milano.csv
```

Aprire altri terminali client per simulare più veicoli, usando account diversi.
In sviluppo si possono usare anche `cargo run --bin server` e
`cargo run --bin client -- --scenario scenarios/milano.csv`.

Il server ascolta su `127.0.0.1:7878`, crea `data/georuggine.db` e scrive il log
CPU in `logs/server-cpu.jsonl`. Le cartelle mancanti vengono create automaticamente.
Avviare un solo server per file database.

```sh
./target/release/server --bind 0.0.0.0:7878 --db data/flotta.db --cpu-log logs/cpu.jsonl
./target/release/client --server 192.168.1.10:7878 --scenario scenarios/roma.csv
```

`--help` elenca le opzioni. La comunicazione usa TCP senza TLS, adatta alla
dimostrazione locale o in una rete didattica fidata. Le password nel database
sono hash Argon2id; non vengono registrate nel log.

## Uso del client

1. Caricare lo scenario con **F**, se non specificato all'avvio.
2. Registrarsi con **C**. Username: 3–32 caratteri tra lettere
   ASCII, numeri, `_`, `-`; password: 8–128 caratteri. Gli username distinguono
   maiuscole e minuscole.
3. Accedere con **A**. Ogni account ammette una connessione attiva.
4. Premere **S** per avviare il percorso. **P** mette in pausa/riprende.
5. Premere **M** per scrivere al server; **2** apre la conversazione.
6. **L** effettua il logout; **Q** o **Ctrl+C** chiude il client.

Nei moduli: **Tab** cambia campo, **Invio** conferma, **Esc** annulla,
**Backspace** cancella, **Ctrl+U** svuota il campo. Le password sono mascherate.

Il client invia una prima posizione al login, poi una ogni **30 secondi**, anche
in pausa e dopo la fine del percorso. Prima di S mantiene la posizione iniziale.
Cambiare file richiede il logout. S riporta il percorso all'inizio: durante una
sessione il conseguente salto di coordinate viene considerato movimento.

In caso di disconnessione il percorso viene sospeso; **R** ristabilisce la
connessione e occorre accedere di nuovo. Le posizioni non trasmesse durante
l'interruzione non vengono inventate o recuperate. Le richieste senza conferma
non vengono ritrasmesse automaticamente.

## Uso del server

| Comando | Operazione |
|---|---|
| 1 / 2 / 3 / 4 | Flotta / messaggi / analisi / eventi e CPU |
| Tab | Schermata successiva |
| ↑ / ↓ | Seleziona utente oppure scorri |
| M | Messaggio all'utente selezionato e connesso |
| B | Broadcast agli utenti connessi |
| G / W / N / I | Analisi del giorno / settimana / mese corrente o intervallo di date personalizzato |
| V | Alterna coordinate del tragitto e intervalli di movimento/pausa |
| ? / F1 | Aiuto |
| Q / Ctrl+C | Arresto del server |

Per un'analisi, selezionare prima l'utente nella flotta. Le statistiche si
aggiornano su richiesta, così consultare un percorso lungo non introduce un
ricalcolo continuo. Viene usato il fuso locale del server; la settimana comincia lunedì.

Account e posizioni rimangono disponibili dopo il riavvio. I messaggi e gli
eventi della sessione sono mantenuti in memoria (ultime 300 voci).
Il broadcast riguarda esclusivamente gli utenti autenticati e connessi.

## Scenari CSV

```csv
secondi,latitudine,longitudine
0,45.464200,9.190000
30,45.464800,9.190700
60,45.464800,9.190700
270,45.465400,9.191400
```

I tempi sono secondi relativi all'avvio: devono essere crescenti e partire da 0.
Fra due righe si mantiene l'ultima posizione raggiunta; dopo l'ultima riga la
posizione rimane costante. Coordinate uguali rappresentano una pausa.
Il separatore decimale è il punto. Il file può contenere al massimo 1 MiB.
Conviene usare tempi multipli di 30 secondi: eventi più brevi del campionamento
potrebbero non comparire nello storico.

- `scenarios/milano.csv`: movimento, pausa di tre minuti e mezzo e ripartenza.
- `scenarios/roma.csv`: movimento continuo, poi sosta nella posizione finale.
- `scenarios/fermo.csv`: veicolo sempre fermo.

## Verifica

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

I test coprono autenticazione, più client TCP, messaggi, persistenza, calcoli
geografici, stati, timer, file CSV, protocollo e TUI. I test temporali usano un
orologio virtuale, senza attendere tre minuti reali. Il workflow
[Rust](.github/workflows/rust.yml) esegue build e verifiche su macOS e Ubuntu.
