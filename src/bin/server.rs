use georuggine::{Result, server::RunningServer, storage::Store, ui};
use std::path::Path;

#[tokio::main(worker_threads = 2)]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("GeoRuggine server: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let mut address = "127.0.0.1:7878".to_string();
    let mut database = "data/georuggine.db".to_string();
    let mut cpu_log = "logs/server-cpu.jsonl".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => address = args.next().ok_or("Manca indirizzo dopo --bind")?,
            "--db" => database = args.next().ok_or("Manca percorso dopo --db")?,
            "--cpu-log" => cpu_log = args.next().ok_or("Manca percorso dopo --cpu-log")?,
            "--help" | "-h" => {
                println!(
                    "GeoRuggine server\n\nUso: server [--bind IP:PORTA] [--db FILE] [--cpu-log FILE]\n\nDefault: 127.0.0.1:7878, data/georuggine.db, logs/server-cpu.jsonl\nAvvia la TUI Ratatui. ?: aiuto, Q: uscita. Richiede terminale interattivo."
                );
                return Ok(());
            }
            _ => return Err(format!("Argomento sconosciuto: {arg}. Usare --help.").into()),
        }
    }
    for path in [&database, &cpu_log] {
        if let Some(parent) = Path::new(path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
    }
    let store = Store::open(database)?;
    let server = RunningServer::start(&address, store, cpu_log).await?;
    let result = ui::server::run(&server).await;
    let shutdown = server.shutdown().await;
    result?;
    shutdown
}
