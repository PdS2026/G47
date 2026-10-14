# Requisiti Funzionali — GeoRuggine

> Estratti dalla traccia del Progetto 2.1: *Georuggine: sistema di geolocalizzazione per una flotta di veicoli*

---

## Riepilogo

| Codice | Argomento |
|--------|-----------|
| **RF1** | Registrazione utente |
| **RF2** | Autenticazione (login) |
| **RF3** | Trasmissione periodica posizione (ogni 30s) |
| **RF4** | Strategie di simulazione GPS |
| **RF5** | Gestione stati (Disconnesso / Fermo / In Movimento) |
| **RF6** | Analisi del movimento lato server (distanza, velocità, durate) |
| **RF7** | Comunicazione server → client (broadcast e diretta) |
| **RF8** | Comunicazione client → server |
| **RF9** | Logging CPU ogni 2 minuti |
| **RF10** | Multipiattaforma e ottimizzazione dimensione eseguibile |

---

## RF1 — Registrazione utente

- **RF1.1** Il sistema deve permettere a un nuovo utente di registrarsi fornendo un nome account e una password.
- **RF1.2** Il server deve memorizzare le credenziali degli utenti registrati in modo persistente (es. file `accounts.json`).
- **RF1.3** La registrazione di un utente con un nome già esistente deve essere rifiutata con un messaggio di errore.

---

## RF2 — Autenticazione utente

- **RF2.1** Un utente già registrato deve poter effettuare il login fornendo nome account e password.
- **RF2.2** In caso di credenziali corrette, il server deve restituire un identificativo univoco di sessione (`user_id`).
- **RF2.3** In caso di credenziali errate (password sbagliata o utente inesistente), il server deve restituire un messaggio di errore appropriato.

---

## RF3 — Trasmissione periodica della posizione

- **RF3.1** Ogni client, dopo aver effettuato il login, deve inviare periodicamente la propria posizione geografica al server.
- **RF3.2** L'invio deve avvenire con cadenza di **30 secondi**.
- **RF3.3** Ogni aggiornamento di posizione deve includere: l'identificativo utente, le coordinate geografiche (latitudine e longitudine) e un timestamp.

---

## RF4 — Simulazione del movimento (emulazione GPS)

Il movimento dei veicoli deve essere simulato tramite almeno una delle seguenti strategie:

- **RF4.1** Lettura di un file contenente una sequenza di coordinate e relative marche temporali.
- **RF4.2** Definizione di un punto di partenza e un punto di arrivo, con eventuali soste intermedie.
- **RF4.3** Generazione pseudo-casuale delle coordinate (random walk).
- **RF4.4** Inserimento manuale delle coordinate da parte dell'utente tramite interfaccia a riga di comando.

---

## RF5 — Gestione degli stati dell'utente

- **RF5.1** Il sistema deve tracciare lo stato di ciascun utente connesso. Gli stati possibili sono: **Disconnesso**, **Fermo**, **In Movimento**.
- **RF5.2** La transizione da *Fermo* a *In Movimento* deve avvenire quando il server rileva una variazione significativa delle coordinate rispetto all'ultimo aggiornamento ricevuto.
- **RF5.3** La transizione da *In Movimento* a *Fermo* deve avvenire quando, per almeno **3 minuti consecutivi**, la posizione dell'utente non varia.
- **RF5.4** Alla disconnessione di un client, il suo stato deve essere impostato a *Disconnesso*.

---

## RF6 — Analisi del movimento lato server

Il server deve essere in grado di calcolare, per un singolo utente, le seguenti metriche di percorso:

- **RF6.1** **Distanza totale** percorsa (in km).
- **RF6.2** **Velocità media** di spostamento (in km/h).
- **RF6.3** **Durata complessiva del movimento** (tempo trascorso in stato *In Movimento*).
- **RF6.4** **Durata totale delle pause** (tempo trascorso in stato *Fermo*).
- **RF6.5** L'analisi deve essere calcolabile su **intervalli temporali configurabili**:
  - Giorno corrente
  - Settimana corrente
  - Mese corrente
  - Tutto lo storico disponibile

---

## RF7 — Comunicazione server → client

- **RF7.1** Il server deve poter inviare un messaggio testuale **in broadcast** a tutti i client attualmente connessi.
- **RF7.2** Il server deve poter inviare un messaggio testuale **diretto** a uno specifico client, identificato dal suo nome utente.
- **RF7.3** Il server deve supportare questi comandi dalla propria console:
  - `/msg <utente> <testo>` — messaggio diretto a un utente
  - Qualsiasi altro testo — messaggio broadcast a tutti i client
  - `/stats <utente> [giorno|settimana|mese|all]` — visualizzazione delle statistiche di movimento di un utente

---

## RF8 — Comunicazione client → server

- **RF8.1** Ogni client deve poter inviare messaggi testuali al server dalla propria console.
- **RF8.2** I messaggi inviati dal client devono essere visualizzati sul terminale del server, con indicazione del mittente.

---

## RF9 — Logging del consumo CPU

- **RF9.1** Il server deve generare un file di log (`cpu_log.txt`) che registra periodicamente il consumo di CPU.
- **RF9.2** L'intervallo di logging deve essere di **2 minuti**.
- **RF9.3** Ogni voce di log deve includere: timestamp e percentuale di utilizzo della CPU.

---

## RF10 — Requisiti di piattaforma e prestazioni

- **RF10.1** L'applicazione deve essere **compilabile ed eseguibile su almeno due** tra le seguenti piattaforme: Windows, Linux, macOS, Android, ChromeOS, iOS.
- **RF10.2** Il progetto deve prestare attenzione al **consumo di tempo CPU** lato server.
- **RF10.3** La **dimensione dell'eseguibile** prodotto deve essere ridotta al minimo (tramite ottimizzazioni di compilazione come `opt-level = 'z'`, LTO, stripping dei simboli) e deve essere riportata nel report finale del progetto.
