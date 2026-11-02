# GeoRuggine (G47) — Manuale Utente

## 1. Introduzione

**GeoRuggine** è un'applicazione client/server sviluppata in **Rust** per la simulazione, il monitoraggio geografico e la comunicazione con una flotta di veicoli.
Il sistema è composto da due eseguibili distinti, entrambi dotati di interfaccia testuale interattiva (**TUI**) basata su **Ratatui**:

- **Server (`server`)**: raccoglie in tempo reale le coordinate inviate dai veicoli, determina lo stato operativo di ciascun mezzo (`Sconnesso`, `Fermo`, `In movimento`), archivia utenti, sessioni e posizioni in un database **SQLite** locale, consente l'invio di messaggi testuali (diretti o broadcast), calcola statistiche sui percorsi (giorno, settimana, mese) e registra periodicamente il consumo di CPU del processo.
- **Client (`client`)**: simula un singolo veicolo della flotta. Permette di caricare uno scenario di percorso in formato CSV, registrare un account o autenticarsi presso il server, avviare o mettere in pausa la simulazione del movimento, trasmettere automaticamente la posizione ogni **30 secondi** e scambiare messaggi di testo con il server.

---

## 2. Requisiti di Sistema e Installazione

### 2.1 Requisiti software e hardware
- **Sistema Operativo**: Windows (x86_64), macOS (ARM64 / x86_64) o Linux.
- **Toolchain Rust**: `rustc` e `cargo` versione **1.88 o successiva** (installabili tramite [rustup.rs](https://rustup.rs/)).
- **Compilatore C di sistema** (utilizzato durante la compilazione per incorporare SQLite tramite la feature `bundled` di `rusqlite`):
  - **Windows**: *MSVC Build Tools* (Visual Studio C++ Build Tools).
  - **macOS**: *Xcode Command Line Tools* (`xcode-select --install`).
  - **Linux (Ubuntu/Debian)**: pacchetti `build-essential` e `pkg-config`.
- **Terminale interattivo**: dimensioni minime **60 colonne × 18 righe**.
- **Database esterno**: **non richiesto**. SQLite è compilato direttamente all'interno dell'eseguibile del server.

### 2.2 Compilazione del progetto
Posizionarsi nella cartella radice del progetto (`G47`) ed eseguire:

```sh
cargo build --locked --release --bins
```

Al termine della compilazione, gli eseguibili ottimizzati saranno disponibili in:
- **Linux / macOS**: `target/release/server` e `target/release/client`
- **Windows**: `target\release\server.exe` e `target\release\client.exe`

---

## 3. Avvio e Opzioni da Riga di Comando

### 3.1 Avvio del Server
Aprire un primo terminale nella cartella del progetto e avviare il server:

```sh
# Su Linux / macOS
./target/release/server

# Su Windows (PowerShell)
.\target\release\server.exe
```

In alternativa, in fase di sviluppo è possibile usare `cargo run --bin server`.

**Comportamento predefinito del server:**
- Ascolta connessioni TCP sull'indirizzo `127.0.0.1:7878`.
- Crea o apre automaticamente il database SQLite in `data/georuggine.db`.
- Registra ogni 120 secondi le statistiche di utilizzo CPU in `logs/server-cpu.jsonl`.
- Le cartelle `data/` e `logs/` vengono create automaticamente se non esistono.

**Opzioni personalizzate del server:**
```sh
./target/release/server --bind 0.0.0.0:7878 --db data/flotta.db --cpu-log logs/cpu.jsonl
```
- `--bind <IP:PORTA>`: indirizzo e porta locale di ascolto TCP.
- `--db <PERCORSO>`: file del database SQLite (avviare una sola istanza server per file database).
- `--cpu-log <PERCORSO>`: file JSONL su cui registrare i campioni del tempo CPU.
- `--help`: mostra il riepilogo delle opzioni.

---

### 3.2 Avvio del Client
Con il server attivo, aprire uno o più terminali aggiuntivi (uno per ciascun veicolo da simulare):

```sh
# Su Linux / macOS
./target/release/client --scenario scenarios/milano.csv

# Su Windows (PowerShell)
.\target\release\client.exe --scenario scenarios/milano.csv
```

In alternativa è possibile avviare il client senza argomenti (`./target/release/client`) e caricare il file CSV direttamente dall'interfaccia grafica tramite il tasto **F**.

**Opzioni personalizzate del client:**
```sh
./target/release/client --server 192.168.1.10:7878 --scenario scenarios/roma.csv
```
- `--server <HOST:PORTA>`: indirizzo TCP del server a cui connettersi (default: `127.0.0.1:7878`).
- `--scenario <FILE.csv>`: percorso iniziale del file CSV di simulazione.
- `--help`: mostra il riepilogo delle opzioni e termina.

---

## 4. Guida all'Interfaccia del Client

Il client è suddiviso in due schermate principali selezionabili con i tasti **`1`**, **`2`** o **`Tab`**:
1. **`1 Veicolo`**: gestione dell'account, stato del collegamento, coordinate attuali, avanzamento dello scenario e timer di telemetria.
2. **`2 Messaggi`**: cronologia dei messaggi scambiati con il server (diretti e broadcast).

### 4.1 Tabella dei comandi del Client

| Tasto | Funzione | Condizione di utilizzo |
|---|---|---|
| **`1` / `2` / `Tab`** | Passa tra la vista *Veicolo* e la vista *Messaggi* | Sempre attivo |
| **`F`** | Apre il modulo per caricare un file scenario CSV | Prima del login (utente non autenticato) |
| **`C`** | Apre il modulo di **registrazione** di un nuovo account | Prima del login |
| **`A`** | Apre il modulo di **accesso (login)** | Prima del login (richiede scenario caricato) |
| **`S`** | **Avvia** (o riavvia dall'inizio) la riproduzione dello scenario CSV | Durante una sessione autenticata |
| **`P`** | Mette in **pausa** o **riprende** il movimento simulato | Durante una sessione autenticata |
| **`M`** | Apre il modulo per inviare un messaggio di testo al server | Durante una sessione autenticata |
| **`L`** | Effettua il **logout** dalla sessione corrente | Durante una sessione autenticata |
| **`R`** | Tenta nuovamente la connessione TCP al server | Se disconnesso dal server |
| **`↑` / `↓`** | Scorre la cronologia dei messaggi | Nella schermata `2 Messaggi` |
| **`?`** | Mostra o nasconde la finestra di aiuto contestuale | Sempre attivo |
| **`Q` / `Ctrl+C`** | Chiude il client e termina la sessione | Sempre attivo |

### 4.2 Utilizzo dei moduli di inserimento
Quando si aprono i moduli di caricamento scenario (**F**), registrazione (**C**), login (**A**) o invio messaggio (**M**):
- **`Tab` / `↓`** e **`Shift+Tab` / `↑`**: passano al campo successivo o precedente.
- **`Invio`**: conferma e invia i dati inseriti.
- **`Esc`**: annulla l'operazione e chiude il modulo.
- **`Backspace`**: cancella l'ultimo carattere.
- **`Ctrl+U`**: svuota interamente il campo attivo.
- Le password sono mascherate a schermo con asterischi (`*`).

**Regole di validazione dei dati:**
- **Username**: da 3 a 32 caratteri ASCII alfanumerici, `_` oppure `-` 
- **Password**: da 8 a 128 caratteri.
- **Messaggio di testo**: da 1 a 1000 caratteri, privo di caratteri di controllo.

### 4.3 Flusso operativo del Client e Telemetria
1. All'avvio il client si connette automaticamente al server.
2. Se non è stato specificato `--scenario` da riga di comando, premere **`F`** per indicare un file CSV (es. `scenarios/milano.csv`).
3. Creare un account con **`C`** (se non ancora registrato) ed effettuare l'accesso con **`A`**. Ogni account ammette **una sola sessione attiva** alla volta.
4. Appena completato il login, il client invia immediatamente la posizione iniziale (`0 s`) al server e avvia un timer che trasmette la posizione corrente **ogni 30 secondi**.
5. Premere **`S`** per far partire il movimento lungo lo scenario CSV.
6. Premendo **`P`** si mette in pausa l'avanzamento del veicolo lungo il percorso: **la telemetria non si interrompe**, quindi il client continua a inviare ogni 30 secondi la coordinata in cui il veicolo si è fermato. Se la pausa si protrae per almeno **3 minuti (180 secondi)**, il server aggiornerà automaticamente lo stato del veicolo da `In movimento` a `Fermo`.
7. Per cambiare file CSV durante l'uso è necessario prima effettuare il logout (**`L`**).

---

## 5. Guida all'Interfaccia del Server

L'interfaccia del server offre all'operatore quattro schermate selezionabili con **`1`**, **`2`**, **`3`**, **`4`** o **`Tab`**:
1. **`1 Flotta`**: elenco di tutti gli utenti registrati con stato attuale (`Sconnesso`, `Fermo`, `In movimento`), ultime coordinate note e orario dell'ultimo campione ricevuto.
2. **`2 Messaggi`**: registro delle comunicazioni ricevute dai veicoli e inviate dall'operatore.
3. **`3 Analisi`**: statistiche di percorrenza dell'utente selezionato (distanza totale, velocità media in movimento, tempo in movimento, tempo in pausa, tempo senza dati) con tabella ispezionabile dei campioni o dei segmenti.
4. **`4 Eventi`**: riepilogo dell'ultima rilevazione del consumo CPU del server e registro cronologico degli eventi di sistema (registrazioni, login, logout, disconnessioni, timeout).

### 5.1 Tabella dei comandi del Server

| Tasto | Funzione |
|---|---|
| **`1` / `2` / `3` / `4`** | Passa direttamente a *Flotta* / *Messaggi* / *Analisi* / *Eventi* |
| **`Tab`** | Passa alla schermata successiva |
| **`↑` / `↓`** | Seleziona un utente nella *Flotta*, scorre le righe dell'*Analisi* o scorre *Messaggi*/*Eventi* |
| **`M`** | Invia un **messaggio diretto** all'utente selezionato nella *Flotta* (se connesso) |
| **`B`** | Invia un **messaggio broadcast** a tutti gli utenti attualmente autenticati e connessi |
| **`G`** | Calcola l'analisi del **giorno corrente** per l'utente selezionato nella *Flotta* |
| **`W`** | Calcola l'analisi della **settimana corrente** (da lunedì) per l'utente selezionato |
| **`N`** | Calcola l'analisi del **mese corrente** per l'utente selezionato |
| **`V`** | Nella schermata *Analisi* (`3`), alterna la tabella tra **Tragitto campionato** (coordinate e sessioni) e **Intervalli osservati** (segmenti di movimento/pausa con distanza e durata) |
| **`?`**| Mostra o nasconde la finestra di aiuto contestuale |
| **`Q` / `Ctrl+C`** | Chiude ordinatamente tutte le sessioni aperte e arresta il server |

---

## 6. Formato degli Scenari CSV

Gli scenari di movimento sono file di testo in formato CSV con intestazione obbligatoria `secondi,latitudine,longitudine`:

```csv
secondi,latitudine,longitudine
0,45.464200,9.190000
30,45.464800,9.190700
60,45.465400,9.191400
90,45.466000,9.192100
120,45.466000,9.192100
```

**Regole del formato:**
- La prima riga di dati deve avere `secondi = 0`; le righe successive devono avere tempi interi strettamente crescenti.
- Latitudine compresa in `[-90.0, 90.0]` e longitudine in `[-180.0, 180.0]`, con il punto (`.`) come separatore decimale.
- Dimensione massima del file: **1 MiB**.
- Tra due istanti definiti nel CSV il simulatore mantiene l'ultima coordinata raggiunta; una volta superato l'ultimo istante del file, il veicolo resta fermo nell'ultima coordinata.
- Si consiglia di utilizzare multipli di `30` secondi in accordo con l'intervallo di campionamento del client.

**Scenari inclusi nella cartella `scenarios/`:**
- `scenarios/milano.csv`: partenza in movimento (0–90 s), sosta di 3 minuti e mezzo alla stessa coordinata (90–300 s, utile per osservare il passaggio automatico allo stato `Fermo` dopo 180 s) e ripartenza (330–390 s).
- `scenarios/roma.csv`: movimento continuo per 180 secondi seguito da sosta nella destinazione finale.
- `scenarios/fermo.csv`: coordinate costanti dall'inizio alla fine (veicolo sempre fermo).

---

## 7. Procedura Rapida di Dimostrazione

Per testare rapidamente tutte le funzionalità con più veicoli:

1. **Terminale 1 (Server)**:
   ```sh
   ./target/release/server --db data/demo.db --cpu-log logs/demo-cpu.jsonl
   ```
2. **Terminale 2 (Veicolo 1 — Milano)**:
   ```sh
   ./target/release/client --scenario scenarios/milano.csv
   ```
3. **Terminale 3 (Veicolo 2 — Fermo)**:
   ```sh
   ./target/release/client --scenario scenarios/fermo.csv
   ```
4. Nei due client premere **`C`** per registrare due utenti distinti (es. `veicolo1` e `veicolo2` con password di almeno 8 caratteri), poi premere **`A`** per effettuare il login.
5. Nella schermata `1 Flotta` del server verificare che entrambi risultino connessi con stato iniziale `Fermo`. Premere **`S`** in entrambi i client.
6. Al successivo invio (30 s), `veicolo1` passa a `In movimento` mentre `veicolo2` resta `Fermo`.
7. Dal client `veicolo1` premere **`M`** per inviare un messaggio al server; verificarne la ricezione nella schermata `2 Messaggi` del server.
8. Dal server selezionare `veicolo1` nella flotta e premere **`M`** per rispondere direttamente, poi premere **`B`** per inviare un avviso in broadcast a entrambi i client.
9. Selezionare `veicolo1` e premere **`G`** per aprire il report giornaliero nella schermata `3 Analisi`; premere **`V`** per ispezionare i singoli intervalli di movimento e pausa.
10. Dopo 2 minuti dall'avvio del server, aprire la schermata `4 Eventi` (o il file `logs/demo-cpu.jsonl`) per osservare le metriche di consumo CPU registrate.

