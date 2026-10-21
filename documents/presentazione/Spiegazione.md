# GeoRuggine — Spiegazione per l’esposizione

Questo file accompagna le 12 slide di [GeoRuggine.pptx](GeoRuggine.pptx). È pensato come traccia orale: sulle slide compaiono i concetti essenziali; qui sono spiegati i collegamenti e le scelte progettuali. Lo stesso discorso è incluso nelle note del relatore del PowerPoint.

Durata indicativa: 10–12 minuti, più una breve demo facoltativa. Le misure citate sono quelle documentate il 14 ottobre 2026. Non dichiarare verificata la piattaforma Linux finché non viene eseguita e documentata la relativa prova.

## Slide 1 — GeoRuggine

**Obiettivo:** Monitorare una flotta simulata con due applicazioni Rust e due TUI.

GeoRuggine è un progetto universitario per simulare e monitorare una flotta di veicoli. Ogni client rappresenta un veicolo associato a un account; il server raccoglie le posizioni e permette all’operatore di consultare la flotta. Il progetto combina tre funzioni: tracciamento, comunicazione e analisi degli spostamenti. Sia il server sia il client si usano attraverso un’interfaccia interattiva nel terminale, realizzata con Ratatui.

**Da ricordare:** Interfacce terminali Ratatui per entrambi gli eseguibili

**Codice o documenti di riferimento:** README.md; documents/Progetto.md

## Slide 2 — Dalla traccia ai requisiti

**Obiettivo:** Le funzionalità sono guidate dalla traccia e da tre intervalli precisi.

La traccia richiede un sistema distribuito con più utenti, registrazione e autenticazione. Ogni client deve inviare la posizione ogni trenta secondi. Il server deve distinguere utenti sconnessi, fermi e in movimento; per dichiarare fermo un veicolo precedentemente in movimento deve attendere almeno tre minuti senza cambiamenti delle coordinate. Deve inoltre scrivere un log del tempo CPU ogni due minuti. Completano i requisiti i messaggi diretti e broadcast, le analisi su intervalli temporali, la portabilità su almeno due piattaforme e l’indicazione del peso degli eseguibili. La soluzione è stata dimensionata su queste richieste, scegliendo una sola modalità di simulazione da CSV.

**Da ricordare:** Esecuzione su almeno due piattaforme e dimensione dei binari nel report

**Codice o documenti di riferimento:** documents/Progetto.md; src/models.rs

## Slide 3 — Un server, più veicoli

**Obiettivo:** Il server decide lo stato della flotta e conserva lo storico.

L’architettura comprende un server centrale e più client. Il client riproduce il percorso simulato e invia i campioni, ma è il server a stabilire lo stato del veicolo. Questo evita che ogni client applichi regole diverse. Il server salva lo storico in SQLite e rende disponibili le analisi alla propria TUI. La comunicazione usa una connessione TCP bidirezionale: sullo stesso collegamento passano posizioni, risposte e messaggi di testo. Il codice è organizzato in un unico package Cargo con una libreria condivisa e due binari. I moduli separano dominio, protocollo, simulazione, persistenza, analisi e interfacce, mantenendo una struttura leggibile per un progetto universitario.

**Da ricordare:** SQLite: account, sessioni e posizioni

**Codice o documenti di riferimento:** src/lib.rs; src/server/mod.rs; src/client/mod.rs; src/storage.rs

## Slide 4 — Scelte tecniche essenziali

**Obiettivo:** Ogni tecnologia risolve una necessità concreta del progetto.

Rust è il linguaggio imposto dalla traccia e permette di modellare in modo esplicito stati, messaggi e risultati delle operazioni. Tokio gestisce le connessioni contemporanee e i timer, lasciando reattiva l’interfaccia. Ratatui costruisce le schermate, mentre Crossterm si occupa dell’input e del terminale. SQLite conserva account e posizioni in un file e non richiede un server database separato. Le parti comunicano attraverso canali. Hashing, operazioni SQLite e calcoli delle analisi vengono eseguiti fuori dai worker asincroni con spawn_blocking. Il database ha una connessione protetta da mutex: è una scelta semplice e adeguata alla scala didattica, non una soluzione pensata per una flotta industriale.

**Da ricordare:** SQLite: un file persistente, senza servizio esterno

**Codice o documenti di riferimento:** Cargo.toml; src/ui/mod.rs; src/storage.rs; documents/Relazione.md

## Slide 5 — Account, sessioni e storico

**Obiettivo:** Ogni campione appartiene all’utente autenticato e alla sua sessione.

L’utente si registra con username e password e poi effettua il login. Nel database non viene salvata la password in chiaro: viene conservato un hash Argon2id con salt casuale. Ogni account può avere una sola sessione attiva. Le posizioni sono collegate all’utente e alla sessione, così una riconnessione non crea un collegamento artificiale fra tragitti separati. Nel protocollo ogni richiesta ha un identificatore; le posizioni hanno anche un numero di sequenza per riconoscere duplicati e discontinuità. Il server conferma il campione dopo il salvataggio. Argon2 protegge le password archiviate, ma non cifra la rete: il trasporto di questa versione è TCP senza TLS, destinato alla dimostrazione locale o su rete didattica fidata.

**Da ricordare:** Conferma della posizione dopo il salvataggio

**Codice o documenti di riferimento:** src/storage.rs; src/protocol.rs; src/server/mod.rs

## Slide 6 — Simulazione e stati del veicolo

**Obiettivo:** Mettere in pausa il movimento non interrompe la telemetria.

Il file CSV contiene tempi relativi e coordinate. Il simulatore mantiene l’ultima posizione raggiunta fino alla riga successiva; dopo la fine del file resta nell’ultima posizione. Il client invia subito un campione al login e poi continua ogni trenta secondi, anche quando il percorso è in pausa. La prima posizione viene classificata come ferma. Un cambiamento delle coordinate produce subito lo stato in movimento. Per tornare fermo serve un campione invariato ricevuto dopo almeno centottanta secondi dall’ultimo cambiamento, con aggiornamenti regolari. Se invece mancano posizioni per novanta secondi, il server dichiara la sessione sconnessa. Questo timeout è una scelta progettuale, distinta dai valori imposti dalla traccia. I timer usano un orologio monotono: l’assenza di dati non viene interpretata come immobilità.

**Da ricordare:** Logout, rete interrotta o timeout di 90 s → Sconnesso

**Codice o documenti di riferimento:** src/scenario.rs; src/models.rs; src/client/mod.rs; src/server/mod.rs

## Slide 7 — Comunicare con la flotta

**Obiettivo:** Tre flussi di testo, gestiti dalle due TUI.

La messaggistica copre le tre direzioni richieste dalla traccia. Il client può scrivere al server. L’operatore può selezionare un utente della flotta e inviargli un messaggio diretto, oppure trasmettere un broadcast a tutti gli utenti autenticati e connessi. Le interfacce mostrano mittente e contenuto. I messaggi restano in memoria, con un limite di trecento voci, perché la traccia non richiede uno storico persistente delle conversazioni. Il client riceve una conferma di ricezione dal server. Per i messaggi in uscita il server mostra quanti destinatari hanno il messaggio in coda; questa indicazione non è una ricevuta di lettura e non offre una garanzia di consegna se la connessione si interrompe.

**Da ricordare:** Conversazioni in memoria; nessuna consegna offline

**Codice o documenti di riferimento:** src/server/mod.rs; src/client/mod.rs; src/ui/server.rs; src/ui/client.rs

## Slide 8 — Dal percorso alle statistiche

**Obiettivo:** I risultati sono stime ricavate dai campioni, con i periodi mancanti separati.

Il server può analizzare il giorno corrente, la settimana, il mese oppure un intervallo personalizzato. La distanza fra coordinate consecutive viene stimata con la formula di Haversine. Per ciascun intervallo valido, coordinate diverse indicano movimento e coordinate uguali indicano pausa. La velocità media visualizzata usa il solo tempo di movimento. Nell’esempio didattico della slide, assumiamo due tratti da cento metri in trenta secondi ciascuno e una pausa di trenta secondi: otteniamo duecento metri, sessanta secondi di movimento, trenta secondi di pausa e dodici chilometri orari di media. Questo esempio non è una misura del CSV reale. Lo stato operativo e le statistiche hanno significati distinti: il primo attende tre minuti prima di dichiarare fermo un veicolo, mentre il report include anche le soste brevi osservate nei campioni. Le disconnessioni e le lacune interrompono i segmenti e il tempo senza dati viene riportato separatamente.

**Da ricordare:** Nessun segmento attraverso disconnessioni o dati mancanti

**Codice o documenti di riferimento:** src/analysis.rs; src/storage.rs; documents/Relazione.md

## Slide 9 — Due interfacce interattive

**Obiettivo:** Tutte le operazioni principali sono accessibili da tastiera.

Le TUI sono parte dell’applicazione, non semplici schermate di log. Nel client si possono registrare e autenticare gli utenti, caricare il CSV e avviare o sospendere la simulazione. Si vedono anche la posizione, l’ultima conferma del server e il tempo al prossimo invio. Nel server si può selezionare un utente, leggere il suo stato, scrivere messaggi e richiedere un’analisi. Le schermate sono navigabili con tastiera, i moduli validano i dati e le password vengono mascherate. Il codice gestisce il ridimensionamento e ripristina il terminale all’uscita. Le funzioni visualizzate sono separate dalla logica di rete, così input e aggiornamenti della flotta restano utilizzabili durante le operazioni asincrone.

**Da ricordare:** Moduli validati, password mascherate e aiuto contestuale

**Codice o documenti di riferimento:** src/ui/client.rs; src/ui/server.rs; src/ui/mod.rs; README.md

## Slide 10 — Verifiche e portabilità

**Obiettivo:** Distinguere sempre le verifiche eseguite da quelle predisposte.

La verifica documentata del quattordici ottobre comprende diciassette test superati: tredici test di modulo e interfaccia e quattro test integrati. Le prove integrate usano connessioni TCP reali e verificano più client, credenziali, messaggi, persistenza e disconnessioni. I test dei timer usano il tempo virtuale, quindi controllano soglie di trenta, novanta, centoventi e centottanta secondi senza doverle attendere ogni volta. Sono passati anche il controllo di formattazione e Clippy. Per la portabilità bisogna essere precisi: macOS è stato verificato; è presente un workflow per macOS e Ubuntu, ma nei documenti la prova Linux risulta ancora da eseguire. Il requisito delle due piattaforme richiede quindi di completare quella verifica prima di dichiararlo pienamente validato.

**Da ricordare:** macOS verificato; workflow Linux predisposto, da eseguire

**Codice o documenti di riferimento:** documents/Misure.md; tests/system.rs; .github/workflows/rust.yml

## Slide 11 — Consumi e dimensioni misurati

**Obiettivo:** Misure reali del processo server, con condizioni e limiti dichiarati.

Il progetto misura il tempo CPU, che è diverso dal semplice tempo trascorso. Ogni due minuti il server registra il consumo cumulativo e l’incremento rispetto alla misura precedente. La percentuale è calcolata dividendo il tempo CPU dell’intervallo per la durata reale dell’intervallo; è espressa rispetto a un core e può superare cento con più thread. Nella prova documentata sono state raccolte quattro finestre reali; la slide mostra le tre che avevano due client connessi al momento della rilevazione. I valori sono piccoli, ma vanno letti come misure preliminari: erano in corso altre compilazioni e non si tratta di uno stress test. I binari release macOS ARM64 pesano rispettivamente circa 2,53 e 1,26 megabyte decimali. Queste dimensioni riguardano gli eseguibili, senza database, log e toolchain.

**Da ricordare:** Prova preliminare, non un benchmark di carico

**Codice o documenti di riferimento:** documents/Misure.md; documents/misure-cpu.jsonl; src/server/cpu.rs; Cargo.toml

## Slide 12 — Il percorso della dimostrazione

**Obiettivo:** Mostrare un flusso completo: accesso → tracciamento → messaggi → analisi.

La dimostrazione segue un flusso completo: avviamo il server e due client, accediamo con account diversi e osserviamo le posizioni. Mostriamo poi un messaggio diretto, un broadcast e l’analisi di un utente. Per non attendere in aula i tre minuti della soglia di arresto, la simulazione e il log CPU vanno avviati in anticipo: i valori dei timer non devono essere modificati. Il risultato del progetto è un sistema modulare che collega simulazione, monitoraggio e analisi attraverso due TUI. Rimangono espliciti i limiti del campionamento e il perimetro didattico del trasporto; prima della consegna va completata la verifica su Linux. A questo punto possiamo passare alla dimostrazione oppure alle domande.

**Da ricordare:** Limiti dichiarati: campionamento, TCP senza TLS, prova Linux da completare

**Codice o documenti di riferimento:** documents/Dimostrazione.md; README.md

## Demo pratica: sequenza breve

Preparare il server e due client prima dell’esposizione, seguendo [Dimostrazione.md](../Dimostrazione.md). Usare account diversi e gli scenari `milano.csv` e `fermo.csv`. Il percorso Milano contiene una pausa e una ripartenza; occorrono alcuni minuti reali perché si manifesti la soglia dei tre minuti.

1. Mostrare nel server i due utenti e le loro coordinate.
2. Da un client premere M e inviare una breve segnalazione; mostrarla nel server.
3. Nel server selezionare un utente e premere M per rispondere; usare B per il broadcast.
4. Premere G per il report del giorno e V per gli intervalli: evidenziare distanza, movimento e pause.
5. Aprire la schermata 4 del server o il file CPU già prodotto. Il primo record richiede 120 secondi reali.
6. Se resta tempo, effettuare il logout di un client e mostrare lo stato sconnesso.

Non presentare il salto al momento della ripartenza del CSV come navigazione stradale reale: il progetto riproduce coordinate simulate. Se la demo non è possibile, spiegare il flusso con le slide 6–9 e usare i risultati documentati.

## Domande tecniche probabili

### Perché TCP e JSON?
TCP fornisce un flusso ordinato e bidirezionale. JSON è leggibile e facilita debugging e documentazione. TCP non conserva i confini dei messaggi: per questo il protocollo usa un JSON per riga e un lettore che gestisce frammenti e più frame nello stesso buffer.

### Perché SQLite?
Account e storico devono sopravvivere al riavvio. SQLite mantiene i dati in un file e riduce la configurazione necessaria per la consegna. Il limite è che la connessione è serializzata: è adeguato a questo progetto, ma non dimostra scalabilità industriale.

### Perché asincrono?
Il server deve gestire più connessioni e timer mentre l’operatore usa la TUI. Le attività asincrone possono attendere la rete senza bloccare tutta l’applicazione. Lavori bloccanti come SQLite e Argon2 vengono eseguiti con spawn_blocking. Asincrono non significa che ogni operazione sia automaticamente parallela o priva di contesa.

### Come si misura il tempo?
Le scadenze operative usano Instant, un orologio monotono. Lo storico usa timestamp UTC assegnati dal server. I periodi di calendario vengono costruiti nel fuso locale del server; la settimana parte da lunedì. Sono responsabilità diverse: misurare una durata e identificare un istante nel calendario.

### Una pausa inferiore a tre minuti viene ignorata?
No, nel report gli intervalli con coordinate uguali sono stimati come pause, anche se brevi. I tre minuti riguardano il passaggio dello stato operativo da InMovimento a Fermo. Questa distinzione è una convenzione esplicita del progetto, non un errore di calcolo.

### Cosa succede quando manca la connessione?
La chiusura del socket o il timeout fanno diventare l’utente sconnesso. Il client sospende il simulatore e permette una riconnessione manuale con R e un nuovo login. Lo storico non viene completato con posizioni inventate; i segmenti non attraversano sessioni diverse, sequenze mancanti o intervalli troppo lunghi.

### Che cosa significa velocità media?
Nel report è distanza totale divisa per il tempo stimato in movimento, convertita in km/h. Le pause sono escluse dal denominatore. Con 200 m percorsi in 60 s di movimento si ottengono 12 km/h; includendo anche 30 s di pausa si otterrebbe una media complessiva diversa, pari a 8 km/h. La slide usa la prima definizione, come il codice.

### Quanto è accurato il tragitto?
È una stima dai campioni ogni 30 secondi. Haversine approssima la distanza sulla superficie di una sfera, non la lunghezza di una strada. Fra campioni si assume un comportamento uniforme per ritagliare i segmenti ai confini del report. Uno spostamento con ritorno alla stessa coordinata fra due campioni può non essere rilevato.

### Le password e i messaggi sono protetti?
Le password archiviate sono hash Argon2id con salt e le query SQLite sono parametrizzate. Il trasporto TCP di questa versione non usa TLS: hashing e cifratura della connessione sono problemi distinti. L’applicazione è destinata alla dimostrazione locale o a una rete didattica fidata.

### Il progetto è stato verificato su due piattaforme?
La documentazione disponibile registra le prove su macOS ARM64 e un workflow predisposto per macOS/Ubuntu. Non contiene una prova Linux eseguita. Per soddisfare pienamente la verifica richiesta dalla traccia bisogna completarla e aggiornare questa risposta: predisporre la CI non equivale a osservare un’esecuzione riuscita.

### Cosa dimostrano i dati CPU?
Dimostrano che il server produce periodicamente misure del proprio processo e descrivono il consumo osservato in quella prova con due client. Non dimostrano prestazioni garantite con centinaia di veicoli. Il tempo CPU include la TUI server e i suoi thread, ma non i processi client; la percentuale è riferita a un core.

## Piccolo glossario

| Termine | Significato nel progetto |
|---|---|
| TUI | Interfaccia interattiva nel terminale. |
| Telemetria | Invio periodico delle coordinate simulate. |
| Broadcast | Messaggio del server a tutti gli utenti autenticati e connessi. |
| Sessione | Collegamento autenticato di un account, distinto dai collegamenti successivi. |
| Hash con salt | Verifica della password senza conservarne il testo in chiaro. |
| mpsc / watch / oneshot | Canali per comandi, stato corrente e singoli risultati asincroni. |
| Tempo CPU | Tempo di elaborazione usato dal processo, distinto dal tempo trascorso. |

## Documenti usati per preparare il materiale

- [Traccia originale](../Progetto.md)
- [Relazione tecnica](../Relazione.md)
- [Misure e verifiche](../Misure.md)
- [Procedura di dimostrazione](../Dimostrazione.md)
- [README](../../README.md)
