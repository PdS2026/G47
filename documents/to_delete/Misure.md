# Misure e stato delle verifiche

## Ambienti verificati

1. **macOS ARM64**:
   - macOS 14.4, build 23E214, architettura ARM64;
   - `rustc 1.93.1` / `Cargo 1.93.1`;
2. **Windows x86_64**:
   - Windows 11 (NT 10.0.26300), architettura x86_64;
   - `rustc 1.94.0` / `Cargo 1.94.0`;
- Profilo release comune: `opt-level = "s"`, LTO thin, una codegen unit, simboli rimossi.

## Dimensioni degli eseguibili

Le dimensioni sono rilevate sui binari release, senza includere database,
scenari, log o toolchain. SQLite è incorporato nel server.

| Eseguibile | macOS ARM64 (Byte) | Windows x86_64 (Byte) |
|---|---:|---:|
| Server | 2 530 096 | 2 329 088 |
| Client | 1 261 120 | 1 017 856 |

## Tempo CPU del server

### Sessione su macOS ARM64 (`documents/misure-cpu.jsonl`)

La prova interattiva ha usato il server e due client: uno con `milano.csv`, uno
con `fermo.csv`. Durante la prova sono stati eseguiti registrazione, login,
invio client→server, broadcast, messaggio diretto e analisi del giorno corrente.

| Ora UTC | Intervallo reale (s) | CPU nell'intervallo (s) | CPU cumulativa (s) | % di un core | Client al campione |
|---|---:|---:|---:|---:|---:|
| 14:53:03 | 120,0095 | 0,068151 | 0,068151 | 0,05679 | 0 |
| 14:55:03 | 119,9999 | 0,150222 | 0,218373 | 0,12519 | 2 |
| 14:57:03 | 120,0000 | 0,054623 | 0,272996 | 0,04552 | 2 |
| 14:59:03 | 120,0005 | 0,065832 | 0,338828 | 0,05486 | 2 |

### Sessione su Windows x86_64 (`logs/server-cpu.jsonl`)

| Ora UTC | Intervallo reale (s) | CPU nell'intervallo (s) | CPU cumulativa (s) | % di un core | Client al campione |
|---|---:|---:|---:|---:|---:|
| 19:30:01 | 120,0054 | 0,078125 | 0,078125 | 0,06510 | 0 |
| 19:32:01 | 120,0090 | 0,031250 | 0,109375 | 0,02604 | 0 |
| 19:34:01 | 119,9881 | 0,250000 | 0,359375 | 0,20835 | 2 |

I record originali sono conservati in [misure-cpu.jsonl](misure-cpu.jsonl) e in
`logs/server-cpu.jsonl`. Il processo misurato include la TUI del server, ma non i
processi client.

## Verifiche automatiche

Sono passati **17 test**: 13 test di modulo/TUI e quattro test integrati.
Sono passati anche `cargo fmt --check` e Clippy con `-D warnings`.

Le prove integrate verificano più connessioni, autenticazione, unicità della
sessione, messaggi diretti e broadcast, esclusione degli utenti non autenticati,
salvataggio e riapertura dello storico, timeout a 90 secondi, invio a 30 secondi
durante una pausa, arresto del movimento a 180 secondi e log CPU a 120 secondi.

## Piattaforme

| Piattaforma | Stato |
|---|---|
| macOS ARM64 | Compilazione release, test automatici e prova interattiva eseguiti |
| Windows x86_64 | Compilazione release, test automatici e prova interattiva eseguiti |
| Linux | Workflow Ubuntu predisposto in `.github/workflows/rust.yml` |

La procedura manuale completa è descritta in [Dimostrazione.md](Dimostrazione.md)
e nel [Manuale Utente](Manuale_Utente.md).
