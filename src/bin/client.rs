use georuggine::{Result, client::RunningClient, scenario::Scenario, ui};

#[tokio::main(worker_threads = 2)]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("GeoRuggine client: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let mut address = "127.0.0.1:7878".to_string();
    let mut scenario_path = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--server" => address = args.next().ok_or("Manca indirizzo dopo --server")?,
            "--scenario" => {
                scenario_path = Some(args.next().ok_or("Manca percorso dopo --scenario")?)
            }
            "--help" | "-h" => {
                println!(
                    "GeoRuggine client\n\nUso: client [--server HOST:PORTA] [--scenario FILE.csv]\n\nDefault: 127.0.0.1:7878. Il file può essere caricato anche dalla TUI (F2).\nF3: registra, F4: login, ?: aiuto, Q: uscita. Richiede terminale interattivo."
                );
                return Ok(());
            }
            _ => return Err(format!("Argomento sconosciuto: {arg}. Usare --help.").into()),
        }
    }
    let scenario = scenario_path
        .map(|path| Scenario::load(&path).map(|scenario| (path, scenario)))
        .transpose()?;
    let client = RunningClient::start(address.clone(), scenario);
    let result = ui::client::run(&client, &address).await;
    let shutdown = client.shutdown().await;
    result?;
    shutdown
}
