# Struttura della presentazione GeoRuggine

Presentazione: [GeoRuggine.pptx](GeoRuggine.pptx). Spiegazione: [Spiegazione.md](Spiegazione.md).

Formato 16:9, 12 slide modificabili. Durata indicativa: 10–12 minuti, esclusa una demo facoltativa di 2 minuti. Le note del relatore sono già incluse nel PowerPoint.

Il materiale segue il progetto esistente, con le verifiche e misure raccolte su **macOS ARM64** e **Windows x86_64** (più il workflow CI per Linux Ubuntu).

| Slide | Titolo | Tempo indicativo |
|---|---|---|
| 1 | GeoRuggine | 25 s |
| 2 | Dalla traccia ai requisiti | 45 s |
| 3 | Un server, più veicoli | 60 s |
| 4 | Scelte tecniche essenziali | 55 s |
| 5 | Account, sessioni e storico | 50 s |
| 6 | Simulazione e stati del veicolo | 70 s |
| 7 | Comunicare con la flotta | 45 s |
| 8 | Dal percorso alle statistiche | 75 s |
| 9 | Due interfacce interattive | 50 s |
| 10 | Verifiche e portabilità | 60 s |
| 11 | Consumi e dimensioni misurati | 60 s |
| 12 | Il percorso della dimostrazione | 35 s |

## Contenuti e indicazioni visive

### 1. GeoRuggine

**Messaggio centrale:** Monitorare una flotta simulata con due applicazioni Rust e due TUI.

- Applicazione client/server in Rust
- Geolocalizzazione, comunicazione e analisi
- Interfacce terminali Ratatui per entrambi gli eseguibili

**Visuale:** Copertina con nome del progetto, gruppo e tre funzioni principali.

**Riferimenti:** README.md; documents/Progetto.md

### 2. Dalla traccia ai requisiti

**Messaggio centrale:** Le funzionalità sono guidate dalla traccia e da tre intervalli precisi.

- Posizione ogni 30 secondi
- Fermo dopo almeno 180 secondi di coordinate invariate
- Log del tempo CPU ogni 120 secondi
- Più utenti, autenticazione, messaggi e analisi temporali
- Esecuzione su almeno due piattaforme e dimensione dei binari nel report

**Visuale:** Tre indicatori: 30 s, 180 s, 120 s; elenco breve degli altri requisiti.

**Riferimenti:** documents/Progetto.md; src/models.rs

### 3. Un server, più veicoli

**Messaggio centrale:** Il server decide lo stato della flotta e conserva lo storico.

- Client: account, simulazione e invio delle posizioni
- TCP + JSON: posizioni, richieste e messaggi
- Server: stato della flotta, analisi e TUI operatore
- SQLite: account, sessioni e posizioni

**Visuale:** Diagramma: due client ↔ server con TUI ↔ database SQLite.

**Riferimenti:** src/lib.rs; src/server/mod.rs; src/client/mod.rs; src/storage.rs

### 4. Scelte tecniche essenziali

**Messaggio centrale:** Ogni tecnologia risolve una necessità concreta del progetto.

- Rust: tipi condivisi e gestione esplicita degli errori
- Tokio: connessioni multiple e timer asincroni
- Ratatui + Crossterm: rendering e input da tastiera
- SQLite: un file persistente, senza servizio esterno

**Visuale:** Quattro riquadri: Rust, Tokio, Ratatui/Crossterm, SQLite.

**Riferimenti:** Cargo.toml; src/ui/mod.rs; src/storage.rs; documents/Manuale_Progettista.md

### 5. Account, sessioni e storico

**Messaggio centrale:** Ogni campione appartiene all’utente autenticato e alla sua sessione.

- Password memorizzate come hash Argon2id con salt
- Una sessione attiva per account
- Tre tabelle: users, sessions, positions
- JSON delimitato da newline, ID richiesta e sequenza dei campioni
- Conferma della posizione dopo il salvataggio

**Visuale:** Flusso registrazione → login → campioni; tre tabelle del database.

**Riferimenti:** src/storage.rs; src/protocol.rs; src/server/mod.rs

### 6. Simulazione e stati del veicolo

**Messaggio centrale:** Mettere in pausa il movimento non interrompe la telemetria.

- CSV: secondi relativi, latitudine, longitudine
- Prima posizione al login; poi un invio ogni 30 s
- Coordinate diverse → In movimento
- Invariate per almeno 180 s → Fermo
- Logout, rete interrotta o timeout di 90 s → Sconnesso

**Visuale:** CSV a sinistra e transizioni Fermo ↔ In movimento a destra, più stato Sconnesso.

**Riferimenti:** src/scenario.rs; src/models.rs; src/client/mod.rs; src/server/mod.rs

### 7. Comunicare con la flotta

**Messaggio centrale:** Tre flussi di testo, gestiti dalle due TUI.

- Client → server: comunicazione del veicolo
- Server → utente: messaggio diretto
- Server → utenti connessi: broadcast
- Conversazioni in memoria; nessuna consegna offline

**Visuale:** Tre righe con frecce: client → server, server → singolo, server → tutti.

**Riferimenti:** src/server/mod.rs; src/client/mod.rs; src/ui/server.rs; src/ui/client.rs

### 8. Dal percorso alle statistiche

**Messaggio centrale:** I risultati sono stime ricavate dai campioni, con i periodi mancanti separati.

- Giorno corrente (`G`), settimana corrente (`W`) e mese corrente (`N`)
- Tragitto ordinato e distanza geografica con Haversine
- Coordinate diverse: movimento; uguali: pausa
- Velocità media = distanza / tempo in movimento
- Nessun segmento attraverso disconnessioni o dati mancanti

**Visuale:** Esempio didattico A → B → B → C e quattro indicatori di risultato.

**Riferimenti:** src/analysis.rs; src/storage.rs; documents/Manuale_Progettista.md

### 9. Due interfacce interattive

**Messaggio centrale:** Tutte le operazioni principali sono accessibili da tastiera.

- Client: registrazione (`C`), login (`A`), CSV (`F`), avvio (`S`) e pausa (`P`)
- Client: stato, prossima posizione e conversazione (`M`)
- Server: flotta, selezione utente (`↑`/`↓`) e messaggi (`M` / `B`)
- Server: report temporali (`G`/`W`/`N`), vista percorso/intervalli (`V`), eventi e CPU
- Moduli validati, password mascherate e aiuto contestuale (`?`)

**Visuale:** Due colonne di funzioni reali: TUI client e TUI server; nessuno screenshot simulato.

**Riferimenti:** src/ui/client.rs; src/ui/server.rs; src/ui/mod.rs; documents/Manuale_Utente.md

### 10. Verifiche e portabilità

**Messaggio centrale:** Verifiche automatiche su due livelli e portabilità su due piattaforme.

- 17 test documentati: 13 di modulo/TUI + 4 integrati
- Autenticazione, più client, messaggi e persistenza
- Stati, timer, CSV, protocollo e analisi
- Formattazione (`cargo fmt`) e Clippy (`-D warnings`) senza errori
- Verificato su **macOS ARM64** e **Windows x86_64** (+ workflow CI Linux Ubuntu)

**Visuale:** Numero 17 in evidenza; aree dei test e piattaforme verificate (macOS e Windows).

**Riferimenti:** documents/Test_e_Benchmark.md; tests/system.rs; .github/workflows/rust.yml

### 11. Consumi e dimensioni misurati

**Messaggio centrale:** Misure reali del processo server su macOS e Windows.

- Server release: `2 530 096` byte (macOS ARM64) / `2 329 088` byte (Windows x86_64)
- Client release: `1 261 120` byte (macOS ARM64) / `1 017 856` byte (Windows x86_64)
- Log CPU ogni 120 s: tempo cumulativo e incremento
- Consumo misurato con 2 client connessi: circa `0,05%`–`0,21%` di un core
- Prova reale di sessione interattiva

**Visuale:** Riquadri per i byte dei binari e tabella delle finestre di campionamento CPU.

**Riferimenti:** documents/Test_e_Benchmark.md; documents/misure-cpu.jsonl; logs/server-cpu.jsonl; src/server/cpu.rs

### 12. Il percorso della dimostrazione

**Messaggio centrale:** Mostrare un flusso completo: accesso → tracciamento → messaggi → analisi.

- Avviare un server e due client con scenari diversi
- Registrarsi (`C`), accedere (`A`) e osservare gli stati (`S` / `P`)
- Inviare un messaggio diretto (`M`) e un broadcast (`B`)
- Aprire il report (`G`) e mostrare il log CPU (`4`)
- Limiti dichiarati: campionamento a 30 s, TCP senza TLS, connessione SQLite singola

**Visuale:** Quattro passaggi numerati con una nota per preparare in anticipo le pause.

**Riferimenti:** documents/Dimostrazione.md; documents/Manuale_Utente.md
