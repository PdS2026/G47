# Presentazione Ufficiale e Copione Orale — GeoRuggine (Gruppo G47)

- **Durata complessiva**: ~12 minuti (4 relatori × ~3 minuti ciascuno)
- **Struttura**: 13 slide totali (1 frontespizio + 3 slide a testa)
- **Riferimenti**: `Manuale_Progettista.tex`, `Manuale_Utente.tex`, `Test_e_Benchmark.tex`

---

## Ripartizione dei Ruoli (3 minuti a testa)

| Relatore | Slide | Argomenti Trattati | Tempo |
|---|---|---|---|
| **1. Nello Antonio Valentino** | Slide 1 – 4 | Introduzione, Requisiti e Costanti di sistema, Architettura Cargo Single-Package, Concorrenza Tokio (Pattern Actor, canali `mpsc`/`watch`/`oneshot`, `spawn_blocking`) | `00:00 – 03:00` |
| **2. Riccardo Ranazzi** | Slide 5 – 7 | Protocollo TCP e formato NDJSON (`Request`/`ServerMessage`), Lettura asincrona *cancel-safe* (`JsonReader`), Persistenza SQLite (`WAL`, schema 3 tabelle, indice) e Sicurezza (`Argon2id`) | `03:00 – 06:00` |
| **3. Matilde Zoccolillo** | Slide 8 – 10 | Orologio monotono vs calendario, Macchina a stati (`MovementTracker` e soglia 180 s), Simulazione CSV (`Scenario`, `Player` e Pausa `P`), Algoritmo di Analisi (4 condizioni, ritaglio bordi, Haversine) | `06:00 – 09:00` |
| **4. Alessio Schiavone** | Slide 11 – 13 | Gestione Terminale e Interfacce TUI (Client e Server), Monitoraggio CPU a 120 s e Ottimizzazione binari (`release`), Suite di 17 Test con tempo virtuale e Chiusura | `09:00 – 12:00` |

---

# PARTE 1 — Relatore 1: Nello Antonio Valentino (00:00 – 03:00)

---

### SLIDE 1 — Titolo
**Contenuto visivo sulla slide:**
- Logo Politecnico di Torino
- **Titolo**: GeoRuggine — Gruppo G47
- **Sottotitolo**: Sistema distribuito Client/Server in Rust per la geolocalizzazione e la comunicazione con una flotta di veicoli
- **Membri del gruppo**: Nello Antonio Valentino, Riccardo Ranazzi, Matilde Zoccolillo, Alessio Schiavone

### SLIDE 2 — Obiettivi e Parametri di Sistema
**Contenuto visivo sulla slide:**
- **Funzionalità principali**:
  - Gestione multi-utente con registrazione, login e **sessione singola attiva** per account
  - Telemetria periodica da file `.csv` e calcolo automatico dello stato (`Sconnesso`, `Fermo`, `In movimento`)
  - Messaggistica bidirezionale (**diretta** e **broadcast**) e Analisi storica (**Giorno**, **Settimana**, **Mese** o **Intervallo di date personalizzato**)
- **Tabella Costanti (`src/models.rs` e `src/protocol.rs`)**:
  - `POSITION_INTERVAL = 30 s` (Invio coordinate client $\rightarrow$ server)
  - `STOP_AFTER = 180 s` (Soglia coordinate costanti per passare da `In movimento` a `Fermo`)
  - `DISCONNECT_AFTER = 90 s` (Timeout di inattività del client)
  - `CPU_INTERVAL = 120 s` (Scrittura su file del consumo di tempo CPU del server)
  - `MAX_FRAME_BYTES = 16 KiB` / `MAX_MESSAGE_CHARS = 1000`

### SLIDE 3 — Architettura e Struttura del Progetto
**Contenuto visivo sulla slide:**
- **Single-Package Multi-Target (`Cargo.toml`, `edition = "2024"`, `rust-version = "1.88"`)**:
  - **1 Library Crate (`src/lib.rs`)**: contiene tutta la logica condivisa (`models`, `protocol`, `scenario`, `storage`, `analysis`, `server`, `client`, `ui`)
  - **2 Binary Crate (`src/bin/server.rs`, `src/bin/client.rs`)**: entrypoint CLI leggeri
- **3 Vantaggi progettuali**:
  1. **Zero duplicazione**: client e server usano esattamente gli stessi tipi e le stesse validazioni
  2. **Testabilità end-to-end**: `tests/system.rs` istanzia server e client reali nello stesso processo
  3. **Incapsulamento**: stato grafico delle TUI privato e testato internamente

### SLIDE 4 — Modello di Concorrenza: Tokio e Pattern Actor
**Contenuto visivo sulla slide:**
- **Runtime Tokio a 2 Worker Thread** (`#[tokio::main(worker_threads = 2)]`): task asincroni leggeri invece di un thread OS per ogni connessione
- **Pattern Actor (Nessun `Arc<Mutex<...>>` tra rete e TUI)**:
  - Un'unica istanza `Server` (o `Client`) possiede lo stato in modo esclusivo dentro un ciclo `tokio::select!`
- **3 Canali Asincroni**:
  - `mpsc`: comandi utente TUI $\rightarrow$ Attore (`try_send`) ed eventi TCP $\leftrightarrow$ Attore
  - `watch`: pubblicazione dell'ultimo snapshot di stato Attore $\rightarrow$ TUI (sovrascrive stati intermedi, zero lag grafico)
  - `oneshot`: consegna asincrona del `Report` di analisi
- **Operazioni bloccanti in `spawn_blocking`**: hashing **Argon2id** (max 4 concorrenti), query **SQLite** e calcolo matematico dei **Report**

---

### 🎬 COPIONE RELATORE 1 (Nello)

> **[00:00 – 00:45 | SLIDE 1 e SLIDE 2]**
> *(Sguardo rivolto al professore, tono chiaro e sicuro. Passa subito dopo il saluto alla Slide 2).*
>
> «Buongiorno Professore. Noi siamo il gruppo G47 e oggi le presentiamo **GeoRuggine**, l'applicazione client/server in Rust che abbiamo progettato per gestire la geolocalizzazione simulata e la comunicazione con una flotta di veicoli.
>
> **[Indica la tabella sulla Slide 2]**
> Tutta la nostra progettazione ruota attorno ai vincoli funzionali e temporali stabiliti dalla specifica, che abbiamo centralizzato nei moduli `models` e `protocol`:
> - ogni veicolo si registra, effettua il login con garanzia di **una sola sessione attiva per utente** e trasmette la propria posizione ogni **30 secondi** (`POSITION_INTERVAL`);
> - il server aggiorna in tempo reale lo stato di ogni veicolo tra `Sconnesso`, `Fermo` e `In movimento`, passando a `Fermo` solo quando la posizione non cambia per almeno **180 secondi** (`STOP_AFTER`);
> - se invece un client non trasmette per oltre **90 secondi** (`DISCONNECT_AFTER`), la sessione viene chiusa per timeout;
> - infine, ogni **120 secondi** (`CPU_INTERVAL`), il server registra su file il proprio consumo di tempo CPU.»

> **[00:45 – 01:40 | SLIDE 3]**
> **[Cambia alla Slide 3]**
>
> «Dal punto di vista strutturale, abbiamo organizzato il progetto in un **unico package Cargo** con Rust Edition 2024 che espone tre target:
> 1. una **libreria condivisa** (`src/lib.rs`), che racchiude gli otto moduli principali del sistema: modello di dominio, protocollo di rete, simulatore CSV, persistenza SQLite, motore di analisi, logica di server e client e interfacce TUI;
> 2. due **eseguibili leggeri** (`src/bin/server.rs` e `src/bin/client.rs`), che si occupano solo di leggere gli argomenti da riga di comando e avviare il runtime.
>
> Questa scelta ci ha dato tre vantaggi concreti: **nessuna duplicazione di codice** — perché client e server importano esattamente le stesse strutture dati e le stesse regole di validazione —, **incapsulamento** dei moduli grafici e soprattutto **testabilità**, perché nei test d'integrazione possiamo avviare un server e più client reali dentro lo stesso processo.»

> **[01:40 – 03:00 | SLIDE 4]**
> **[Cambia alla Slide 4]**
>
> «Per quanto riguarda la concorrenza, sia il server sia il client usano il runtime asincrono **Tokio** configurato con **due worker thread**. Invece di dedicare un thread del sistema operativo a ogni socket TCP, gestiamo tutte le connessioni e i timer come task asincroni leggeri.
>
> Un aspetto a cui abbiamo prestato particolare attenzione è la sincronizzazione tra la rete e l'interfaccia grafica TUI. Se avessimo condiviso lo stato globale dentro un `Arc<Mutex>`, una query sul database o un'operazione di rete avrebbe bloccato il disegno del terminale.
> Abbiamo quindi adottato il **pattern Actor**: sia nel server sia nel client c'è un'unica struct centrale che possiede in modo esclusivo lo stato applicativo e processa gli eventi in sequenza dentro un ciclo `tokio::select!`, **senza bisogno di mutex**.
>
> **[Indica lo schema dei canali sulla Slide 4]**
> La comunicazione interna avviene solo tramite tre tipi di canali Tokio, scelti in base al flusso dei dati:
> - usiamo code **`mpsc`** a capacità limitata per inviare i comandi dalla TUI all'attore e per collegare i task dei socket TCP; se un client lento non legge dal socket e riempie la sua coda da 64 messaggi, il server chiude solo quella connessione senza rallentare il resto della flotta;
> - usiamo un canale **`watch`** per inviare lo stato aggiornato dall'attore alla TUI: il canale `watch` conserva solo **l'ultima versione** dello stato sovrascrivendo quelle intermedie, così la TUI disegna sempre la fotografia più recente senza accumulare ritardo;
> - usiamo infine un canale monouso **`oneshot`** quando l'operatore richiede un'analisi storica.
>
> Per non bloccare mai i due worker thread asincroni, tutte le operazioni pesanti — cioè l'hashing delle password con **Argon2id** (limitato a un massimo di 4 autenticazioni contemporanee), le query sincrone su **SQLite** e il calcolo matematico dei **Report** — vengono sempre eseguite nel pool dedicato di **`tokio::task::spawn_blocking`**.
>
> Passo ora la parola a Riccardo per il protocollo di rete e la persistenza dei dati.»

---

# PARTE 2 — Relatore 2: Riccardo Ranazzi (03:00 – 06:00)

---

### SLIDE 5 — Protocollo di Comunicazione TCP e Formato NDJSON
**Contenuto visivo sulla slide:**
- **Trasporto TCP (`TCP_NODELAY` attivo)** + **Framing NDJSON** (*Newline-Delimited JSON*):
  - Ogni messaggio è un oggetto JSON su singola riga terminato da `'\n'` (limite massimo `16 KiB`)
- **Richieste Client $\rightarrow$ Server (`Request { id, command: ClientCommand }`)**:
  - `Register`, `Login`, `Logout`, `Position { sequence, position }`, `Message { text }`
  - Esempio: `{"id":3,"command":{"type":"position","sequence":1,"position":{"latitude":45.4642,"longitude":9.19}}}`
- **Messaggi Server $\rightarrow$ Client (`ServerMessage`)**:
  - Risposte correlate all'`id` (`Response { id, result: Reply }`) + eventi spontanei (`Chat` diretta/broadcast e `Notice`)

### SLIDE 6 — Lettura Asincrona Sicura (`JsonReader<R>`)
**Contenuto visivo sulla slide:**
- **Il problema dello stream TCP in `tokio::select!`**:
  - Frammentazione (metà riga JSON) e Coalescenza (più righe JSON nello stesso pacchetto)
  - Interruzione della *future* di lettura se un altro ramo del `select!` termina prima
- **La soluzione `JsonReader<R>` (`src/protocol.rs`)**:
  ```rust
  pub struct JsonReader<R> {
      reader: BufReader<R>,
      partial: Vec<u8>,
  }
  ```
  - Accumula i byte letti nel vettore `partial` esterno alla *future* finché non incontra `'\n'`
  - Controlla preventivamente il limite di `16 KiB` contro attacchi di saturazione della memoria

### SLIDE 7 — Persistenza su SQLite e Sicurezza Crittografica
**Contenuto visivo sulla slide:**
- **Motore SQLite Incorporato (`rusqlite` con feature `bundled`)**:
  - `PRAGMA foreign_keys = ON`, `PRAGMA journal_mode = WAL` (*Write-Ahead Logging*), `busy_timeout = 5 s`
- **Schema Relazionale a 3 Tabelle (`src/storage.rs`)**:
  - `users (id, username UNIQUE, password_hash)`
  - `sessions (id, user_id, started_at, ended_at)` $\rightarrow$ sanificazione automatica all'avvio (`WHERE ended_at IS NULL`)
  - `positions (id, user_id, session_id, sequence, at, latitude, longitude)` con vincolo `UNIQUE(session_id, sequence)` e indice `positions_user_time(user_id, at)`
- **Sicurezza**:
  - Password protette con **Argon2id** + salt casuale a 128 bit (`OsRng`)
  - *Prepared statement* contro SQL Injection e identità ricavata dalla sessione TCP (impossibile falsificare l'utente)

---

### 🎬 COPIONE RELATORE 2 (Riccardo)

> **[03:00 – 04:00 | SLIDE 5]**
> **[Cambia alla Slide 5]**
> *(Prende la parola con naturalezza, indicando gli esempi JSON sulla slide).*
>
> «Grazie Nello. Io vi illustrerò il protocollo di comunicazione e il livello di persistenza su database.
>
> La comunicazione tra client e server avviene su socket **TCP** con l'opzione `TCP_NODELAY` attiva, così da inviare subito i pacchetti di telemetria senza ritardi di buffering nel sistema operativo.
> Poiché TCP fornisce un flusso continuo di byte senza separare automaticamente i messaggi, una singola lettura dal socket può restituire metà messaggio oppure più messaggi concatenati. Per delimitarli in modo chiaro e ispezionabile abbiamo scelto il formato **NDJSON** (*Newline-Delimited JSON*): ogni messaggio è un oggetto JSON serializzato con **Serde** su una sola riga e terminato dal carattere di a capo `'\n'`, con un limite massimo di **16 KiB** per proteggere il server da allocazioni anomale di memoria.
>
> **[Indica i due blocchi sulla Slide 5]**
> Dal client verso il server viaggiano strutture `Request` dotate di un identificativo numerico `id` e di un `ClientCommand` (`Register`, `Login`, `Logout`, `Position` o `Message`).
> Sulla stessa connessione TCP il server invia `ServerMessage`, che possono essere sia risposte `Response` associate all'`id` della richiesta del client, sia messaggi spontanei `Chat` — diretti o broadcast — e avvisi `Notice`.»

> **[04:00 – 04:55 | SLIDE 6]**
> **[Cambia alla Slide 6]**
>
> «Un aspetto tecnico delicato riguarda la lettura asincrona dal socket TCP. Sia nel client sia nel server, la lettura dalla rete avviene dentro un blocco `tokio::select!` insieme all'invio dei pacchetti in uscita.
> In Rust, se un altro ramo del `select!` si completa mentre una lettura dal socket ha ricevuto solo metà riga JSON, l'operazione di lettura viene interrotta e ricreata al giro successivo: se i byte parziali fossero salvati in una variabile locale della funzione, andrebbero persi corrompendo il flusso TCP.
>
> **[Indica lo snippet di `JsonReader` sulla Slide 6]**
> Per garantire che nessun byte vada mai perso, abbiamo implementato la struct **`JsonReader`**, che mantiene un vettore `partial: Vec<u8>` come campo permanente della struct:
> - a ogni lettura controlliamo prima di tutto che la riga non superi i 16 KiB;
> - copiamo i byte disponibili dentro `partial` finché non troviamo il carattere `'\n'`;
> - se il `select!` interrompe l'attesa prima della fine della riga, i byte già letti restano al sicuro dentro `partial` e vengono completati alla chiamata successiva.»

> **[04:55 – 06:00 | SLIDE 7]**
> **[Cambia alla Slide 7]**
>
> «Passando alla persistenza, nel modulo `src/storage.rs` abbiamo utilizzato **SQLite incorporato** direttamente nell'eseguibile del server. All'apertura del file database attiviamo i vincoli di chiave esterna (`PRAGMA foreign_keys = ON`) e la modalità **WAL** (*Write-Ahead Logging*), che migliora le prestazioni di scrittura e protegge il file da corruzioni in caso di arresto improvviso.
>
> **[Indica le 3 tabelle sulla Slide 7]**
> Lo schema è composto da tre tabelle: `users`, `sessions` e `positions`. Vorrei evidenziare tre scelte progettuali sullo schema:
> 1. **Chiusura automatica delle sessioni al riavvio**: se il server viene chiuso bruscamente, al riavvio successivo chiude automaticamente eventuali sessioni rimaste con `ended_at IS NULL`, riportando tutti i veicoli nello stato iniziale `Sconnesso`.
> 2. **Vincolo `UNIQUE(session_id, sequence)`**: impedisce di registrare due volte lo stesso numero di sequenza nella stessa sessione.
> 3. **Indice composito `positions_user_time(user_id, at)`**: velocizza sia il recupero dell'ultima posizione nota di ogni veicolo all'avvio del server, sia le query su intervalli temporali per i report.
>
> Sul fronte della sicurezza, le password non sono mai salvate in chiaro ma protette con **Argon2id** e un *salt* casuale a 128 bit generato dal sistema operativo; tutte le query usano *prepared statement* contro SQL Injection e il pacchetto `Position` non contiene il nome utente: è sempre il server a ricavare l'identità del veicolo dalla sessione autenticata su quel socket TCP.
>
> Lascio ora la parola a Matilde per la gestione del tempo, la simulazione CSV e il motore di analisi.»

---

# PARTE 3 — Relatore 3: Matilde Zoccolillo (06:00 – 09:00)

---

### SLIDE 8 — Gestione del Tempo e Macchina a Stati (`MovementTracker`)
**Contenuto visivo sulla slide:**
- **Doppio Riferimento Temporale**:
  1. **Orologio Monotono (`tokio::time::Instant`)**: usato per tutti i timer operativi (`30 s`, `180 s`, `90 s`, `120 s`). Non torna mai indietro e permette di testare i timer con `tokio::time::advance()`
  2. **Orologio di Calendario (`chrono::DateTime<Utc>`)**: assegnato dal server al salvataggio su SQLite e convertito nel fuso locale per TUI e report
- **Macchina a Stati sul Server (`MovementTracker` in `src/models.rs`)**:
  - Primo campione al login $\rightarrow$ **`Stopped` (`Fermo`)**
  - Nuova coordinata `position != self.position` $\rightarrow$ subito **`Moving` (`In movimento`)** e aggiorna `last_change = now`
  - Coordinata uguale per `now - last_change >= 180 s` $\rightarrow$ torna a **`Stopped` (`Fermo`)**
  - Logout, chiusura socket o silenzio per `> 90 s` $\rightarrow$ **`Disconnected` (`Sconnesso`)**

### SLIDE 9 — Simulazione dei Percorsi CSV (`Scenario` e `Player`)
**Contenuto visivo sulla slide:**
- **Formato e Validazione CSV (`src/scenario.rs`)**:
  - Intestazione `secondi,latitudine,longitudine`, partenza obbligatoria da `0 s`, tempi strettamente crescenti, coordinate valide in $[-90, 90]$ e $[-180, 180]$
- **Ricerca binaria in $\mathcal{O}(\log N)$**:
  ```rust
  pub fn position_at(&self, elapsed: Duration) -> Coordinates {
      let index = self.points.partition_point(|p| p.seconds <= elapsed.as_secs());
      self.points[index.saturating_sub(1)].position
  }
  ```
- **Gestione della Pausa (`P`) in `Player`**:
  - Premendo `P`, il `Player` congela il contatore del tempo trascorso dello scenario mantenendo costante l'ultima coordinata
  - Il timer a **30 secondi** del client **continua a trasmettere** quella coordinata: la sessione resta attiva e dopo 180 s il server rileva il passaggio a `Fermo`

### SLIDE 10 — Algoritmo di Analisi del Movimento (`src/analysis.rs`)
**Contenuto visivo sulla slide:**
- **Finestre temporali programmabili**: Giorno (`G`), Settimana da lunedì (`W`), Mese (`N`) o Intervallo di date personalizzato (`I`, formato `AAAA-MM-GG`) su $[T_{\text{start}}, T_{\text{end}})$ con query SQL estesa di $\pm 90\text{ s}$
- **4 Condizioni di validità per ogni coppia di campioni consecutivi $(A, B)$**:
  1. Stessa sessione (`A.session_id == B.session_id`)
  2. Sequenza consecutiva (`A.sequence + 1 == B.sequence`)
  3. Ordine temporale (`B.at > A.at`)
  4. Distanza temporale massima $\le 90\text{ s}$ (`DISCONNECT_AFTER`)
- **Ritaglio proporzionale ai bordi** $[T_{\text{start}}, T_{\text{end}})$ e **Formula di Haversine** ($R = 6\,371\,008{,}8\text{ m}$)
- **Metriche calcolate**:
  - `A.pos != B.pos` $\rightarrow$ **Movimento** (`movement_seconds`, `distance_m`)
  - `A.pos == B.pos` $\rightarrow$ **Pausa** (`pause_seconds`)
  - **Velocità media (km/h)**: $v_{\text{media}} = \dfrac{\text{distance\_m}}{\text{movement\_seconds}} \times 3{,}6$ (calcolata solo sul tempo in movimento)

---

### 🎬 COPIONE RELATORE 3 (Matilde)

> **[06:00 – 07:00 | SLIDE 8]**
> **[Cambia alla Slide 8]**
> *(Prende la parola con tono chiaro, indicando la distinzione dei due orologi e il funzionamento di `MovementTracker`).*
>
> «Grazie Riccardo. Io vi parlerò di come il sistema gestisce il tempo, la simulazione dei percorsi e l'analisi statistica.
>
> In primo luogo, nel progetto abbiamo separato nettamente due riferimenti temporali:
> - per tutte le scadenze operative — i 30 secondi di invio, i 180 secondi per lo stato di fermo, i 90 secondi di timeout e i 120 secondi del log CPU — usiamo l'**orologio monotono** `tokio::time::Instant`, che non può mai tornare indietro neanche se cambia l'ora di sistema;
> - per datare i campioni nel database usiamo invece l'**orologio di calendario** `DateTime<Utc>` del server al momento della ricezione, convertendolo nel fuso orario locale solo per la visualizzazione e per il calcolo della mezzanotte nei report.
>
> **[Indica lo schema della macchina a stati sulla Slide 8]**
> Lo stato operativo di ciascun veicolo è calcolato dal server tramite la struct **`MovementTracker`**:
> - quando l'utente effettua il login e invia la prima posizione, parte nello stato **`Fermo`** (`Stopped`);
> - appena arriva un campione con coordinate diverse dal precedente, il veicolo passa subito a **`In movimento`** (`Moving`) e aggiorna l'istante dell'ultimo spostamento `last_change`;
> - se i campioni successivi riportano coordinate identiche, il veicolo resta `In movimento` finché non trascorrono almeno **180 secondi** da `last_change`, superati i quali torna a **`Fermo`**;
> - se invece il client fa logout, chiude la connessione o non invia posizioni per oltre **90 secondi**, il server chiude la sessione e imposta lo stato a **`Sconnesso`**, senza mai confondere un veicolo caduto dalla rete con un veicolo fermo.»

> **[07:00 – 07:55 | SLIDE 9]**
> **[Cambia alla Slide 9]**
>
> «Sul lato client, il movimento del veicolo viene simulato leggendo un file **CSV** composto da `secondi,latitudine,longitudine`. Il parser verifica che la prima riga parta dal secondo `0`, che i tempi siano strettamente crescenti e che le coordinate siano valide.
> Come si vede nello snippet sulla slide, per trovare la posizione del veicolo all'istante `elapsed` usiamo la ricerca binaria `partition_point`, che mantiene l'ultima coordinata raggiunta.
>
> La struct **`Player`** gestisce l'avanzamento del tempo e la funzione di **pausa** con il tasto **`P`**: quando l'utente mette in pausa la simulazione, il `Player` ferma il contatore del tempo trascorso dello scenario mantenendo fissa la coordinata attuale, ma il timer del client **continua comunque a inviare quella coordinata al server ogni 30 secondi**. In questo modo la connessione resta viva e, dopo 180 secondi di pausa, il server rileva regolarmente il passaggio del veicolo allo stato `Fermo`.»

> **[07:55 – 09:00 | SLIDE 10]**
> **[Cambia alla Slide 10]**
>
> «Veniamo infine al motore di **analisi del movimento** nel modulo `src/analysis.rs`, che calcola le statistiche sul **giorno**, sulla **settimana** (a partire dal lunedì), sul **mese** corrente oppure su un **intervallo di date personalizzato** (`AAAA-MM-GG`) inserito dall'operatore.
> Per non perdere un movimento iniziato poco prima della mezzanotte e concluso poco dopo, la query SQL estrae anche i campioni registrati fino a **90 secondi prima** dell'inizio e **90 secondi dopo** la fine della finestra.
>
> **[Indica le 4 condizioni sulla Slide 10]**
> La funzione `Report::calculate` esamina tutte le coppie di campioni consecutivi $(A, B)$ e considera valido il tratto tra $A$ e $B$ solo se valgono contemporaneamente quattro condizioni:
> 1. appartengono alla **stessa sessione** di login;
> 2. hanno numeri di **sequenza consecutivi**;
> 3. hanno timestamp crescenti;
> 4. distano al massimo **90 secondi**.
> Così evitiamo di unire con una linea retta due sessioni diverse o un periodo di disconnessione.
>
> Se un segmento valido attraversa il bordo dell'intervallo richiesto, viene **ritagliato in proporzione** alla frazione di tempo inclusa nella finestra. La distanza sulla sfera terrestre è calcolata con la **formula di Haversine**; se le coordinate di $A$ e $B$ sono diverse il tratto incrementa la distanza e il **tempo di movimento**, altrimenti incrementa il **tempo di pausa**, mentre la **velocità media** in km/h è calcolata dividendo la distanza totale solo per il tempo di effettivo movimento.
>
> Passo ora la parola ad Alessio per le interfacce TUI, i benchmark e i test.»

---

# PARTE 4 — Relatore 4: Alessio Schiavone (09:00 – 12:00)

---

### SLIDE 11 — Interfacce TUI: Client e Server (`src/ui/`)
**Contenuto visivo sulla slide:**
- **Gestione Terminale (`TerminalSession` in `src/ui/mod.rs`)**:
  - Modalità *raw*, schermo alternativo, *panic hook* di ripristino e thread dedicato per la lettura dei tasti con `crossterm`
- **TUI Client (2 Schede: `1 Veicolo`, `2 Messaggi`)**:
  - Comandi rapidi: `F` (carica CSV), `C` (registra), `A` (login), `S` (avvia/riavvia), `P` (pausa/riprendi), `M` (messaggio), `L` (logout), `R` (riconnetti)
  - *(Inserire affiancato lo screenshot `client_veicolo.png`)*
- **TUI Server (4 Schede: `1 Flotta`, `2 Messaggi`, `3 Analisi`, `4 Eventi`)**:
  - Comandi rapidi: `M` (messaggio diretto), `B` (broadcast), `G`/`W`/`N`/`I` (analisi giorno/settimana/mese/date personalizzate), `V` (alterna coordinate e intervalli osservati)
  - *(Inserire affiancato lo screenshot `server_flotta.png` o `server_analisi.png`)*

### SLIDE 12 — Monitoraggio CPU e Ottimizzazione degli Eseguibili
**Contenuto visivo sulla slide:**
- **Campionamento Tempo CPU ogni 120 s (`src/server/cpu.rs`)**:
  - Crate multipiattaforma `cpu-time` (`ProcessTime`): misura il tempo CPU *User + Kernel* dell'intero processo server e scrive su `logs/server-cpu.jsonl`
  - **Risultati misurati su Windows 11 (`x86_64`)**:
    - `0 client`: `0,00% – 0,04%` di un core
    - `1 client`: `0,03% – 0,09%` di un core
    - `2 client`: **`0,05% – 0,12%` di un core** (`0,06 s – 0,14 s` di CPU ogni `120,00 s` reali)
- **Ottimizzazione delle Dimensioni (`[profile.release]` in `Cargo.toml`)**:
  - `opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`
  - **Dimensioni finali dei binari**:
    - `server.exe`: **2,22 MB** (`2.329.088 byte`, include SQLite C incorporato e Argon2id)
    - `client.exe`: **0,97 MB** (`1.017.856 byte`)

### SLIDE 13 — Suite di Verifica Automatica (17 Test)
**Contenuto visivo sulla slide:**
- **13 Unit Test e Test TUI (`src/*.rs`)**:
  - Soglia esatta dei 180 s (`179 s` vs `180 s`), framing TCP frammentato, validazione CSV e pausa `Player`, hashing Argon2id, analisi Haversine e rendering TUI su `TestBackend`
- **4 Integration Test End-to-End (`tests/system.rs`)**:
  - Multi-client TCP, messaggistica diretta/broadcast, persistenza report dopo riavvio del server, invio ogni 30 s anche in pausa, log CPU a 120 s e timeout a 90 s
- **Orologio Virtuale (`tokio::time::pause`)**:
  - Esecuzione completa dei test in **~1,5 secondi** senza attese reali

---

### 🎬 COPIONE RELATORE 4 (Alessio)

> **[09:00 – 10:05 | SLIDE 11]**
> **[Cambia alla Slide 11]**
> *(Prende la parola indicando gli screenshot delle due interfacce sulla Slide 11).*
>
> «Grazie Matilde. Concludo la presentazione mostrandovi le interfacce utente da terminale, le misure prestazionali e la suite di test automatici.
>
> Sia il client sia il server dispongono di un'interfaccia interattiva realizzata con **Ratatui** e **Crossterm**. Poiché la lettura della tastiera con Crossterm è bloccante, nel modulo `src/ui/mod.rs` la struct **`TerminalSession`** avvia un thread dedicato alla tastiera, attiva la modalità *raw* e lo schermo alternativo e installa un *panic hook* che ripristina sempre il terminale anche in caso di errore imprevisto.
>
> **[Indica le schermate Client e Server sulla Slide 11]**
> - Nel **Client**, diviso nelle schede `1 Veicolo` e `2 Messaggi`, l'utente carica lo scenario CSV con **`F`**, si registra con **`C`**, accede con **`A`**, avvia il percorso con **`S`**, lo mette in pausa o lo riprende con **`P`** e invia messaggi al server con **`M`**.
> - Nel **Server**, l'operatore dispone di quattro schede: nella scheda `1 Flotta` vede in tempo reale tutti i veicoli registrati con stato colorato e ultime coordinate; può inviare un messaggio diretto all'utente selezionato con **`M`** oppure un messaggio a tutti i veicoli connessi con **`B`**; premendo **`G`**, **`W`**, **`N`** o **`I`** calcola subito l'analisi del giorno, della settimana, del mese o di un intervallo di date personalizzato nella scheda `3 Analisi`, dove con il tasto **`V`** può alternare l'elenco delle singole coordinate e l'elenco degli intervalli di movimento e pausa.»

> **[10:05 – 11:10 | SLIDE 12]**
> **[Cambia alla Slide 12]**
>
> «Per soddisfare i requisiti non funzionali sulle prestazioni, nel modulo `src/server/cpu.rs` abbiamo implementato il campionamento periodico del tempo di CPU del server ogni **120 secondi** tramite il crate multipiattaforma `cpu-time`.
>
> **[Indica la tabella dei benchmark CPU sulla Slide 12]**
> Come mostrano i dati estratti dal file `logs/server-cpu.jsonl`, su Windows 11 con due veicoli connessi che trasmettono telemetria ogni 30 secondi, il server impiega tra **60 e 140 millisecondi di CPU ogni 2 minuti**, pari a circa lo **0,05% – 0,12% di un singolo core**. Inoltre l'intervallo reale misurato si discosta dai 120 secondi per meno di 10 millisecondi. Questo consumo così ridotto è dovuto al fatto che la TUI non esegue un ciclo continuo di ridisegno, ma aggiorna lo schermo solo quando riceve un nuovo stato sul canale `watch` o un tasto dall'utente.
>
> **[Indica la tabella delle dimensioni dei binari sulla Slide 12]**
> Per ridurre al minimo le dimensioni degli eseguibili, nel profilo `release` di `Cargo.toml` abbiamo attivato l'ottimizzazione per dimensione `opt-level = "s"`, la *Link-Time Optimization* (`lto = "thin"`), `codegen-units = 1` e la rimozione dei simboli di debug (`strip = true`).
> Grazie a queste impostazioni, su Windows l'eseguibile del **client** pesa appena **0,97 MB**, mentre il **server** pesa **2,22 MB** pur includendo al proprio interno l'intero motore SQLite compilato in C e la libreria Argon2id.»

> **[11:10 – 12:00 | SLIDE 13]**
> **[Cambia alla Slide 13]**
>
> «Infine, abbiamo verificato l'intero sistema attraverso una suite di **17 test automatici**, divisi in **13 unit test** nei singoli moduli — inclusi i test di rendering delle TUI su `TestBackend` — e **4 test d'integrazione end-to-end** in `tests/system.rs` che avviano server e client reali su socket TCP.
> Sfruttando il controllo del tempo virtuale di Tokio (`tokio::time::pause()`), siamo riusciti a testare in modo deterministico tutte le soglie temporali — i 30 secondi di invio anche con simulazione in pausa, i 90 secondi di timeout, i 120 secondi del log CPU e i 180 secondi esatti per il passaggio a `Fermo` — eseguendo l'intera suite in circa **1,5 secondi**.
>
> Vi ringraziamo per l'attenzione e siamo a disposizione per qualsiasi domanda o per una dimostrazione dal vivo del sistema.»

