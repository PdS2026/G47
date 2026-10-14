# Misure e stato delle verifiche

Data della verifica: **14 ottobre 2026**.

## Ambiente

- macOS 14.4, build 23E214, architettura ARM64;
- `rustc 1.93.1 (01f6ddf75 2026-02-11)`;
- Cargo 1.93.1;
- profilo release: `opt-level = "s"`, LTO thin, una codegen unit, simboli rimossi;
- TUI su terminali da 110 colonne e 32 righe.

## Dimensioni degli eseguibili

Le dimensioni vengono rilevate con `wc -c` sui binari release, senza includere
database, scenari, log o toolchain. SQLite è incorporato nel server.

| Eseguibile macOS ARM64 | Byte |
|---|---:|
| Server | 2 530 096 |
| Client | 1 261 120 |

La compilazione release finale è stata completata con successo. Per confronto
con il peso effettivo del progetto, i file di sviluppo e le dipendenze nella
cartella `target` non fanno parte degli eseguibili da distribuire.

## Tempo CPU del server

La prova interattiva ha usato il server sulla porta locale 17878 e due client:
uno con `milano.csv`, uno con `fermo.csv`. Durante la prova sono stati eseguiti
registrazione, login, invio client→server, broadcast, messaggio diretto e analisi
del giorno corrente. I numeri seguenti sono misure preliminari della sessione,
non un benchmark di carico: altre compilazioni erano in corso sulla macchina.

| Ora UTC | Intervallo reale (s) | CPU nell'intervallo (s) | CPU cumulativa (s) | % di un core | Client al campione |
|---|---:|---:|---:|---:|---:|
| 14:53:03 | 120,0095 | 0,068151 | 0,068151 | 0,05679 | 0 |
| 14:55:03 | 119,9999 | 0,150222 | 0,218373 | 0,12519 | 2 |
| 14:57:03 | 120,0000 | 0,054623 | 0,272996 | 0,04552 | 2 |
| 14:59:03 | 120,0005 | 0,065832 | 0,338828 | 0,05486 | 2 |

La prima finestra comprende l'avvio; le successive comprendono anche le
operazioni interattive. Il numero di client è quello presente al momento della
rilevazione, non il numero mantenuto per tutta la finestra. Gli intervalli
confermano la scrittura ogni due minuti, entro la tolleranza dello scheduler.

I record originali sono conservati in [misure-cpu.jsonl](misure-cpu.jsonl).
Il processo misurato include la TUI del server, ma non i processi client.

## Verifiche automatiche

Su macOS sono passati **17 test**: 13 test di modulo/TUI e quattro test integrati.
Sono passati anche `cargo fmt --check` e Clippy con `-D warnings`.

Le prove integrate verificano più connessioni, autenticazione, unicità della
sessione, messaggi diretti e broadcast, esclusione degli utenti non autenticati,
salvataggio e riapertura dello storico, timeout a 90 secondi, invio a 30 secondi
durante una pausa, arresto del movimento a 180 secondi e log CPU a 120 secondi.

I timer sono verificati con tempo virtuale; le quattro misure CPU sopra sono
invece state raccolte in tempo reale. Per i test di rete è stato necessario
permettere i socket locali al di fuori del sandbox dello strumento di sviluppo.

Gli artefatti di verifica sono stati spostati in `/private/tmp/georuggine-target`
per evitare attese su file iCloud non residenti nella cartella Desktop.
Questa scelta non modifica il progetto né i comandi ordinari di compilazione.

## Piattaforme

| Piattaforma | Stato |
|---|---|
| macOS ARM64 | Test automatici e prova interattiva eseguiti |
| Linux | Workflow Ubuntu predisposto; non eseguito in questa sessione |

L'implementazione usa dipendenze compatibili con entrambe le piattaforme e
nessuna API applicativa esclusiva di macOS. Per completare la verifica del
requisito multipiattaforma occorre eseguire il workflow e la dimostrazione su
Linux: non viene dichiarata come eseguita una prova non disponibile in questo
ambiente. La procedura manuale è in [Dimostrazione.md](Dimostrazione.md).
