# Struttura della presentazione GeoRuggine

Presentazione: [GeoRuggine.pptx](GeoRuggine.pptx). Spiegazione: [Spiegazione.md](Spiegazione.md).

Formato 16:9, 12 slide modificabili. Durata indicativa: 10–12 minuti, esclusa una demo facoltativa di 2 minuti. Le note del relatore sono già incluse nel PowerPoint.

Il materiale segue il progetto esistente. I risultati dei test e le misure si riferiscono al 14 ottobre 2026; non sono stati rieseguiti per preparare queste slide. La prova Linux risulta ancora da completare nella documentazione consultata.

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

**Riferimenti:** Cargo.toml; src/ui/mod.rs; src/storage.rs; documents/Relazione.md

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

- Giorno, settimana, mese e date personalizzate
- Tragitto ordinato e distanza geografica con Haversine
- Coordinate diverse: movimento; uguali: pausa
- Velocità media = distanza / tempo in movimento
- Nessun segmento attraverso disconnessioni o dati mancanti

**Visuale:** Esempio didattico A → B → B → C e quattro indicatori di risultato.

**Riferimenti:** src/analysis.rs; src/storage.rs; documents/Relazione.md

### 9. Due interfacce interattive

**Messaggio centrale:** Tutte le operazioni principali sono accessibili da tastiera.

- Client: registrazione, login, CSV, avvio e pausa
- Client: stato, prossima posizione e conversazione
- Server: flotta, selezione utente e messaggi
- Server: report temporali, percorso, eventi e CPU
- Moduli validati, password mascherate e aiuto contestuale

**Visuale:** Due colonne di funzioni reali: TUI client e TUI server; nessuno screenshot simulato.

**Riferimenti:** src/ui/client.rs; src/ui/server.rs; src/ui/mod.rs; README.md

### 10. Verifiche e portabilità

**Messaggio centrale:** Distinguere sempre le verifiche eseguite da quelle predisposte.

- 17 test documentati: 13 di modulo/TUI + 4 integrati
- Autenticazione, più client, messaggi e persistenza
- Stati, timer, CSV, protocollo e analisi
- Formattazione e Clippy senza errori nella verifica del 14/10
- macOS verificato; workflow Linux predisposto, da eseguire

**Visuale:** Numero 17 in evidenza; aree dei test e due righe macOS/Linux.

**Riferimenti:** documents/Misure.md; tests/system.rs; .github/workflows/rust.yml

### 11. Consumi e dimensioni misurati

**Messaggio centrale:** Misure reali del processo server, con condizioni e limiti dichiarati.

- Server macOS ARM64: 2 530 096 byte
- Client macOS ARM64: 1 261 120 byte
- Log CPU ogni 120 s: tempo cumulativo e incremento
- Tre finestre con 2 client al campione: circa 0,0455%–0,1252% di un core
- Prova preliminare, non un benchmark di carico

**Visuale:** Due riquadri per i byte dei binari e tabella delle tre finestre con due client al campione.

**Riferimenti:** documents/Misure.md; documents/misure-cpu.jsonl; src/server/cpu.rs; Cargo.toml

### 12. Il percorso della dimostrazione

**Messaggio centrale:** Mostrare un flusso completo: accesso → tracciamento → messaggi → analisi.

- Avviare un server e due client con scenari diversi
- Registrarsi, accedere e osservare gli stati
- Inviare un messaggio diretto e un broadcast
- Aprire il report e mostrare il log CPU
- Limiti dichiarati: campionamento, TCP senza TLS, prova Linux da completare

**Visuale:** Quattro passaggi numerati con una nota per preparare in anticipo le pause.

**Riferimenti:** documents/Dimostrazione.md; README.md

## Prima dell’esposizione

- Aggiungere in copertina i nomi dei componenti, il corso e il docente, se richiesti.
- Aprire il PPTX in PowerPoint o Keynote e controllare il rendering sul computer dell’aula.
- Se sono disponibili nuove verifiche Linux o nuove misure, aggiornare le slide 10 e 11 insieme ai documenti di origine.
- Per mostrare le TUI reali si può passare alla demo dalla slide 9 o dalla slide 12; i riquadri della slide 9 sono un riepilogo delle funzioni, non screenshot.
- Avviare il server e i percorsi alcuni minuti prima della demo; non accorciare i timer previsti dalla traccia.
- In una versione breve di 7–8 minuti, sintetizzare le slide 4 e 5 e limitare la demo a messaggi e report.
