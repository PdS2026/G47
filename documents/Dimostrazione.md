# Dimostrazione guidata

Compilare con `cargo build --locked --release --bins` e aprire tre terminali
nella cartella del progetto. Per conservare la prova separatamente dai dati
abituali si può specificare un database dedicato.

## Avvio e accesso

1. Terminale A: `./target/release/server --db data/demo.db --cpu-log logs/demo-cpu.jsonl`.
2. Terminale B: `./target/release/client --scenario scenarios/milano.csv`.
3. Terminale C: `./target/release/client --scenario scenarios/fermo.csv`.
4. Registrare due account diversi con F3, usando password di almeno 8 caratteri;
   poi accedere con F4. Se gli account esistono già è sufficiente accedere.
5. Verificare nel server che compaiano entrambi gli utenti, le coordinate e lo
   stato iniziale fermo. Premere S in entrambi i client.

## Movimento e pause

Attendere gli aggiornamenti di 30 secondi. Il veicolo sul percorso Milano
diventa in movimento; quello sul percorso fermo rimane fermo.
Milano si ferma alle coordinate del secondo 90 e riparte al secondo 330.
Lo stato server diventa fermo al primo campione ricevuto almeno tre minuti
dopo l'ultimo cambiamento. Gli orari possono differire di un campione rispetto
al CSV, perché l'avvio del simulatore e il timer di invio non sono sincronizzati.

La barra del client mostra prossimo invio e ultima conferma. P sospende il
movimento simulato, ma le conferme delle posizioni continuano ad arrivare.

## Messaggi

1. Nel client B premere M, scrivere un messaggio e confermare con Invio.
2. Nel server aprire 2: il messaggio deve comparire con il mittente.
3. Tornare alla flotta (1), selezionare l'utente B con le frecce e premere M.
4. Inviare una risposta: deve comparire nella schermata 2 del solo client B.
5. Nel server premere B e inviare un broadcast: entrambi i client devono riceverlo.

## Analisi e log

1. Selezionare l'utente Milano nella flotta del server e premere G.
2. Verificare distanza, durata del movimento, pause e velocità media.
3. Scorrere le coordinate; premere V per vedere gli intervalli.
4. Premere W, N e I per provare settimana, mese e intervallo personalizzato.
5. Dopo almeno due minuti aprire la schermata 4 e il file `logs/demo-cpu.jsonl`:
   deve essere presente la misura CPU. Dopo quattro minuti devono esserci due righe.

## Disconnessione e persistenza

1. Premere L nel client B: il server lo mostra sconnesso, conservando lo storico.
2. Chiudere il client C con Q: il relativo utente diventa sconnesso.
3. Chiudere e riavviare il server con lo stesso database.
4. Gli account e i campioni precedenti restano consultabili; gli utenti sono sconnessi.
5. Accedere nuovamente e verificare che una nuova sessione non venga unita alla
   precedente nel calcolo del percorso.

Per la dimensione dei binari:

```sh
wc -c target/release/server target/release/client
```

Ripetere compilazione e dimostrazione su macOS e Linux per completare la
verifica multipiattaforma, annotando sistema, toolchain e risultati.
