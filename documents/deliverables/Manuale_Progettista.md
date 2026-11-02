# GeoRuggine (G47) — Manuale del Progettista

## 1. Obiettivi di Progetto e Requisiti

Il sistema **GeoRuggine** realizza l'infrastruttura distribuita client/server in Rust per il monitoraggio geografico simulato e la comunicazione con una flotta di veicoli.

I vincoli temporali e funzionali imposti dalla specifica sono centralizzati nel modulo [`models`](../src/models.rs):

| Costante | Valore | Significato architetturale |
|---|---|---|
| `POSITION_INTERVAL` | `30 s` | Periodo di invio delle coordinate dal client al server |
| `STOP_AFTER` | `180 s` | Durata minima di coordinate invariate per la transizione da `In movimento` $\rightarrow$ `Fermo` |
| `CPU_INTERVAL` | `120 s` | Periodo di campionamento e scrittura su file del tempo CPU del server |
| `DISCONNECT_AFTER` | `90 s` | Soglia progettuale di inattività oltre la quale una sessione viene chiusa per timeout |

---

## 2. Architettura Complessiva e Modularizzazione

Il progetto è strutturato in un unico package Cargo (`edition = "2024"`) contenente una libreria condivisa (`src/lib.rs`) e due target eseguibili (`src/bin/server.rs` e `src/bin/client.rs`). Questa organizzazione consente di condividere i tipi di dominio, il parser del protocollo e i componenti dell'interfaccia terminale senza duplicazione di codice.

```
georuggine/
├── src/
│   ├── lib.rs          # Esportazione dei moduli e tipo Result condiviso
│   ├── models.rs       # Dominio: Coordinates, VehicleStatus, MovementTracker, validazione
│   ├── protocol.rs     # Messaggi JSON (Request, Reply, ServerMessage) e framing TCP (JsonReader)
│   ├── scenario.rs     # Parser CSV (Scenario) e riproduttore temporizzato con pausa (Player)
│   ├── storage.rs      # Persistenza SQLite (Store) e autenticazione Argon2id
│   ├── analysis.rs     # Motore di calcolo di distanze, durate, velocità media e ritaglio temporale
│   ├── server/
│   │   ├── mod.rs      # Event loop centrale del server, gestione peer/sessioni e broadcast
│   │   └── cpu.rs      # Campionamento periodico del tempo di CPU del processo (CpuLogger)
│   ├── client/
│   │   └── mod.rs      # Event loop del client, timer telemetria a 30 s e gestione richieste pendenti
│   ├── ui/
│   │   ├── mod.rs      # Gestione terminale Crossterm, componenti comuni Ratatui e Form validati
│   │   ├── server.rs   # TUI operatore (Flotta, Messaggi, Analisi, Eventi/CPU)
│   │   └── client.rs   # TUI veicolo (Accesso/Simulazione, Messaggi)
│   └── bin/
│       ├── server.rs   # Entrypoint CLI del server
│       └── client.rs   # Entrypoint CLI del client
└── tests/
    └── system.rs       # Suite di test d'integrazione end-to-end
```

---

## 3. Modello di Concorrenza e Comunicazione Interna

Sia il server sia il client utilizzano il runtime asincrono **Tokio** configurato con due worker thread (`#[tokio::main(worker_threads = 2)]`).

### 3.1 Separazione tra logica di stato, rete e TUI (Pattern Actor)
Per evitare contese su strutture dati condivise (`Arc<Mutex<...>>`) tra i task di rete e il thread di rendering grafico, lo stato applicativo è posseduto in modo esclusivo da un singolo task attore (`Server::run` nel server, `Client::run` nel client) che orchestra gli eventi tramite `tokio::select!`:

1. **Comandi dalla TUI al motore (`tokio::sync::mpsc`)**: l'interfaccia utente invia azioni discrete (`ServerCommand` o `ClientAction`) su un canale `mpsc` a capacità limitata.
2. **Pubblicazione dello stato verso la TUI (`tokio::sync::watch`)**: ad ogni transizione significativa, l'attore pubblica uno snapshot immutabile (`ServerSnapshot` o `ClientSnapshot`) su un canale `watch`. La TUI si risveglia su `updates.changed().await` e ridisegna il frame senza mai bloccare l'elaborazione dei pacchetti di rete.
3. **Risposte asincrone puntuali (`tokio::sync::oneshot`)**: quando l'operatore richiede l'analisi storica di un veicolo, il comando `ServerCommand::Analyze` trasporta un `oneshot::Sender` sul quale un task dedicato consegna il `Report` calcolato senza fermare l'event loop principale del server.
4. **Lettura dell'input da tastiera**: un thread dedicato (`TerminalSession` in `src/ui/mod.rs`) esegue il polling degli eventi Crossterm ogni 100 ms e li inoltra alla TUI tramite canale `mpsc`, garantendo l'uscita pulita e il ripristino del terminale anche in caso di `panic!`.

### 3.2 Isolamento delle operazioni bloccanti (`spawn_blocking`)
Le operazioni CPU-bound o di I/O sincrono su disco non vengono mai eseguite direttamente sui worker asincroni di Tokio:
- **Hashing e verifica password con Argon2id**: delegati a `tokio::task::spawn_blocking`, con un limite massimo di `MAX_AUTH_TASKS = 4` autenticazioni concorrenti per proteggere il server da picchi di utilizzo CPU o dimemoria.
- **Query SQLite**: eseguite tramite `Store::run` all'interno di `spawn_blocking`.
- **Calcolo matematico dei report (`Report::calculate`)**: nella funzione `Store::report`, i campioni vengono prima estratti da SQLite, lo statement e il lock sul database vengono rilasciati immediatamente, e il calcolo geometrico dei segmenti viene eseguito in un `spawn_blocking` separato.

---

## 4. Protocollo di Rete e Framing TCP

La comunicazione avviene su socket **TCP** (`TCP_NODELAY` attivo) utilizzando il formato **NDJSON** (*Newline-Delimited JSON*): ogni frame è un oggetto JSON UTF-8 terminato da `\n`, con dimensione massima fissata a **16 KiB** (`MAX_FRAME_BYTES`).

### 4.1 Struttura dei messaggi (`src/protocol.rs`)
- **Richieste Client $\rightarrow$ Server (`Request`)**:
  Ogni richiesta contiene un identificatore progressivo `id: u64` e un comando tipizzato `ClientCommand`:
  ```json
  {"id":1,"command":{"type":"register","username":"veicolo1","password":"password123"}}
  {"id":2,"command":{"type":"login","username":"veicolo1","password":"password123"}}
  {"id":3,"command":{"type":"position","sequence":1,"position":{"latitude":45.4642,"longitude":9.19}}}
  {"id":4,"command":{"type":"message","text":"In coda"}}
  {"id":5,"command":{"type":"logout"}}
  ```
- **Messaggi Server $\rightarrow$ Client (`ServerMessage`)**:
  Il server può inviare sulla stessa connessione TCP sia risposte correlate all'`id` della richiesta (`Response { id, result: Reply }`), sia messaggi asincroni spontanei (`Chat` per messaggi diretti/broadcast e `Notice` per avvisi di sistema).

### 4.2 Lettura cancel-safe (`JsonReader`)
Poiché TCP è un protocollo orientato al flusso di byte (stream), una singola lettura dal socket può restituire metà messaggio JSON oppure due messaggi concatenati. Inoltre, in Rust l'uso di `tokio::select!` può cancellare la future di lettura a metà esecuzione.
La struct `JsonReader<R>` risolve entrambi i problemi mantenendo un buffer interno `partial: Vec<u8>` di proprietà del lettore: i byte letti da `BufReader::fill_buf` vengono copiati in `partial` e consumati solo fino al carattere `\n`. Se `receive()` viene interrotta da un altro ramo di `select!`, i byte parziali già estratti dal socket non vanno persi e vengono completati alla chiamata successiva.

---

## 5. Persistenza dei Dati e Sicurezza

Il modulo `storage` gestisce un database **SQLite** in modalità **WAL** (*Write-Ahead Logging*) con vincoli di integrità referenziale attivi (`PRAGMA foreign_keys = ON`) e `busy_timeout` di 5 secondi.

### 5.1 Schema relazionale
1. **`users`**:
   - `id INTEGER PRIMARY KEY`
   - `username TEXT NOT NULL UNIQUE`
   - `password_hash TEXT NOT NULL` (formato PHC `$argon2id$...` con salt crittografico casuale generato tramite `OsRng`).
2. **`sessions`**:
   - `id INTEGER PRIMARY KEY`
   - `user_id INTEGER NOT NULL REFERENCES users(id)`
   - `started_at INTEGER NOT NULL` (timestamp UTC in millisecondi)
   - `ended_at INTEGER` (`NULL` finché la sessione è attiva; all'avvio del server eventuali sessioni rimaste aperte da un arresto anomalo precedente vengono chiuse automaticamente).
3. **`positions`**:
   - `id INTEGER PRIMARY KEY`
   - `user_id INTEGER NOT NULL REFERENCES users(id)`
   - `session_id INTEGER NOT NULL REFERENCES sessions(id)`
   - `sequence INTEGER NOT NULL`
   - `at INTEGER NOT NULL` (timestamp UTC in millisecondi assegnato dal server)
   - `latitude REAL NOT NULL`, `longitude REAL NOT NULL`
   - Vincolo `UNIQUE(session_id, sequence)` per impedire il salvataggio di campioni duplicati o fuori ordine.
   - Indice composito `positions_user_time ON positions(user_id, at)` per rendere efficienti le query su intervalli temporali e il recupero dell'ultima posizione nota per ciascun utente.

### 5.2 Proprietà di sicurezza
- **Password**: mai memorizzate né trasmesse nei log in chiaro; protette a riposo con **Argon2id**.
- **Prevenzione SQL Injection**: tutte le query utilizzano esclusivamente parametri preparati (`params![...]`).
- **Binding della sessione**: il comando `Position` non accetta un `user_id` dal client; il server associa sempre il campione all'utente autenticato sulla connessione TCP corrente.
- **Conferma dopo persistenza**: il server invia `Reply::PositionStored` al client solo dopo il completamento dell'`INSERT` su SQLite.

---

## 6. Gestione del Tempo, Simulazione e Macchina a Stati

### 6.1 Distinzione tra orologio monotono e orologio di calendario
Il progetto separa rigorosamente due concetti temporali:
- **Scadenze operative e soglie di stato (`tokio::time::Instant`)**: l'invio ogni 30 s, la soglia di arresto a 180 s, il timeout di disconnessione a 90 s e l'intervallo CPU a 120 s usano un orologio **monotono**, immune a variazioni dell'ora di sistema (es. sincronizzazioni NTP o cambio ora legale) e testabile deterministicamente tramite il tempo virtuale di Tokio (`tokio::time::pause()`).
- **Storico persistito (`chrono::DateTime<Utc>`)**: ogni campione salvato nel database riceve il timestamp UTC del server al momento della ricezione; la TUI converte poi gli orari nel fuso locale dell'operatore (`chrono::Local`).

### 6.2 Macchina a stati del veicolo (`MovementTracker`)
Lo stato di ciascun veicolo è calcolato **dal server**, garantendo regole uniformi per tutta la flotta:
- **'`Sconnesso`'**: stato iniziale prima del login, dopo un `Logout` esplicito, alla chiusura del socket TCP, oppure se non vengono ricevute posizioni valide per **90 secondi** (`DISCONNECT_AFTER`).
- **`Fermo`**: assegnato alla ricezione del primo campione valido dopo il login.
- **`In movimento`**: assegnato immediatamente non appena il server riceve un campione con coordinate diverse dal precedente (`position != self.position`). Ad ogni cambio di coordinate, il riferimento monotono `last_change` viene aggiornato a `now`.
- **Ritorno a `Fermo`**: avviene quando il server riceve un campione con coordinate identiche a quelle precedenti e `now.duration_since(self.last_change) >= 180 s` (`STOP_AFTER`). L'assenza di campioni non viene mai confusa con un veicolo fermo (porta invece a `Sconnesso` dopo 90 s).

---

## 7. Algoritmo di Analisi dei Percorsi (`src/analysis.rs`)

L'operatore può richiedere l'analisi per tre finestre predefinite calcolate nel fuso locale del server: **giorno corrente** (`G`), **settimana corrente da lunedì** (`W`) e **mese corrente** (`N`), tutte definite sull'intervallo `[inizio_periodo, istante_richiesta)`.

### 7.1 Ricostruzione dei segmenti e ritaglio ai confini
Per non perdere i tratti a cavallo dell'inizio dell'intervallo, `Store::report` interroga il database estendendo la finestra di ricerca di un margine pari a `90 s` (`DISCONNECT_AFTER`).
`Report::calculate` esamina tutte le coppie di campioni adiacenti `(a, b)` tramite `samples.windows(2)`. Una coppia forma un **segmento valido** solo se soddisfa contemporaneamente quattro condizioni:
1. Appartiene alla **stessa sessione** (`a.session_id == b.session_id`);
2. Ha **numeri di sequenza consecutivi** (`a.sequence + 1 == b.sequence`);
3. Ha timestamps strettamente crescenti (`total_ms > 0`);
4. L'intervallo tra i due campioni non supera **90 secondi** (`total_ms <= 90_000`).

In questo modo due sessioni distinte o un periodo di disconnessione non vengono mai collegati artificialmente da una linea retta.

Se un segmento valido attraversa il confine dell'intervallo richiesto `[range.start, range.end)`, viene ritagliato linearmente calcolando le frazioni `fraction_start` e `fraction_end` e interpolando le coordinate agli estremi (`Coordinates::interpolate`, con gestione corretta dell'antimeridiano $\pm 180^\circ$).

### 7.2 Calcolo di distanze, durate e velocità media
- **Distanza geografica**: calcolata tramite la **formula di Haversine** su sfera di raggio terrestre medio $R = 6\,371\,008{,}8\text{ m}$ (`Coordinates::distance_m`).
- **Classificazione del segmento**:
  - Se `a.position != b.position`, la durata del segmento (eventualmente ritagliata) incrementa `movement_seconds` e la distanza incrementa `distance_m`.
  - Se `a.position == b.position`, la durata incrementa `pause_seconds`.
- **Tempo senza dati (`unknown_seconds`)**: differenza tra l'ampiezza totale della finestra richiesta e la somma `movement_seconds + pause_seconds`.
- **Velocità media in movimento**:
  $$\text{Velocità media (km/h)} = \frac{\text{distance\_m}}{\text{movement\_seconds}} \times 3{,}6$$
  È definita esclusivamente quando `movement_seconds > 0` (altrimenti viene mostrata come *non applicabile*).

> **Nota progettuale (Stato operativo vs Statistiche storiche)**: lo stato in tempo reale attende 180 secondi di coordinate invariate prima di passare da `In movimento` a `Fermo` (come richiesto dalla specifica), mentre il report storico contabilizza puntualmente come pausa ogni singolo intervallo di 30 secondi a coordinate costanti osservato nei campioni.

---

## 8. Monitoraggio delle Prestazioni e Scelte di Compilazione

### 8.1 Log del tempo CPU (`src/server/cpu.rs`)
Ogni **120 secondi** (`CPU_INTERVAL`), `CpuLogger` interroga il tempo di CPU effettivamente consumato dall'intero processo server (user + kernel time di tutti i thread) tramite il crate `cpu-time` (`ProcessTime`) e aggiunge una riga JSON con `flush` immediato nel file `logs/server-cpu.jsonl`:
- `wall_seconds`: tempo reale trascorso dall'ultima rilevazione ($\approx 120\text{ s}$);
- `cpu_total_seconds`: tempo di CPU cumulativo dall'avvio del server;
- `cpu_interval_seconds`: tempo di CPU consumato negli ultimi 120 s;
- `cpu_percent_one_core`: rapporto `cpu_interval_seconds / wall_seconds * 100.0`;
- `connected_clients`: numero di client autenticati al momento del campione.

### 8.2 Ottimizzazione della dimensione dei binari (`Cargo.toml`)
Per contenere la dimensione degli eseguibili richiesta dalla traccia, il profilo `[profile.release]` adotta:
- `opt-level = "s"`: ottimizzazione per la dimensione del codice macchina;
- `lto = "thin"`: *Link-Time Optimization* tra tutti i crate per eliminare codice inutilizzato;
- `codegen-units = 1`: massimizza l'efficacia dell'ottimizzazione inter-procedurale;
- `strip = true`: rimozione automatica dei simboli di debug dai binari finali.

---

## 9. Valutazione Critica e Limiti Noti

1. **Risoluzione di campionamento a 30 secondi**: poiché i veicoli inviano un campione ogni 30 s, eventuali spostamenti iniziati e conclusi con ritorno allo stesso punto nell'arco di 30 s non sono osservabili dal server; le distanze sono approssimate lungo l'arco di cerchio massimo tra campioni successivi.
2. **Connessione SQLite singola**: l'accesso al database è serializzato tramite `Mutex<Connection>` in `spawn_blocking`. Tale scelta elimina la complessità di un pool di connessioni ed è ampiamente sufficiente per decine di veicoli con invii ogni 30 s.
3. **Trasporto TCP non cifrato e messaggi in memoria**: il protocollo utilizza TCP diretto senza TLS (adatto a reti locali o didattiche fidate), mentre le password nel database sono protette con Argon2id. I messaggi di chat sono mantenuti in memoria RAM (ultime 300 righe) senza coda di consegna offline.

