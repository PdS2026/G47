# GeoRuggine — Spiegazione per l’esposizione

Questo file accompagna le 12 slide di [GeoRuggine.pptx](GeoRuggine.pptx). È pensato come traccia orale: sulle slide compaiono i concetti essenziali; qui sono spiegati i collegamenti e le scelte progettuali.

Durata indicativa: 10–12 minuti, più una breve demo facoltativa.

## Slide 1 — GeoRuggine

**Obiettivo:** Monitorare una flotta simulata con due applicazioni Rust e due TUI.

GeoRuggine è un progetto universitario per simulare e monitorare una flotta di veicoli. Ogni client rappresenta un veicolo associato a un account; il server raccoglie le posizioni e permette all’operatore di consultare la flotta. Il progetto combina tre funzioni: tracciamento, comunicazione e analisi degli spostamenti. Sia il server sia il client si usano attraverso un’interfaccia interattiva nel terminale, realizzata con Ratatui.

**Da ricordare:** Interfacce terminali Ratatui per entrambi gli eseguibili

**Codice o documenti di riferimento:** README.md; documents/Progetto.md

## Slide 2 — Dalla traccia ai requisiti

**Obiettivo:** Le funzionalità sono guidate dalla traccia e da tre intervalli precisi.

La traccia richiede un sistema distribuito con più utenti, registrazione e autenticazione. Ogni client deve inviare la posizione ogni trenta secondi. Il server deve distinguere utenti sconnessi, fermi e in movimento; per dichiarare fermo un veicolo precedentemente in movimento deve attendere almeno tre minuti senza cambiamenti delle coordinate. Deve inoltre scrivere un log del tempo CPU ogni due minuti. Completano i requisiti i messaggi diretti e broadcast, le analisi su intervalli temporali (giorno, settimana, mese), la portabilità su almeno due piattaforme e l’indicazione del peso degli eseguibili. La soluzione è stata dimensionata su queste richieste, scegliendo la modalità di simulazione da file CSV.

**Da ricordare:** Esecuzione su almeno due piattaforme e dimensione dei binari nel report

**Codice o documenti di riferimento:** documents/Progetto.md; src/models.rs

## Slide 3 — Un server, più veicoli

**Obiettivo:** Il server decide lo stato della flotta e conserva lo storico.

L’architettura comprende un server centrale e più client. Il client riproduce il percorso simulato e invia i campioni, ma è il server a stabilire lo stato del veicolo. Questo evita che ogni client applichi regole diverse. Il server salva lo storico in SQLite e rende disponibili le analisi alla propria TUI. La comunicazione usa una connessione TCP bidirezionale: sullo stesso collegamento passano posizioni, risposte e messaggi di testo. Il codice è organizzato in un unico package Cargo con una libreria condivisa e due binari. I moduli separano dominio, protocollo, simulazione, persistenza, analisi e interfacce, mantenendo una struttura leggibile per un progetto universitario.

**Da ricordare:** SQLite: account, sessioni e posizioni

**Codice o documenti di riferimento:** src/lib.rs; src/server/mod.rs; src/client/mod.rs; src/storage.rs

## Slide 4 — Scelte tecniche essenziali

**Obiettivo:** Ogni tecnologia risolve una necessità concreta del progetto.

Rust è il linguaggio imposto dalla traccia e permette di modellare in modo esplicito stati, messaggi e risultati delle operazioni. Tokio gestisce le connessioni contemporanee e i timer, lasciando reattiva l’interfaccia. Ratatui costruisce le schermate, mentre Crossterm si occupa dell’input e del terminale. SQLite conserva account e posizioni in un file e non richiede un server database separato. Le parti comunicano attraverso canali (`mpsc`, `watch`, `oneshot`). Hashing, operazioni SQLite e calcoli delle analisi vengono eseguiti fuori dai worker asincroni con `spawn_blocking`. Il database ha una connessione protetta da mutex: è una scelta semplice e adeguata alla scala didattica.

**Da ricordare:** SQLite: un file persistente, senza servizio esterno

**Codice o documenti di riferimento:** Cargo.toml; src/ui/mod.rs; src/storage.rs; documents/Manuale_Progettista.md

## Slide 5 — Account, sessioni e storico

**Obiettivo:** Ogni campione appartiene all’utente autenticato e alla sua sessione.

L’utente si registra con username e password (`C`) e poi effettua il login (`A`). Nel database non viene salvata la password in chiaro: viene conservato un hash Argon2id con salt casuale. Ogni account può avere una sola sessione attiva. Le posizioni sono collegate all’utente e alla sessione, così una riconnessione non crea un collegamento artificiale fra tragitti separati. Nel protocollo ogni richiesta ha un identificatore; le posizioni hanno anche un numero di sequenza per riconoscere duplicati e discontinuità. Il server conferma il campione dopo il salvataggio. Argon2 protegge le password archiviate, ma non cifra la rete: il trasporto di questa versione è TCP senza TLS, destinato alla dimostrazione locale o su rete didattica fidata.

**Da ricordare:** Conferma della posizione dopo il salvataggio

**Codice o documenti di riferimento:** src/storage.rs; src/protocol.rs; src/server/mod.rs

## Slide 6 — Simulazione e stati del veicolo

**Obiettivo:** Mettere in pausa il movimento non interrompe la telemetria.

Il file CSV contiene tempi relativi e coordinate. Il simulatore mantiene l’ultima posizione raggiunta fino alla riga successiva; dopo la fine del file resta nell’ultima posizione. Il client invia subito un campione al login e poi continua ogni trenta secondi, anche quando il percorso è messo in pausa con `P`. La prima posizione viene classificata come ferma. Un cambiamento delle coordinate produce subito lo stato in movimento. Per tornare fermo serve un campione invariato ricevuto dopo almeno centottanta secondi dall’ultimo cambiamento, con aggiornamenti regolari. Se invece mancano posizioni per novanta secondi, il server dichiara la sessione sconnessa. Questo timeout è una scelta progettuale, distinta dai valori imposti dalla traccia. I timer usano un orologio monotono (`Instant`): l’assenza di dati non viene interpretata come immobilità.

**Da ricordare:** Logout, rete interrotta o timeout di 90 s → Sconnesso

**Codice o documenti di riferimento:** src/scenario.rs; src/models.rs; src/client/mod.rs; src/server/mod.rs

## Slide 7 — Comunicare con la flotta

**Obiettivo:** Tre flussi di testo, gestiti dalle due TUI.

La messaggistica copre le tre direzioni richieste dalla traccia. Il client può scrivere al server (`M`). L’operatore può selezionare un utente della flotta e inviargli un messaggio diretto (`M`), oppure trasmettere un broadcast (`B`) a tutti gli utenti autenticati e connessi. Le interfacce mostrano mittente e contenuto. I messaggi restano in memoria, con un limite di trecento voci, perché la traccia non richiede uno storico persistente delle conversazioni. Il client riceve una conferma di ricezione dal server. Per i messaggi in uscita il server mostra quanti destinatari hanno il messaggio in coda.

**Da ricordare:** Conversazioni in memoria; nessuna consegna offline

**Codice o documenti di riferimento:** src/server/mod.rs; src/client/mod.rs; src/ui/server.rs; src/ui/client.rs

## Slide 8 — Dal percorso alle statistiche

**Obiettivo:** I risultati sono stime ricavate dai campioni, con i periodi mancanti separati.

Il server può analizzare il giorno corrente (`G`), la settimana corrente (`W`) oppure il mese corrente (`N`). La distanza fra coordinate consecutive viene stimata con la formula di Haversine. Per ciascun intervallo valido, coordinate diverse indicano movimento e coordinate uguali indicano pausa. La velocità media visualizzata usa il solo tempo di movimento. Nell’esempio didattico della slide, assumiamo due tratti da cento metri in trenta secondi ciascuno e una pausa di trenta secondi: otteniamo duecento metri, sessanta secondi di movimento, trenta secondi di pausa e dodici chilometri orari di media. Lo stato operativo e le statistiche hanno significati distinti: il primo attende tre minuti prima di dichiarare fermo un veicolo, mentre il report include anche le soste brevi osservate nei campioni. Le disconnessioni e le lacune interrompono i segmenti e il tempo senza dati viene riportato separatamente.

**Da ricordare:** Nessun segmento attraverso disconnessioni o dati mancanti

**Codice o documenti di riferimento:** src/analysis.rs; src/storage.rs; documents/Manuale_Progettista.md

## Slide 9 — Due interfacce interattive

**Obiettivo:** Tutte le operazioni principali sono accessibili da tastiera.

Le TUI sono parte dell’applicazione, non semplici schermate di log. Nel client si possono caricare il CSV (`F`), registrare (`C`) e autenticare (`A`) gli utenti, e avviare (`S`) o mettere in pausa (`P`) la simulazione. Si vedono anche la posizione, l’ultima conferma del server e il tempo al prossimo invio. Nel server si può selezionare un utente con le frecce `↑`/`↓`, leggere il suo stato, scrivere messaggi (`M`/`B`) e richiedere un’analisi (`G`/`W`/`N`, con `V` per alternare coordinate e intervalli). Le schermate sono navigabili con tastiera, i moduli validano i dati e le password vengono mascherate. Il codice gestisce il ridimensionamento e ripristina il terminale all’uscita.

**Da ricordare:** Moduli validati, password mascherate e aiuto contestuale

**Codice o documenti di riferimento:** src/ui/client.rs; src/ui/server.rs; src/ui/mod.rs; documents/Manuale_Utente.md

## Slide 10 — Verifiche e portabilità

**Obiettivo:** Verifiche automatiche su due livelli e portabilità multipiattaforma.

La suite di verifica comprende diciassette test superati: tredici test di modulo e interfaccia (`src/`) e quattro test integrati (`tests/system.rs`). Le prove integrate usano connessioni TCP reali e verificano più client, credenziali, messaggi, persistenza e disconnessioni. I test dei timer usano il tempo virtuale, quindi controllano soglie di trenta, novanta, centoventi e centottanta secondi senza doverle attendere ogni volta. Sono passati anche il controllo di formattazione (`cargo fmt`) e Clippy (`-D warnings`). Il progetto è stato compilato, testato ed eseguito su **due piattaforme distinte**: **macOS ARM64** e **Windows x86_64**, oltre a includere un workflow GitHub Actions per macOS e Linux Ubuntu.

**Da ricordare:** 17 test automatici; verificato su macOS ARM64 e Windows x86_64

**Codice o documenti di riferimento:** documents/Test_e_Benchmark.md; tests/system.rs; .github/workflows/rust.yml

## Slide 11 — Consumi e dimensioni misurati

**Obiettivo:** Misure reali del processo server su entrambe le piattaforme.

Il progetto misura il tempo CPU effettivo del processo (`cpu-time`), distinto dal semplice tempo trascorso. Ogni due minuti il server registra il consumo cumulativo e l’incremento rispetto alla misura precedente. La percentuale è calcolata dividendo il tempo CPU dell’intervallo per la durata reale dell’intervallo (`~120 s`), espressa rispetto a un core. Nelle prove documentate su macOS e Windows con due client connessi, il consumo si attesta tra lo `0,05%` e lo `0,21%` di un singolo core. I binari release pesano circa `2,53 MB` (server) e `1,26 MB` (client) su macOS ARM64, e `2,33 MB` (server) e `1,02 MB` (client) su Windows x86_64, includendo SQLite compilato dentro il server.

**Da ricordare:** Impatto CPU inferiore allo 0,21% di un core; SQLite incluso nel binario server

**Codice o documenti di riferimento:** documents/Test_e_Benchmark.md; documents/misure-cpu.jsonl; logs/server-cpu.jsonl; src/server/cpu.rs

## Slide 12 — Il percorso della dimostrazione

**Obiettivo:** Mostrare un flusso completo: accesso → tracciamento → messaggi → analisi.

La dimostrazione segue un flusso completo: avviamo il server e due client, accediamo con account diversi e osserviamo le posizioni. Mostriamo poi un messaggio diretto, un broadcast e l’analisi di un utente. Per non attendere in aula i tre minuti della soglia di arresto, la simulazione e il log CPU vanno avviati in anticipo: i valori dei timer non devono essere modificati. Il risultato del progetto è un sistema modulare che collega simulazione, monitoraggio e analisi attraverso due TUI.

**Da ricordare:** Flusso completo e limiti progettuali espliciti (campionamento a 30 s, TCP locale senza TLS)

**Codice o documenti di riferimento:** documents/Dimostrazione.md; documents/Manuale_Utente.md

## Demo pratica: sequenza breve

Preparare il server e due client prima dell’esposizione, seguendo [Dimostrazione.md](../Dimostrazione.md). Usare account diversi e gli scenari `milano.csv` e `fermo.csv`.

1. Mostrare nel server i due utenti e le loro coordinate.
2. Da un client premere `M` e inviare una breve segnalazione; mostrarla nel server (`2`).
3. Nel server selezionare un utente e premere `M` per rispondere; usare `B` per il broadcast.
4. Premere `G` per il report del giorno e `V` per gli intervalli: evidenziare distanza, movimento e pause.
5. Aprire la schermata `4` del server o il file CPU già prodotto.
6. Se resta tempo, effettuare il logout (`L`) di un client e mostrare lo stato sconnesso.

## Domande tecniche probabili

### Perché TCP e JSON?
TCP fornisce un flusso ordinato e bidirezionale. JSON è leggibile e facilita debugging e documentazione. TCP non conserva i confini dei messaggi: per questo il protocollo usa un JSON per riga e un lettore (`JsonReader`) che gestisce frammenti, più frame nello stesso buffer e cancellazioni in `tokio::select!`.

### Perché SQLite?
Account e storico devono sopravvivere al riavvio. SQLite mantiene i dati in un file locale e riduce la configurazione necessaria per la consegna. L'accesso è serializzato tramite `Mutex<Connection>` in `spawn_blocking`, adeguato alla scala del progetto.

### Perché asincrono?
Il server deve gestire più connessioni e timer mentre l’operatore usa la TUI. Le attività asincrone possono attendere la rete senza bloccare tutta l’applicazione. Lavori bloccanti come SQLite, Argon2id e il calcolo dei report vengono eseguiti con `spawn_blocking`.

### Come si misura il tempo?
Le scadenze operative usano `tokio::time::Instant`, un orologio monotono. Lo storico usa timestamp UTC assegnati dal server. I periodi di calendario (`G`, `W`, `N`) vengono costruiti nel fuso locale del server; la settimana parte da lunedì.

### Una pausa inferiore a tre minuti viene ignorata?
No, nel report gli intervalli con coordinate uguali sono stimati come pause, anche se brevi. I tre minuti riguardano il passaggio dello stato operativo da `In movimento` a `Fermo`. Questa distinzione è una convenzione esplicita del progetto.

### Cosa succede quando manca la connessione?
La chiusura del socket o il timeout a 90 s fanno diventare l’utente `Sconnesso`. Il client sospende il simulatore e permette una riconnessione manuale con `R` e un nuovo login (`A`). Lo storico non viene completato con posizioni inventate; i segmenti non attraversano sessioni diverse, sequenze mancanti o intervalli superiori a 90 s.

### Che cosa significa velocità media?
Nel report è distanza totale divisa per il tempo stimato in movimento, convertita in km/h (`distanza_m / tempo_movimento_s * 3.6`). Le pause sono escluse dal denominatore.

### Le password e i messaggi sono protetti?
Le password archiviate sono hash Argon2id con salt casuale e le query SQLite sono parametrizzate. Il trasporto TCP non usa TLS ed è destinato alla dimostrazione locale o su rete didattica fidata.

### Il progetto è stato verificato su due piattaforme?
Sì: il progetto è stato compilato in modalità release, testato ed eseguito sia su **macOS ARM64** sia su **Windows x86_64**, oltre a disporre di un workflow CI per Linux Ubuntu.
