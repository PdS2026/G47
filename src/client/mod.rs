use crate::{
    Result,
    models::{Coordinates, POSITION_INTERVAL, VehicleStatus, validate_message},
    protocol::{ClientCommand, JsonReader, Reply, Request, ServerMessage, send_json},
    scenario::{Player, Scenario},
    server::push_line,
};
use chrono::{DateTime, Utc};
use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};
use tokio::{
    net::TcpStream,
    sync::{mpsc, watch},
    task::JoinHandle,
    time::{Instant, MissedTickBehavior},
};

#[derive(Clone, Debug)]
pub struct ClientSnapshot {
    pub connected: bool,
    pub username: Option<String>,
    pub status: VehicleStatus,
    pub position: Option<Coordinates>,
    pub scenario_path: String,
    pub scenario_label: String,
    pub elapsed_seconds: u64,
    pub duration_seconds: u64,
    pub next_send_seconds: Option<u64>,
    pub last_ack: Option<DateTime<Utc>>,
    pub messages: VecDeque<String>,
    pub notice: String,
    pub busy: bool,
}

impl Default for ClientSnapshot {
    fn default() -> Self {
        Self {
            connected: false,
            username: None,
            status: VehicleStatus::Disconnected,
            position: None,
            scenario_path: String::new(),
            scenario_label: "Nessuno scenario".into(),
            elapsed_seconds: 0,
            duration_seconds: 0,
            next_send_seconds: None,
            last_ack: None,
            messages: VecDeque::new(),
            notice: "Connessione in corso...".into(),
            busy: false,
        }
    }
}

pub enum ClientAction {
    Connect,
    Register { username: String, password: String },
    Login { username: String, password: String },
    Logout,
    LoadScenario { path: String },
    Restart,
    Pause,
    Message { text: String },
    Shutdown,
}

pub struct RunningClient {
    pub actions: mpsc::Sender<ClientAction>,
    pub state: watch::Receiver<ClientSnapshot>,
    task: JoinHandle<()>,
}

impl RunningClient {
    pub fn start(address: String, scenario: Option<(String, Scenario)>) -> Self {
        let snapshot = ClientSnapshot::default();
        let (state_tx, state) = watch::channel(snapshot.clone());
        let (actions, actions_rx) = mpsc::channel(32);
        let task = tokio::spawn(async move {
            let mut client = Client {
                address,
                snapshot,
                state: state_tx,
                network: None,
                player: None,
                next_id: 0,
                sequence: 0,
                next_position: None,
                pending: HashMap::new(),
            };
            if let Some((path, scenario)) = scenario {
                client.set_scenario(path, scenario);
            }
            client.run(actions_rx).await;
        });
        Self {
            actions,
            state,
            task,
        }
    }

    pub async fn shutdown(self) -> Result<()> {
        let _ = self.actions.send(ClientAction::Shutdown).await;
        self.task.await?;
        Ok(())
    }
}

struct Network {
    outgoing: mpsc::Sender<Request>,
    incoming: mpsc::Receiver<std::result::Result<ServerMessage, String>>,
    task: JoinHandle<()>,
}

impl Drop for Network {
    fn drop(&mut self) {
        self.task.abort();
    }
}

enum PendingKind {
    Authentication,
    Logout,
    Position,
    Message(String),
}
struct Pending {
    kind: PendingKind,
    sent: Instant,
}

struct Client {
    address: String,
    snapshot: ClientSnapshot,
    state: watch::Sender<ClientSnapshot>,
    network: Option<Network>,
    player: Option<Player>,
    next_id: u64,
    sequence: u64,
    next_position: Option<Instant>,
    pending: HashMap<u64, Pending>,
}

impl Client {
    fn publish(&mut self) {
        if let Some(player) = &self.player {
            self.snapshot.position = Some(player.position());
            self.snapshot.elapsed_seconds = player.elapsed().as_secs();
            self.snapshot.duration_seconds = player.scenario.duration().as_secs();
            self.snapshot.scenario_label = player.label().into();
        }
        self.snapshot.next_send_seconds = self
            .next_position
            .map(|at| at.saturating_duration_since(Instant::now()).as_secs());
        self.state.send_replace(self.snapshot.clone());
    }

    fn set_scenario(&mut self, path: String, scenario: Scenario) {
        self.player = Some(Player::new(scenario));
        self.snapshot.scenario_path = path;
        self.snapshot.notice = "Scenario caricato. S: avvia da inizio; P: pausa/riprendi".into();
    }

    async fn connect(&mut self) {
        if self.network.is_some() {
            self.snapshot.notice = "Connessione già aperta".into();
            return;
        }
        self.snapshot.notice = format!("Connessione a {}...", self.address);
        self.publish();
        match tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(&self.address)).await
        {
            Ok(Ok(socket)) => {
                let _ = socket.set_nodelay(true);
                let (outgoing, output) = mpsc::channel(64);
                let (input, incoming) = mpsc::channel(64);
                let task = tokio::spawn(client_connection(socket, output, input));
                self.network = Some(Network {
                    outgoing,
                    incoming,
                    task,
                });
                self.snapshot.connected = true;
                self.snapshot.notice = "Connesso. Caricare uno scenario prima del login.".into();
            }
            Ok(Err(error)) => {
                self.snapshot.notice = format!("Connessione fallita: {error}. R per riprovare.")
            }
            Err(_) => self.snapshot.notice = "Timeout connessione. R per riprovare.".into(),
        }
    }

    fn disconnect(&mut self, reason: String) {
        self.network = None;
        self.pending.clear();
        self.snapshot.connected = false;
        self.snapshot.username = None;
        self.snapshot.status = VehicleStatus::Disconnected;
        self.snapshot.busy = false;
        self.next_position = None;
        if let Some(player) = &mut self.player {
            player.pause();
        }
        self.snapshot.notice = reason;
    }

    fn send(&mut self, command: ClientCommand, kind: PendingKind) -> bool {
        let Some(network) = &self.network else {
            self.snapshot.notice = "Non connesso. Premere R per collegarsi.".into();
            return false;
        };
        if self.pending.len() >= 64 {
            self.snapshot.notice = "Troppe richieste in attesa del server".into();
            return false;
        }
        self.next_id += 1;
        let request = Request {
            id: self.next_id,
            command,
        };
        if network.outgoing.try_send(request).is_err() {
            self.disconnect("Connessione non disponibile. R per riprovare.".into());
            return false;
        }
        self.pending.insert(
            self.next_id,
            Pending {
                kind,
                sent: Instant::now(),
            },
        );
        true
    }

    fn send_position(&mut self) {
        if self.snapshot.username.is_none() {
            return;
        }
        if let Some(player) = &self.player {
            let position = player.position();
            self.sequence += 1;
            self.send(
                ClientCommand::Position {
                    sequence: self.sequence,
                    position,
                },
                PendingKind::Position,
            );
        }
    }

    async fn run(mut self, mut actions: mpsc::Receiver<ClientAction>) {
        self.connect().await;
        self.publish();
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut display_second = Instant::now();
        loop {
            tokio::select! {
                action = actions.recv() => {
                    match action {
                        Some(ClientAction::Shutdown) | None => break,
                        Some(action) => self.action(action).await,
                    }
                    self.publish();
                }
                message = async {
                    match &mut self.network {
                        Some(network) => network.incoming.recv().await,
                        None => std::future::pending().await,
                    }
                } => {
                    match message {
                        Some(Ok(message)) => self.receive(message),
                        Some(Err(error)) => self.disconnect(format!("{error}. R per ricollegarsi.")),
                        None => self.disconnect("Server scollegato. R per ricollegarsi.".into()),
                    }
                    self.publish();
                }
                _ = tick.tick() => {
                    let now = Instant::now();
                    if self.pending.values().any(|p| now.duration_since(p.sent) >= Duration::from_secs(15)) {
                        self.disconnect("Il server non conferma le richieste. Invii non confermati; R per ricollegarsi.".into());
                        self.publish();
                    }
                    if self.next_position.is_some_and(|at| now >= at) {
                        // Skip missed ticks; never send a burst of invented historical positions.
                        self.next_position = Some(now + POSITION_INTERVAL);
                        self.send_position();
                        self.publish();
                    }
                    if now.duration_since(display_second) >= Duration::from_secs(1) {
                        display_second = now;
                        if self.snapshot.username.is_some() { self.publish(); }
                    }
                }
            }
        }
        // Closing the TCP stream is enough for the server to end this session.
        self.disconnect("Client arrestato".into());
        self.publish();
    }

    async fn action(&mut self, action: ClientAction) {
        let registration = matches!(action, ClientAction::Register { .. });
        let restart = matches!(action, ClientAction::Restart);
        match action {
            ClientAction::Connect => self.connect().await,
            ClientAction::Register { username, password }
            | ClientAction::Login { username, password } => {
                if self.snapshot.busy || self.snapshot.username.is_some() {
                    self.snapshot.notice =
                        "Operazione non disponibile durante una sessione o una richiesta".into();
                    return;
                }
                self.login_or_register(username, password, registration);
            }
            ClientAction::Logout => {
                if self.snapshot.username.is_some()
                    && !self.snapshot.busy
                    && self.send(ClientCommand::Logout, PendingKind::Logout)
                {
                    self.snapshot.busy = true;
                    self.next_position = None;
                    self.snapshot.notice = "Logout in corso...".into();
                }
            }
            ClientAction::LoadScenario { path } => {
                if self.snapshot.username.is_some() || self.snapshot.busy {
                    self.snapshot.notice = "Effettuare il logout prima di cambiare scenario".into();
                    return;
                }
                let load_path = path.clone();
                match tokio::task::spawn_blocking(move || Scenario::load(load_path)).await {
                    Ok(Ok(scenario)) => self.set_scenario(path, scenario),
                    Ok(Err(error)) => self.snapshot.notice = format!("Scenario: {error}"),
                    Err(error) => self.snapshot.notice = format!("Caricamento fallito: {error}"),
                }
            }
            ClientAction::Restart | ClientAction::Pause => {
                if self.snapshot.username.is_none() {
                    self.snapshot.notice =
                        "Effettuare il login prima di avviare lo scenario".into();
                    return;
                }
                if let Some(player) = &mut self.player {
                    if restart {
                        player.restart();
                    } else {
                        player.toggle_pause();
                    }
                    self.snapshot.notice = format!(
                        "Simulazione: {}. Invio sempre attivo ogni 30 s.",
                        player.label()
                    );
                }
            }
            ClientAction::Message { text } => {
                if self.snapshot.username.is_none() {
                    self.snapshot.notice = "Autenticazione richiesta".into();
                    return;
                }
                if let Err(error) = validate_message(&text) {
                    self.snapshot.notice = error;
                    return;
                }
                if self.send(
                    ClientCommand::Message { text: text.clone() },
                    PendingKind::Message(text),
                ) {
                    self.snapshot.notice = "Messaggio in attesa di conferma".into();
                }
            }
            ClientAction::Shutdown => {}
        }
    }

    fn login_or_register(&mut self, username: String, password: String, registration: bool) {
        if !registration && self.player.is_none() {
            self.snapshot.notice = "Caricare uno scenario CSV prima del login (F2)".into();
            return;
        }
        let command = if registration {
            ClientCommand::Register { username, password }
        } else {
            ClientCommand::Login { username, password }
        };
        if self.send(command, PendingKind::Authentication) {
            self.snapshot.busy = true;
            self.snapshot.notice = "Richiesta in corso...".into();
        }
    }

    fn receive(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Response { id, result } => {
                let Some(pending) = self.pending.remove(&id) else {
                    return;
                };
                if matches!(
                    pending.kind,
                    PendingKind::Authentication | PendingKind::Logout
                ) {
                    self.snapshot.busy = false;
                }
                match result {
                    Reply::Registered => {
                        self.snapshot.notice =
                            "Registrazione completata. Ora effettuare il login.".into()
                    }
                    Reply::LoggedIn { username } => {
                        self.snapshot.username = Some(username);
                        self.snapshot.status = VehicleStatus::Stopped;
                        self.sequence = 0;
                        self.snapshot.last_ack = None;
                        self.next_position = Some(Instant::now() + POSITION_INTERVAL);
                        self.snapshot.notice =
                            "Login riuscito. S avvia lo scenario; P pausa/riprendi.".into();
                        self.send_position();
                    }
                    Reply::LoggedOut => {
                        self.snapshot.username = None;
                        self.snapshot.status = VehicleStatus::Disconnected;
                        self.next_position = None;
                        if let Some(player) = &mut self.player {
                            player.pause();
                        }
                        self.snapshot.notice = "Logout completato".into();
                    }
                    Reply::PositionStored { status, at } => {
                        self.snapshot.status = status;
                        self.snapshot.last_ack = Some(at);
                    }
                    Reply::MessageReceived => {
                        if let PendingKind::Message(text) = pending.kind {
                            push_line(&mut self.snapshot.messages, format!("io → server: {text}"));
                        }
                        self.snapshot.notice = "Messaggio ricevuto dal server".into();
                    }
                    Reply::Error { message } => self.snapshot.notice = message,
                }
            }
            ServerMessage::Chat {
                from,
                text,
                broadcast,
                ..
            } => {
                let kind = if broadcast { " [broadcast]" } else { "" };
                push_line(&mut self.snapshot.messages, format!("{from}{kind}: {text}"));
            }
            ServerMessage::Notice { text } => self.snapshot.notice = text,
        }
    }
}

async fn client_connection(
    socket: TcpStream,
    mut outgoing: mpsc::Receiver<Request>,
    incoming: mpsc::Sender<std::result::Result<ServerMessage, String>>,
) {
    let (reader, mut writer) = socket.into_split();
    let mut reader = JsonReader::new(reader);
    let error = loop {
        tokio::select! {
            message = reader.receive::<ServerMessage>() => match message {
                Ok(Some(message)) => if incoming.send(Ok(message)).await.is_err() { return; },
                Ok(None) => break "Connessione chiusa dal server".to_string(),
                Err(error) => break error.to_string(),
            },
            request = outgoing.recv() => match request {
                Some(request) => match tokio::time::timeout(Duration::from_secs(5), send_json(&mut writer, &request)).await {
                    Ok(Ok(())) => {},
                    _ => break "Invio al server fallito".to_string(),
                },
                None => return,
            }
        }
    };
    let _ = incoming.send(Err(error)).await;
}
