pub mod cpu;

use crate::{
    Result,
    analysis::{Report, TimeRange},
    models::{
        CPU_INTERVAL, DISCONNECT_AFTER, MovementTracker, PositionSample, UserView, VehicleStatus,
        validate_message,
    },
    protocol::{ClientCommand, JsonReader, Reply, Request, ServerMessage, send_json},
    storage::Store,
};
use chrono::Utc;
use cpu::{CpuLogger, CpuRecord};
use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    path::Path,
    sync::Arc,
    time::Duration,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot, watch},
    task::{JoinHandle, JoinSet},
    time::{Instant, MissedTickBehavior},
};

const HISTORY_LIMIT: usize = 300;
const MAX_CONNECTIONS: usize = 128;
const MAX_AUTH_TASKS: usize = 4;

#[derive(Clone, Debug, Default)]
pub struct ServerSnapshot {
    pub users: Vec<UserView>,
    pub messages: VecDeque<String>,
    pub events: VecDeque<String>,
    pub cpu: Option<CpuRecord>,
    pub notice: String,
}

pub enum ServerCommand {
    Send {
        user_id: Option<i64>,
        text: String,
    },
    Analyze {
        user_id: i64,
        range: TimeRange,
        reply: oneshot::Sender<std::result::Result<Arc<Report>, String>>,
    },
    Shutdown,
}

pub struct RunningServer {
    pub address: SocketAddr,
    pub commands: mpsc::Sender<ServerCommand>,
    pub state: watch::Receiver<ServerSnapshot>,
    task: JoinHandle<Result<()>>,
}

impl RunningServer {
    pub async fn start(address: &str, store: Store, cpu_path: impl AsRef<Path>) -> Result<Self> {
        let listener = TcpListener::bind(address).await?;
        let address = listener.local_addr()?;
        let logger = CpuLogger::open(cpu_path).await?;
        let snapshot = ServerSnapshot {
            users: store.users().await?,
            notice: format!("Server in ascolto su {address}"),
            ..ServerSnapshot::default()
        };
        let (state_tx, state) = watch::channel(snapshot.clone());
        let (commands, commands_rx) = mpsc::channel(32);
        let task = tokio::spawn(async move {
            Server::new(store, snapshot, state_tx)
                .run(listener, logger, commands_rx)
                .await
        });
        Ok(Self {
            address,
            commands,
            state,
            task,
        })
    }

    pub async fn shutdown(self) -> Result<()> {
        let _ = self.commands.send(ServerCommand::Shutdown).await;
        self.task.await?
    }
}

struct Session {
    user_id: i64,
    database_id: i64,
    sequence: u64,
    last_position: Instant,
    tracker: Option<MovementTracker>,
}

struct Peer {
    output: mpsc::Sender<ServerMessage>,
    cancel: watch::Sender<bool>,
    session: Option<Session>,
    connected_at: Instant,
    authenticating: bool,
}

enum NetworkEvent {
    Request {
        peer: u64,
        request: Request,
    },
    Disconnected {
        peer: u64,
        reason: String,
    },
    Authenticated {
        peer: u64,
        request_id: u64,
        username: String,
        registration: bool,
        result: std::result::Result<i64, String>,
    },
}

struct Server {
    store: Store,
    peers: HashMap<u64, Peer>,
    snapshot: ServerSnapshot,
    state: watch::Sender<ServerSnapshot>,
    auth_tasks: usize,
}

impl Server {
    fn new(store: Store, snapshot: ServerSnapshot, state: watch::Sender<ServerSnapshot>) -> Self {
        Self {
            store,
            peers: HashMap::new(),
            snapshot,
            state,
            auth_tasks: 0,
        }
    }

    fn publish(&self) {
        self.state.send_replace(self.snapshot.clone());
    }

    fn event(&mut self, text: impl Into<String>) {
        push_line(&mut self.snapshot.events, text.into());
    }

    fn respond(&self, peer: u64, id: u64, result: Reply) {
        if let Some(peer) = self.peers.get(&peer)
            && peer
                .output
                .try_send(ServerMessage::Response { id, result })
                .is_err()
        {
            peer.cancel.send_replace(true);
        }
    }

    fn reject(&self, peer: u64, id: u64, message: impl Into<String>) {
        self.respond(
            peer,
            id,
            Reply::Error {
                message: message.into(),
            },
        );
    }

    async fn disconnect(&mut self, peer_id: u64, reason: &str) {
        if let Some(peer) = self.peers.remove(&peer_id) {
            peer.cancel.send_replace(true);
            if let Some(session) = peer.session {
                if let Err(error) = self.store.end_session(session.database_id).await {
                    self.event(format!("Errore chiusura sessione: {error}"));
                }
                if let Some(user) = self
                    .snapshot
                    .users
                    .iter_mut()
                    .find(|u| u.id == session.user_id)
                {
                    user.connected = false;
                    user.status = VehicleStatus::Disconnected;
                    let username = user.username.clone();
                    self.event(format!("{username}: sconnesso ({reason})"));
                }
            }
        }
    }

    async fn run(
        mut self,
        listener: TcpListener,
        mut logger: CpuLogger,
        mut commands: mpsc::Receiver<ServerCommand>,
    ) -> Result<()> {
        let (events, mut input) = mpsc::channel(256);
        let mut tasks = JoinSet::new();
        let mut next_peer = 0u64;
        let mut expiry = tokio::time::interval(Duration::from_secs(1));
        expiry.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut cpu_tick = tokio::time::interval_at(Instant::now() + CPU_INTERVAL, CPU_INTERVAL);
        cpu_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        self.event("Server avviato");
        self.publish();
        loop {
            tokio::select! {
                accepted = listener.accept() => {
                    match accepted {
                        Ok((socket, _)) => {
                            if self.peers.len() < MAX_CONNECTIONS {
                                next_peer += 1;
                                let (output, outgoing) = mpsc::channel(64);
                                let (cancel, cancelled) = watch::channel(false);
                                self.peers.insert(next_peer, Peer { output, cancel, session: None,
                                    connected_at: Instant::now(), authenticating: false });
                                tasks.spawn(connection(socket, next_peer, events.clone(), outgoing, cancelled));
                            }
                        }
                        Err(error) => {
                            self.event(format!("Errore accept: {error}"));
                            self.publish();
                            tokio::time::sleep(Duration::from_millis(100)).await;
                        }
                    }
                }
                Some(event) = input.recv() => {
                    self.handle_event(event, &events, &mut tasks).await;
                    self.publish();
                }
                command = commands.recv() => {
                    match command {
                        Some(ServerCommand::Shutdown) | None => break,
                        Some(ServerCommand::Send { user_id, text }) => self.send_message(user_id, text),
                        Some(ServerCommand::Analyze { user_id, range, reply }) => {
                            let store = self.store.clone();
                            tasks.spawn(async move {
                                let result = store.report(user_id, range).await.map(Arc::new).map_err(|e| e.to_string());
                                let _ = reply.send(result);
                            });
                        }
                    }
                    self.publish();
                }
                _ = expiry.tick() => {
                    let now = Instant::now();
                    let expired: Vec<_> = self.peers.iter().filter_map(|(&id, peer)| {
                        let last = peer.session.as_ref().map_or(peer.connected_at, |s| s.last_position);
                        (now.duration_since(last) >= DISCONNECT_AFTER).then_some(id)
                    }).collect();
                    if !expired.is_empty() {
                        for id in expired { self.disconnect(id, "timeout 90 secondi").await; }
                        self.publish();
                    }
                }
                _ = cpu_tick.tick() => {
                    let connected = self.peers.values().filter(|p| p.session.is_some()).count();
                    match logger.sample(connected).await {
                        Ok(record) => self.snapshot.cpu = Some(record),
                        Err(error) => {
                            self.snapshot.notice = format!("Errore log CPU: {error}");
                            self.event(self.snapshot.notice.clone());
                        }
                    }
                    self.publish();
                }
                Some(result) = tasks.join_next(), if !tasks.is_empty() => {
                    if let Err(error) = result {
                        self.event(format!("Attività terminata con errore: {error}"));
                        self.publish();
                    }
                }
            }
        }
        for peer in self.peers.keys().copied().collect::<Vec<_>>() {
            self.disconnect(peer, "arresto server").await;
        }
        tasks.abort_all();
        while tasks.join_next().await.is_some() {}
        self.snapshot.notice = "Server arrestato".into();
        self.publish();
        Ok(())
    }

    async fn handle_event(
        &mut self,
        event: NetworkEvent,
        events: &mpsc::Sender<NetworkEvent>,
        tasks: &mut JoinSet<()>,
    ) {
        match event {
            NetworkEvent::Disconnected { peer, reason } => self.disconnect(peer, &reason).await,
            NetworkEvent::Authenticated {
                peer,
                request_id,
                username,
                registration,
                result,
            } => {
                self.auth_tasks = self.auth_tasks.saturating_sub(1);
                // Registration may have completed even if the requesting socket closed.
                if registration
                    && let Ok(id) = &result
                    && !self.snapshot.users.iter().any(|u| u.id == *id)
                {
                    self.snapshot.users.push(UserView {
                        id: *id,
                        username: username.clone(),
                        connected: false,
                        status: VehicleStatus::Disconnected,
                        position: None,
                        last_seen: None,
                    });
                    self.snapshot
                        .users
                        .sort_by(|a, b| a.username.cmp(&b.username));
                    self.event(format!("Registrato utente {username}"));
                }
                let Some(connection) = self.peers.get_mut(&peer) else {
                    return;
                };
                connection.authenticating = false;
                match result {
                    Err(error) => self.reject(peer, request_id, error),
                    Ok(_) if registration => self.respond(peer, request_id, Reply::Registered),
                    Ok(user_id) => {
                        if self
                            .peers
                            .values()
                            .any(|p| p.session.as_ref().is_some_and(|s| s.user_id == user_id))
                        {
                            self.reject(peer, request_id, "Account già connesso");
                            return;
                        }
                        match self.store.start_session(user_id).await {
                            Ok(database_id) => {
                                self.peers
                                    .get_mut(&peer)
                                    .expect("peer checked above")
                                    .session = Some(Session {
                                    user_id,
                                    database_id,
                                    sequence: 0,
                                    last_position: Instant::now(),
                                    tracker: None,
                                });
                                if let Some(user) =
                                    self.snapshot.users.iter_mut().find(|u| u.id == user_id)
                                {
                                    user.connected = true;
                                    user.position = None;
                                    user.last_seen = None;
                                    user.status = VehicleStatus::Stopped;
                                }
                                self.event(format!("{username}: autenticato"));
                                self.respond(peer, request_id, Reply::LoggedIn { username });
                            }
                            Err(error) => {
                                self.event(format!("Errore database: {error}"));
                                self.reject(peer, request_id, "Impossibile aprire la sessione");
                            }
                        }
                    }
                }
            }
            NetworkEvent::Request { peer, request } => {
                let Some(connection) = self.peers.get(&peer) else {
                    return;
                };
                let id = request.id;
                match request.command {
                    command @ (ClientCommand::Register { .. } | ClientCommand::Login { .. }) => {
                        if connection.session.is_some() || connection.authenticating {
                            self.reject(peer, id, "Sessione già attiva o autenticazione in corso");
                            return;
                        }
                        if self.auth_tasks >= MAX_AUTH_TASKS {
                            self.reject(peer, id, "Server occupato, riprovare tra pochi secondi");
                            return;
                        }
                        let registration = matches!(command, ClientCommand::Register { .. });
                        let (username, password) = match command {
                            ClientCommand::Register { username, password }
                            | ClientCommand::Login { username, password } => (username, password),
                            _ => unreachable!(),
                        };
                        self.auth_tasks += 1;
                        self.peers.get_mut(&peer).unwrap().authenticating = true;
                        let store = self.store.clone();
                        let events = events.clone();
                        tasks.spawn(async move {
                            let result = if registration {
                                store.register(username.clone(), password).await
                            } else {
                                store.authenticate(username.clone(), password).await
                            }
                            .map_err(|e| e.to_string());
                            let _ = events
                                .send(NetworkEvent::Authenticated {
                                    peer,
                                    request_id: id,
                                    username,
                                    registration,
                                    result,
                                })
                                .await;
                        });
                    }
                    command => {
                        let Some(session) = connection.session.as_ref() else {
                            self.reject(peer, id, "Autenticazione richiesta");
                            return;
                        };
                        let user_id = session.user_id;
                        let database_id = session.database_id;
                        match command {
                            ClientCommand::Logout => {
                                self.respond(peer, id, Reply::LoggedOut);
                                // Keep the socket alive so the client can log in again.
                                self.peers.get_mut(&peer).unwrap().session = None;
                                self.peers.get_mut(&peer).unwrap().connected_at = Instant::now();
                                if let Err(error) = self.store.end_session(database_id).await {
                                    self.event(format!("Errore chiusura sessione: {error}"));
                                }
                                if let Some(user) =
                                    self.snapshot.users.iter_mut().find(|u| u.id == user_id)
                                {
                                    user.connected = false;
                                    user.status = VehicleStatus::Disconnected;
                                    let username = user.username.clone();
                                    self.event(format!("{username}: logout"));
                                }
                            }
                            ClientCommand::Position { sequence, position } => {
                                if let Err(error) = position.validate() {
                                    self.reject(peer, id, error);
                                    return;
                                }
                                if sequence <= session.sequence || sequence > i64::MAX as u64 {
                                    self.reject(
                                        peer,
                                        id,
                                        "Sequenza posizione duplicata o non valida",
                                    );
                                    return;
                                }
                                let at = Utc::now();
                                let sample = PositionSample {
                                    session_id: database_id,
                                    sequence,
                                    at,
                                    position,
                                };
                                if let Err(error) = self.store.save_position(user_id, sample).await
                                {
                                    self.event(format!("Errore salvataggio posizione: {error}"));
                                    self.reject(peer, id, "Posizione non salvata: errore database");
                                    return;
                                }
                                let session =
                                    self.peers.get_mut(&peer).unwrap().session.as_mut().unwrap();
                                let now = Instant::now();
                                let status = match &mut session.tracker {
                                    Some(tracker) => tracker.observe(position, now),
                                    None => {
                                        session.tracker = Some(MovementTracker::new(position, now));
                                        VehicleStatus::Stopped
                                    }
                                };
                                session.last_position = now;
                                session.sequence = sequence;
                                if let Some(user) =
                                    self.snapshot.users.iter_mut().find(|u| u.id == user_id)
                                {
                                    user.position = Some(position);
                                    user.last_seen = Some(at);
                                    user.status = status;
                                }
                                self.respond(peer, id, Reply::PositionStored { status, at });
                            }
                            ClientCommand::Message { text } => {
                                if let Err(error) = validate_message(&text) {
                                    self.reject(peer, id, error);
                                    return;
                                }
                                let username = self
                                    .snapshot
                                    .users
                                    .iter()
                                    .find(|u| u.id == user_id)
                                    .map(|u| u.username.as_str())
                                    .unwrap_or("?");
                                push_line(
                                    &mut self.snapshot.messages,
                                    format!("{username} → server: {text}"),
                                );
                                self.respond(peer, id, Reply::MessageReceived);
                            }
                            _ => unreachable!(),
                        }
                    }
                }
            }
        }
    }

    fn send_message(&mut self, user_id: Option<i64>, text: String) {
        if let Err(error) = validate_message(&text) {
            self.snapshot.notice = error;
            return;
        }
        let mut count = 0;
        for peer in self.peers.values() {
            if let Some(session) = &peer.session
                && user_id.is_none_or(|id| session.user_id == id)
            {
                let message = ServerMessage::Chat {
                    from: "server".into(),
                    text: text.clone(),
                    broadcast: user_id.is_none(),
                    at: Utc::now(),
                };
                if peer.output.try_send(message).is_ok() {
                    count += 1;
                } else {
                    peer.cancel.send_replace(true);
                }
            }
        }
        let destination = user_id
            .and_then(|id| self.snapshot.users.iter().find(|u| u.id == id))
            .map_or("tutti".to_string(), |u| u.username.clone());
        if count > 0 {
            push_line(
                &mut self.snapshot.messages,
                format!("server → {destination}: {text}"),
            );
        }
        self.snapshot.notice = format!("Messaggio accodato per {count} utenti connessi");
    }
}

pub fn push_line(lines: &mut VecDeque<String>, text: String) {
    if lines.len() >= HISTORY_LIMIT {
        lines.pop_front();
    }
    lines.push_back(format!(
        "{} {text}",
        chrono::Local::now().format("%H:%M:%S")
    ));
}

async fn connection(
    socket: TcpStream,
    peer: u64,
    events: mpsc::Sender<NetworkEvent>,
    mut output: mpsc::Receiver<ServerMessage>,
    mut cancelled: watch::Receiver<bool>,
) {
    let _ = socket.set_nodelay(true);
    let (reader, mut writer) = socket.into_split();
    let mut reader = JsonReader::new(reader);
    let reason = loop {
        tokio::select! {
            _ = cancelled.changed() => break "Sessione chiusa".to_string(),
            incoming = reader.receive::<Request>() => match incoming {
                Ok(Some(request)) => {
                    if events.send(NetworkEvent::Request { peer, request }).await.is_err() { return; }
                }
                Ok(None) => break "Connessione chiusa".to_string(),
                Err(error) => break error.to_string(),
            },
            outgoing = output.recv() => match outgoing {
                Some(message) => match tokio::time::timeout(Duration::from_secs(5), send_json(&mut writer, &message)).await {
                    Ok(Ok(())) => {},
                    _ => break "Client non raggiungibile".to_string(),
                },
                None => break "Server arrestato".to_string(),
            }
        }
    };
    let _ = events
        .send(NetworkEvent::Disconnected { peer, reason })
        .await;
}
