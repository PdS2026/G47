# GeoRuggine — Relazione tecnica

> Per la documentazione dettagliata suddivisa per la consegna, consultare anche:
> - [Manuale Utente](Manuale_Utente.md)
> - [Manuale del Progettista](Manuale_Progettista.md)
> - [Test e Benchmark](Test_e_Benchmark.md)

## Obiettivo e perimetro

L'applicazione realizza la [traccia originale](Progetto.md) con un server e più
client Rust. Entrambi gli eseguibili hanno una TUI Ratatui; ogni account
rappresenta un veicolo simulato. L'operatore interagisce direttamente con il
server. È implementata una modalità di simulazione da CSV, sufficiente perché
la traccia presenta le strategie di simulazione come alternative.

## Architettura

Il progetto è un unico package Cargo con una libreria e due binari.

| Modulo | Responsabilità |
|---|---|
| `models` | Coordinate, validazione, stati e soglie |
| `protocol` | Tipi dei messaggi, JSON e delimitazione dei frame TCP |
| `scenario` | Lettura CSV e riproduzione con pausa/ripresa |
| `analysis` | Periodi, distanze, durate e velocità media |
| `storage` | Account, sessioni e posizioni su SQLite |
| `server` | Connessioni, autenticazione, messaggi, stato della flotta e CPU |
| `client` | Connessione, comandi, simulazione e invio periodico |
| `ui` | TUI Ratatui, input, moduli e ripristino del terminale |

Ogni eseguibile usa un runtime Tokio con due worker. La rete comunica con la
TUI tramite canali: richieste in `mpsc`, stato corrente in `watch`, risultati
delle analisi in `oneshot`. Un thread legge gli eventi Crossterm; il rendering
viene richiesto quando cambiano lo stato, l'input o le dimensioni del terminale.
Il client aggiorna i contatori visibili una volta al secondo durante la sessione.

Il server mantiene lo stato della flotta in un unico gestore, evitando mutex
condivisi per le transizioni di stato. Le operazioni SQLite sono eseguite con
`spawn_blocking`, dietro un mutex della connessione; hashing e analisi vengono
anch'essi eseguiti fuori dai worker asincroni. Il calcolo delle statistiche non
mantiene bloccata la connessione SQLite.

## Protocollo e gestione degli errori

TCP trasporta un oggetto JSON per riga. Ogni richiesta include `id` e `command`;
ogni risposta riporta lo stesso `id`. I messaggi server→client sono eventi
spontanei distinti dalle risposte.

```json
{"id":1,"command":{"type":"login","username":"veicolo1","password":"esempio-password"}}
{"id":2,"command":{"type":"position","sequence":1,"position":{"latitude":45.4642,"longitude":9.19}}}
{"id":3,"command":{"type":"message","text":"Arrivato a destinazione"}}
```

I comandi disponibili sono `register`, `login`, `logout`, `position` e `message`.
La sessione autenticata identifica il proprietario della posizione: il client
non può indicare arbitrariamente l'account al quale attribuire il campione.

Il lettore gestisce frame frammentati o accorpati e conserva i dati parziali
anche quando una lettura viene interrotta da `select!`. Il limite di un frame è
16 KiB; quello di un messaggio di testo è 1000 caratteri senza controlli.
Un JSON malformato chiude solo la connessione che lo ha inviato.

Le code sono limitate. Il server accetta al massimo 128 connessioni e quattro
operazioni di autenticazione contemporanee. La scrittura in rete ha timeout di
cinque secondi; il client interrompe la connessione se una richiesta rimane
senza risposta per 15 secondi. Non viene implementata una riconnessione
automatica: l'utente può premere R e accedere nuovamente.

La risposta `position_stored` viene inviata dopo il salvataggio. La conferma di
un messaggio client→server indica la ricezione da parte del server. Il server
indica per quanti client ha accodato un messaggio; non implementa ricevute di
lettura né una garanzia di consegna in caso di interruzione della connessione.

## Persistenza e autenticazione

SQLite incorporato evita di installare un servizio aggiuntivo. Il database
contiene tre tabelle:

- `users`: identificatore, username univoco e hash Argon2id con salt casuale;
- `sessions`: utente, inizio e fine della connessione autenticata;
- `positions`: utente, sessione, numero di sequenza, timestamp, latitudine e longitudine.

L'indice `(user_id, at)` accelera le analisi temporali e il recupero dell'ultima
posizione. Un vincolo univoco su sessione e sequenza impedisce duplicati.
Le query usano parametri SQL. Al riavvio gli utenti sono tutti sconnessi e le
sessioni lasciate aperte vengono chiuse; lo storico geografico viene conservato.

Le conversazioni non sono persistenti: vengono mantenute le ultime 300 voci
durante l'esecuzione. Il trasporto TCP non è cifrato; l'uso previsto è una
dimostrazione locale o su rete didattica fidata.

## Tempi, simulazione e stati

Le tre costanti imposte dalla traccia sono:

| Funzione | Intervallo |
|---|---|
| Invio posizione | 30 secondi |
| Passaggio da movimento a fermo | almeno 180 secondi di coordinate invariate |
| Scrittura delle misure CPU | 120 secondi |

I timer usano `tokio::time::Instant`, monotono. I campioni persistiti usano l'ora
UTC del server, non l'orologio del client. Le viste convertono le date nel fuso
locale del processo server. Un cambio dell'ora di sistema non altera le soglie
monotone; intervalli cronologici non validi non producono durate negative.

Alla prima posizione lo stato è `Fermo`. Ogni cambiamento esatto delle coordinate
valide produce `InMovimento` e azzera il contatore di immobilità. Il passaggio a
`Fermo` richiede un nuovo campione invariato ricevuto dopo almeno tre minuti
dall'ultimo cambiamento. Non si conclude che un veicolo sia fermo perché mancano
campioni. Coordinate NaN, infinite o fuori dai limiti geografici sono rifiutate.

Logout, fine della connessione o 90 secondi senza posizioni valide producono
`Sconnesso`. Il controllo dei timeout avviene una volta al secondo. La soglia di
90 secondi è una convenzione progettuale, non un requisito numerico della traccia.
Anche le connessioni non autenticate scadono dopo 90 secondi.

Il client invia subito una prima posizione al login, poi ogni 30 secondi, con
la normale tolleranza dello scheduling. Il timer non viene sospeso mettendo in
pausa il simulatore. Dopo la fine del CSV si mantiene l'ultima posizione.
Non vengono prodotti campioni storici fittizi per recuperare tick saltati.

## Analisi e convenzioni di calcolo

Sono disponibili giorno corrente, settimana corrente da lunedì e mese corrente
(comandi `G`, `W`, `N`). Per i periodi correnti la fine è l'istante della
richiesta. Internamente gli intervalli sono `[inizio, fine)`.

Fra due campioni consecutivi della stessa sessione, con sequenze consecutive e
distanza temporale non superiore a 90 secondi:

- coordinate diverse: l'intero intervallo è stimato in movimento;
- coordinate uguali: l'intero intervallo è stimato in pausa.

La distanza è calcolata con la formula di Haversine su una sfera di raggio
6 371 008,8 metri. La distanza totale è la somma dei segmenti validi. La velocità
media in movimento è `distanza_m / tempo_movimento_s × 3,6`, in km/h. Se il tempo
di movimento è nullo, la velocità media è indicata come non applicabile.

Per segmenti che attraversano i confini temporali, durata e distanza vengono
ritagliate proporzionalmente, assumendo un movimento uniforme nel segmento.
Una sessione diversa, una sequenza mancante, un intervallo oltre 90 secondi o
un ordine temporale non valido interrompono il percorso. Il tempo non coperto
da segmenti viene presentato separatamente come tempo senza dati.

La TUI presenta sia le coordinate con orari e sessione, sia gli intervalli con
tipo, durata e distanza. Le statistiche sono stime basate su campioni ogni 30
secondi: spostamenti avvenuti interamente fra due campioni non sono ricostruibili.
Lo stato operativo attende tre minuti per dichiarare un veicolo fermo; le durate
storiche sono invece ricavate direttamente dai campioni, includendo soste brevi.

## Prestazioni e log CPU

`cpu-time` misura il tempo CPU dell'intero processo server, includendo rete, TUI,
worker e thread di supporto. Ogni 120 secondi viene aggiunta una riga JSON al
file di log, con flush, contenente:

- timestamp UTC e PID;
- durata reale dell'intervallo;
- tempo CPU cumulativo dall'avvio del misuratore;
- tempo CPU consumato dall'ultima rilevazione;
- percentuale equivalente a un core: `delta_CPU / delta_tempo × 100`;
- numero di client autenticati e connessi.

Questa percentuale può superare 100 quando lavorano più thread in parallelo.
Non viene confuso il tempo CPU con il tempo trascorso. Il primo record compare
dopo due minuti: un'esecuzione più breve lascia il file vuoto.

Il profilo release usa `opt-level = "s"`, LTO thin, una codegen unit e rimozione
dei simboli. SQLite incorporato aumenta il peso del server, ma semplifica
l'esecuzione sulle macchine della dimostrazione. Le misure effettive sono
riportate in [Misure.md](Misure.md) e [Test_e_Benchmark.md](Test_e_Benchmark.md).

## Verifica e tracciabilità

| Requisito | Implementazione | Verifica |
|---|---|---|
| Client/server Rust, più utenti | `server`, `client`, TCP | Test integrato con più connessioni |
| Registrazione e autenticazione | `storage`, protocollo e moduli TUI | Password errata, duplicati, sessione già attiva |
| Coordinate emulabili | `scenario`, CSV | Validazione, pausa/ripresa, fine percorso |
| Invio ogni 30 secondi | Timer client | Test del client reale con tempo virtuale |
| Stati e soglia di tre minuti | `MovementTracker`, timeout server | Limite 179/180 secondi, ripartenza, client silenzioso |
| Tragitto, velocità, movimento e pause | `analysis`, `storage`, TUI server | Percorso noto, confini, assenza di dati, sessioni distinte |
| Giorno, settimana e mese | `TimeRange` e comandi G/W/N | Costruzione dei periodi e selezione TUI |
| Messaggi nelle due direzioni e broadcast | Protocollo e schermate messaggi | Destinatario corretto, esclusione client non autenticati |
| TUI Ratatui su entrambi | `ui::server`, `ui::client` | Rendering con TestBackend e prova interattiva |
| Due piattaforme | API e dipendenze portabili | Verificato su macOS ARM64 e Windows x86_64; workflow Ubuntu |
| Log CPU ogni due minuti | `server::cpu` | Test timer e misura reale in Misure.md |
| Dimensione eseguibili nella relazione | Build release | Tabella in Misure.md |

I comandi di verifica sono `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`
e `cargo test --locked`. Le prove dei timer usano il tempo virtuale; le misure di
prestazione provengono da esecuzioni reali release.

## Riferimenti delle librerie

- [Ratatui: gestione asincrona degli eventi](https://ratatui.rs/tutorials/counter-async-app/async-event-stream/)
- [Tokio: intervalli e gestione dei tick saltati](https://docs.rs/tokio/latest/tokio/time/fn.interval.html)
- [Rusqlite](https://docs.rs/rusqlite/latest/rusqlite/)
- [Argon2](https://docs.rs/argon2/0.5.3/argon2/)
- [Cpu-time](https://docs.rs/cpu-time/1.0.0/cpu_time/)
