# GeoRuggine (G47) — Test, Benchmark e Misure Prestazionali

## 1. Strategia di Verifica e Organizzazione dei Test

La verifica del sistema **GeoRuggine** segue le convenzioni ufficiali di Rust ed è articolata su **17 test automatici** complessivi, suddivisi in due livelli complementari:

1. **13 Unit Test e Test TUI (`#[cfg(test)] mod tests` nei moduli di `src/`)**:
   Verificano in isolamento la logica di dominio, la validazione degli input, il parser del protocollo, la riproduzione degli scenari, la persistenza SQLite e il rendering delle interfacce Ratatui su backend virtuale (`TestBackend`).
2. **4 Integration Test (`tests/system.rs`)**:
   Verificano l'intero sistema client/server end-to-end attraverso socket TCP reali, database SQLite temporanei e avanzamento deterministico dell'orologio virtuale di Tokio (`tokio::time::pause` e `tokio::time::advance`).

### Comandi per l'esecuzione della suite di verifica
```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

---

## 2. Catalogo Dettagliato dei Test Adottati

### 2.1 Unit Test di Modulo (`src/`)

| Modulo | Nome del test | Obiettivo e casi verificati |
|---|---|---|
| `models` | `coordinates_and_distance` | Rifiuto di coordinate `NaN`, `Infinity` o fuori da `[-90, 90]` / `[-180, 180]`; verifica della distanza di Haversine ($1^\circ$ all'equatore $\approx 111\,195{,}08\text{ m}$) e distanza nulla su punti coincidenti. |
| `models` | `stop_requires_exactly_three_minutes_and_movement_resets_timer` | Verifica con tempo virtuale che `MovementTracker` rimanga `Moving` a `179 s` di coordinate invariate, passi a `Stopped` esattamente a `180 s`, e che un movimento intermedio a `100 s` azzeri il timer di immobilità. |
| `protocol` | `fragmented_coalesced_and_cancelled_reads` | Verifica che `JsonReader` ricostruisca correttamente frame JSON spezzati su più letture TCP, separi più frame ricevuti nello stesso buffer e non perda byte parziali se interrotto da un timeout (`tokio::select!`). |
| `protocol` | `rejects_oversized_and_truncated_frames` | Rifiuto immediato di messaggi superiori a `16 KiB` (`MAX_FRAME_BYTES`) e segnalazione di `UnexpectedEof` su JSON troncati alla chiusura del socket. |
| `scenario` | `validates_order_coordinates_and_empty_file` | Rifiuto di file CSV vuoti, con prima riga diversa da `0 s`, con tempi non strettamente crescenti o coordinate non valide; verifica del campionamento `position_at`. |
| `scenario` | `pause_resume_and_finish_keep_position` | Verifica che `Player::pause` congeli il tempo trascorso e la coordinata corrente durante una pausa di 600 s e che `toggle_pause` riprenda dal punto esatto fino al termine del percorso. |
| `storage` | `registration_hashes_password_and_rejects_duplicates` | Verifica che `Store::register` salvi un hash in formato `$argon2id$...` (mai la password in chiaro), che `authenticate` accetti solo la password corretta e che una doppia registrazione dello stesso username venga respinta. |
| `analysis` | `known_route_pause_and_clipped_boundaries` | Verifica su percorso noto `[0s, 30s, 60s, 90s]` ritagliato alla finestra `[15s, 75s)`: controllo di `movement_seconds = 30 s`, `pause_seconds = 30 s`, `unknown_seconds = 0 s`, distanza dimezzata sui bordi e velocità media in movimento. |
| `analysis` | `no_bridges_across_sessions_missing_samples_or_long_gaps` | Verifica che non vengano mai creati segmenti tra campioni di sessioni diverse (`session_id` distinti), con numeri di sequenza non consecutivi o separati da più di `90 s`. |
| `analysis` | `empty_and_single_sample_are_unknown_not_stationary` | Verifica che l'assenza di campioni (o un singolo campione isolato) venga classificata come `unknown_seconds` (tempo senza dati) e non come pausa. |
| `ui` | `password_is_masked_and_unicode_backspace_is_safe` | Verifica con `TestBackend` che il campo password mostri solo `*` nel buffer del terminale e che `Backspace` su caratteri UTF-8 multi-byte (`è`) non generi panic. |
| `ui::client` | `login_vehicle_and_messages_render_on_small_terminals` | Rendering completo delle viste del client sia alle dimensioni standard (`100×30`, `60×18`) sia sotto la soglia minima (`20×5`). |
| `ui::server` | `all_tabs_render_at_supported_and_small_sizes` | Rendering di tutte le 4 schede del server (`Flotta`, `Messaggi`, `Analisi`, `Eventi`) a `100×30`, `60×18` e `20×5`. |

---

### 2.2 Integration Test End-to-End (`tests/system.rs`)

1. **`multiple_clients_authentication_messaging_and_disconnect`**:
   - Avvia un `RunningServer` reale e collega tre client TCP (`alice`, `bob`, `outsider`).
   - Verifica il rifiuto di comandi prima del login, il rifiuto di doppia registrazione, password errata e **doppia sessione contemporanea** sullo stesso account.
   - Verifica l'invio di posizioni con transizione `Stopped` $\rightarrow$ `Moving`, il rifiuto di sequenze duplicate (`sequence: 1` ripetuta) e di coordinate fuori range (`latitude: 91.0`).
   - Verifica i **tre flussi di messaggistica**: messaggio `alice` $\rightarrow$ `server`, messaggio diretto `server` $\rightarrow$ `alice` (non ricevuto da `bob`) e messaggio **broadcast** `server` $\rightarrow$ `alice` e `bob` (escludendo `outsider` non autenticato).
   - Verifica il logout, la riautenticazione e la **persistenza su disco**: dopo lo shutdown e la riapertura del file SQLite, gli utenti risultano `Sconnesso` ma conservano l'ultima coordinata registrata.

2. **`stored_report_preserves_pauses_and_session_boundaries_after_restart`**:
   - Registra una prima sessione con movimento e pausa, la chiude, apre una seconda sessione a coordinate lontane, riavvia lo `Store` su file e verifica che `store.report(...)` calcoli esattamente `movement_seconds = 60 s`, `pause_seconds = 30 s`, `unknown_seconds = 60 s` senza collegare le due sessioni.

3. **`real_client_sends_every_thirty_seconds_even_when_paused_and_cpu_logs_at_120`**:
   - Collega un `RunningClient` reale a un `RunningServer` reale con uno scenario CSV.
   - Verifica l'invio immediato al login (`Stopped`), l'invio a `30 s` (`Moving`), mette in pausa il simulatore (`ClientAction::Pause`) e fa avanzare l'orologio di `6 × 30 s = 180 s`, verificando che:
     - il client continui a inviare puntualmente un campione ogni 30 secondi anche in pausa;
     - il server mantenga `Moving` per i primi 5 intervalli (150 s) e passi a `Stopped` esattamente al sesto intervallo (**180 s**);
     - il file `cpu.jsonl` contenga il record di log CPU generato a **120 s** con `connected_clients == 1`.

4. **`authenticated_but_silent_client_expires_after_ninety_seconds`**:
   - Autentica un client che invia una sola posizione e poi smette di trasmettere: verifica che a `89 s` risulti ancora connesso e che superati i **90 s** (`DISCONNECT_AFTER`) venga disconnesso automaticamente dal server.

---

## 3. Portabilità Multipiattaforma e Dimensione degli Eseguibili

La specifica di progetto richiede che l'applicazione sia eseguibile su **almeno due piattaforme** e che venga documentata la dimensione degli eseguibili prodotti.
Il progetto è stato compilato, testato e misurato su **due piattaforme distinte**: **macOS (ARM64)** e **Windows (x86_64)**, oltre a disporre di un workflow GitHub Actions (`.github/workflows/rust.yml`) configurato per **macOS** e **Linux (Ubuntu)**.

### 3.1 Ambienti di verifica

| Piattaforma | Sistema Operativo e Architettura | Toolchain Rust | Stato |
|---|---|---|---|
| **Piattaforma 1 — macOS** | macOS 14.4 (build 23E214), ARM64 (Apple Silicon) | `rustc 1.93.1` / `cargo 1.93.1` | Build release, 17 test automatici e prova interattiva completati |
| **Piattaforma 2 — Windows** | Windows 11 (NT 10.0.26300), x86_64 | `rustc 1.94.0` / `cargo 1.94.0` | Build release, test automatici e prova interattiva completati |
| **CI — Linux / macOS** | Ubuntu latest / macOS latest | `stable` (`rustfmt`, `clippy`) | Workflow CI predisposto in `.github/workflows/rust.yml` |

### 3.2 Dimensioni degli eseguibili (`--release`)

I binari sono compilati con `cargo build --locked --release --bins` usando il profilo ottimizzato (`opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`). Il binario `server` include internamente l'intero motore **SQLite** compilato da sorgente C (`bundled`), evitando qualsiasi dipendenza esterna sul sistema ospite.

| Eseguibile | macOS ARM64 (`server` / `client`) | Windows x86_64 (`server.exe` / `client.exe`) |
|---|---:|---:|
| **Server** | `2 530 096` byte ($\approx 2{,}53\text{ MB}$) | `2 329 088` byte ($\approx 2{,}33\text{ MB}$) |
| **Client** | `1 261 120` byte ($\approx 1{,}26\text{ MB}$) | `1 017 856` byte ($\approx 1{,}02\text{ MB}$) |

---

## 4. Benchmark e Misure del Tempo CPU del Server

Il server registra automaticamente ogni **120 secondi** il tempo di CPU effettivo consumato dal processo (user + system time di tutti i thread, inclusi runtime Tokio, SQLite, Argon2id e rendering TUI Ratatui).

### 4.1 Sessione di misura su macOS ARM64 (`documents/misure-cpu.jsonl`)
Prova interattiva eseguita con 1 server e 2 client (`milano.csv` e `fermo.csv`), comprendente registrazione, login, telemetria ogni 30 s, messaggi diretti, broadcast e calcolo dei report:

| Ora UTC | Intervallo reale (`wall_seconds`) | CPU nell'intervallo (`cpu_interval_seconds`) | CPU cumulativa (`cpu_total_seconds`) | % equivalente di 1 core (`cpu_percent_one_core`) | Client connessi |
|---|---:|---:|---:|---:|---:|
| `14:53:03` | `120,0095 s` | `0,068151 s` | `0,068151 s` | **`0,0568 %`** | `0` |
| `14:55:03` | `119,9999 s` | `0,150222 s` | `0,218373 s` | **`0,1252 %`** | `2` |
| `14:57:03` | `120,0000 s` | `0,054623 s` | `0,272996 s` | **`0,0455 %`** | `2` |
| `14:59:03` | `120,0005 s` | `0,065832 s` | `0,338828 s` | **`0,0549 %`** | `2` |

### 4.2 Sessione di misura su Windows x86_64 (`logs/server-cpu.jsonl`)
Prova eseguita su Windows 11 con passaggio da server inattivo (`0` client) a sessione attiva con `2` client autenticati:

| Ora UTC | Intervallo reale (`wall_seconds`) | CPU nell'intervallo (`cpu_interval_seconds`) | CPU cumulativa (`cpu_total_seconds`) | % equivalente di 1 core (`cpu_percent_one_core`) | Client connessi |
|---|---:|---:|---:|---:|---:|
| `19:30:01` | `120,0054 s` | `0,078125 s` | `0,078125 s` | **`0,0651 %`** | `0` |
| `19:32:01` | `120,0090 s` | `0,031250 s` | `0,109375 s` | **`0,0260 %`** | `0` |
| `19:34:01` | `119,9881 s` | `0,250000 s` | `0,359375 s` | **`0,2084 %`** | `2` |

**Esempio dei record JSONL generati dal server:**
```json
{"timestamp":"2026-10-14T14:55:03.191954+00:00","process_id":46602,"wall_seconds":119.999886084,"cpu_total_seconds":0.218373,"cpu_interval_seconds":0.150222,"cpu_percent_one_core":0.12518511883823333,"connected_clients":2}
{"timestamp":"2026-10-14T19:34:01.946004500+00:00","process_id":11956,"wall_seconds":119.9881392,"cpu_total_seconds":0.359375,"cpu_interval_seconds":0.25,"cpu_percent_one_core":0.2083539270354815,"connected_clients":2}
```

### 4.3 Analisi dei risultati prestazionali
- **Precisione del timer a 120 secondi**: su entrambe le piattaforme, `wall_seconds` si mantiene entro pochi millisecondi da `120,000 s`, confermando la correttezza dello scheduler asincrono.
- **Impatto CPU trascurabile**: a regime (telemetria a 30 s e aggiornamento della TUI solo su variazione di stato o input), il server utilizza meno dello **0,06% di un singolo core**; nelle finestre che includono l'hashing **Argon2id** durante registrazioni/login di due client, il consumo rimane comunque contenuto tra **0,12% e 0,21% di un core**.

