use georuggine::{
    analysis::TimeRange,
    client::{ClientAction, ClientSnapshot, RunningClient},
    models::{Coordinates, PositionSample, VehicleStatus},
    protocol::{ClientCommand, JsonReader, Reply, Request, ServerMessage, send_json},
    scenario::Scenario,
    server::{RunningServer, ServerCommand, ServerSnapshot},
    storage::Store,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tokio::{
    net::{
        TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
    sync::watch,
};

struct TestDirectory(PathBuf);
impl TestDirectory {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "georuggine-test-{}-{unique}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct WireClient {
    reader: JsonReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
    id: u64,
}

impl WireClient {
    async fn connect(server: &RunningServer) -> Self {
        let stream = TcpStream::connect(server.address).await.unwrap();
        stream.set_nodelay(true).unwrap();
        let (reader, writer) = stream.into_split();
        Self {
            reader: JsonReader::new(reader),
            writer,
            id: 0,
        }
    }

    async fn request(&mut self, command: ClientCommand) -> Reply {
        self.id += 1;
        send_json(
            &mut self.writer,
            &Request {
                id: self.id,
                command,
            },
        )
        .await
        .unwrap();
        match self.receive().await {
            ServerMessage::Response { id, result } => {
                assert_eq!(id, self.id);
                result
            }
            other => panic!("Unexpected response: {other:?}"),
        }
    }

    async fn receive(&mut self) -> ServerMessage {
        tokio::time::timeout(Duration::from_secs(15), self.reader.receive())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    }

    async fn register_login(&mut self, username: &str) {
        assert!(matches!(
            self.request(ClientCommand::Register {
                username: username.into(),
                password: "password-test".into()
            })
            .await,
            Reply::Registered
        ));
        assert!(matches!(
            self.request(ClientCommand::Login {
                username: username.into(),
                password: "password-test".into()
            })
            .await,
            Reply::LoggedIn { .. }
        ));
    }
}

async fn server_until(
    state: &mut watch::Receiver<ServerSnapshot>,
    predicate: impl Fn(&ServerSnapshot) -> bool,
) {
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            if predicate(&state.borrow_and_update()) {
                break;
            }
            state.changed().await.unwrap();
        }
    })
    .await
    .expect("server state condition timed out");
}

async fn client_until(
    state: &mut watch::Receiver<ClientSnapshot>,
    predicate: impl Fn(&ClientSnapshot) -> bool,
) {
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            if predicate(&state.borrow_and_update()) {
                break;
            }
            state.changed().await.unwrap();
        }
    })
    .await
    .expect("client state condition timed out");
}

#[tokio::test]
async fn multiple_clients_authentication_messaging_and_disconnect() {
    let directory = TestDirectory::new();
    let store = Store::open(directory.0.join("fleet.db")).unwrap();
    let server = RunningServer::start("127.0.0.1:0", store.clone(), directory.0.join("cpu.jsonl"))
        .await
        .unwrap();
    let mut state = server.state.clone();
    let mut alice = WireClient::connect(&server).await;
    let mut bob = WireClient::connect(&server).await;
    let mut outsider = WireClient::connect(&server).await;

    assert!(matches!(
        outsider
            .request(ClientCommand::Message {
                text: "non autorizzato".into()
            })
            .await,
        Reply::Error { .. }
    ));
    alice.register_login("alice").await;
    bob.register_login("bob").await;
    assert!(matches!(
        outsider
            .request(ClientCommand::Register {
                username: "alice".into(),
                password: "password-test".into()
            })
            .await,
        Reply::Error { .. }
    ));
    assert!(matches!(
        outsider
            .request(ClientCommand::Login {
                username: "alice".into(),
                password: "wrong-password".into()
            })
            .await,
        Reply::Error { .. }
    ));
    assert!(
        matches!(outsider.request(ClientCommand::Login { username: "alice".into(), password: "password-test".into() }).await, Reply::Error { message } if message.contains("già connesso"))
    );

    let position = Coordinates::new(45.0, 9.0).unwrap();
    assert!(matches!(
        alice
            .request(ClientCommand::Position {
                sequence: 1,
                position
            })
            .await,
        Reply::PositionStored {
            status: VehicleStatus::Stopped,
            ..
        }
    ));
    assert!(matches!(
        alice
            .request(ClientCommand::Position {
                sequence: 1,
                position
            })
            .await,
        Reply::Error { .. }
    ));
    assert!(matches!(
        alice
            .request(ClientCommand::Position {
                sequence: 2,
                position: Coordinates::new(45.001, 9.0).unwrap()
            })
            .await,
        Reply::PositionStored {
            status: VehicleStatus::Moving,
            ..
        }
    ));
    assert!(matches!(
        alice
            .request(ClientCommand::Position {
                sequence: 3,
                position: Coordinates {
                    latitude: 91.0,
                    longitude: 9.0
                }
            })
            .await,
        Reply::Error { .. }
    ));

    assert!(matches!(
        alice
            .request(ClientCommand::Message {
                text: "Sono arrivata".into()
            })
            .await,
        Reply::MessageReceived
    ));
    server_until(&mut state, |s| {
        s.messages
            .iter()
            .any(|m| m.contains("alice → server: Sono arrivata"))
    })
    .await;
    let alice_id = state
        .borrow()
        .users
        .iter()
        .find(|u| u.username == "alice")
        .unwrap()
        .id;
    server
        .commands
        .send(ServerCommand::Send {
            user_id: Some(alice_id),
            text: "Solo Alice".into(),
        })
        .await
        .unwrap();
    assert!(
        matches!(alice.receive().await, ServerMessage::Chat { text, broadcast: false, .. } if text == "Solo Alice")
    );
    assert!(
        tokio::time::timeout(
            Duration::from_millis(30),
            bob.reader.receive::<ServerMessage>()
        )
        .await
        .is_err()
    );
    server
        .commands
        .send(ServerCommand::Send {
            user_id: None,
            text: "Tutta la flotta".into(),
        })
        .await
        .unwrap();
    for peer in [&mut alice, &mut bob] {
        assert!(
            matches!(peer.receive().await, ServerMessage::Chat { text, broadcast: true, .. } if text == "Tutta la flotta")
        );
    }
    assert!(
        tokio::time::timeout(
            Duration::from_millis(30),
            outsider.reader.receive::<ServerMessage>()
        )
        .await
        .is_err()
    );

    assert!(matches!(
        alice.request(ClientCommand::Logout).await,
        Reply::LoggedOut
    ));
    drop(bob);
    server_until(&mut state, |s| s.users.iter().all(|u| !u.connected)).await;
    // Same TCP connection can authenticate again after logout.
    assert!(matches!(
        alice
            .request(ClientCommand::Login {
                username: "alice".into(),
                password: "password-test".into()
            })
            .await,
        Reply::LoggedIn { .. }
    ));
    server.shutdown().await.unwrap();
    drop(alice);
    drop(outsider);
    drop(store);
    let reopened = Store::open(directory.0.join("fleet.db")).unwrap();
    let users = reopened.users().await.unwrap();
    assert_eq!(users.len(), 2);
    assert!(
        users
            .iter()
            .all(|u| !u.connected && u.status == VehicleStatus::Disconnected)
    );
    assert_eq!(
        users
            .iter()
            .find(|u| u.username == "alice")
            .unwrap()
            .position
            .unwrap()
            .latitude,
        45.001
    );
}

#[tokio::test]
async fn stored_report_preserves_pauses_and_session_boundaries_after_restart() {
    let directory = TestDirectory::new();
    let path = directory.0.join("fleet.db");
    let store = Store::open(&path).unwrap();
    let id = store
        .register("vehicle".into(), "password-test".into())
        .await
        .unwrap();
    let session_id = store.start_session(id).await.unwrap();
    for (sequence, seconds, longitude) in
        [(1, 0, 0.0), (2, 30, 0.001), (3, 60, 0.001), (4, 90, 0.002)]
    {
        store
            .save_position(
                id,
                PositionSample {
                    session_id,
                    sequence,
                    at: chrono::DateTime::from_timestamp(seconds, 0).unwrap(),
                    position: Coordinates::new(0.0, longitude).unwrap(),
                },
            )
            .await
            .unwrap();
    }
    store.end_session(session_id).await.unwrap();
    let next_session = store.start_session(id).await.unwrap();
    store
        .save_position(
            id,
            PositionSample {
                session_id: next_session,
                sequence: 1,
                at: chrono::DateTime::from_timestamp(120, 0).unwrap(),
                position: Coordinates::new(20.0, 20.0).unwrap(),
            },
        )
        .await
        .unwrap();
    drop(store);
    let store = Store::open(path).unwrap();
    let range = TimeRange::new(
        chrono::DateTime::from_timestamp(0, 0).unwrap(),
        chrono::DateTime::from_timestamp(150, 0).unwrap(),
    )
    .unwrap();
    let report = store.report(id, range).await.unwrap();
    assert_eq!(report.movement_seconds, 60.0);
    assert_eq!(report.pause_seconds, 30.0);
    assert_eq!(report.unknown_seconds, 60.0);
    assert!((report.distance_m - 222.390).abs() < 0.01);
    assert_eq!(report.samples.len(), 5);
}

#[tokio::test]
async fn real_client_sends_every_thirty_seconds_even_when_paused_and_cpu_logs_at_120() {
    let directory = TestDirectory::new();
    let store = Store::open(":memory:").unwrap();
    let log_path = directory.0.join("cpu.jsonl");
    let server = RunningServer::start("127.0.0.1:0", store.clone(), &log_path)
        .await
        .unwrap();
    let route =
        Scenario::parse("secondi,latitudine,longitudine\n0,45,9\n30,45.001,9\n600,45.002,9\n")
            .unwrap();
    let client = RunningClient::start(server.address.to_string(), Some(("test.csv".into(), route)));
    let mut state = client.state.clone();
    client_until(&mut state, |s| s.connected).await;
    client
        .actions
        .send(ClientAction::Register {
            username: "driver".into(),
            password: "password-test".into(),
        })
        .await
        .unwrap();
    client_until(&mut state, |s| {
        s.notice.contains("Registrazione completata")
    })
    .await;
    client
        .actions
        .send(ClientAction::Login {
            username: "driver".into(),
            password: "password-test".into(),
        })
        .await
        .unwrap();
    client_until(&mut state, |s| s.last_ack.is_some()).await;
    assert_eq!(state.borrow().status, VehicleStatus::Stopped);
    client.actions.send(ClientAction::Restart).await.unwrap();
    client_until(&mut state, |s| s.scenario_label == "In esecuzione").await;

    // Keep the executor runnable: network and SQLite use real I/O, while only
    // advance() should move the paused clock in this test.
    tokio::time::pause();
    let keep_clock = tokio::spawn(async {
        loop {
            tokio::task::yield_now().await;
        }
    });
    let before = state.borrow().last_ack;
    tokio::time::advance(Duration::from_secs(29)).await;
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    assert_eq!(state.borrow().last_ack, before);
    tokio::time::advance(Duration::from_secs(1)).await;
    client_until(&mut state, |s| s.status == VehicleStatus::Moving).await;
    client.actions.send(ClientAction::Pause).await.unwrap();
    client_until(&mut state, |s| s.scenario_label == "In pausa / pronto").await;
    for interval in 1..=6 {
        let before = state.borrow().last_ack;
        // Server UTC timestamps have millisecond precision, so let real time
        // advance briefly before comparing acknowledgement timestamps.
        std::thread::sleep(Duration::from_millis(2));
        tokio::time::advance(Duration::from_secs(30)).await;
        client_until(&mut state, |s| s.last_ack != before).await;
        if interval < 6 {
            assert_eq!(state.borrow().status, VehicleStatus::Moving);
        }
    }
    assert_eq!(state.borrow().status, VehicleStatus::Stopped);
    let record = std::fs::read_to_string(&log_path).unwrap();
    let records: Vec<serde_json::Value> = record
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 1);
    assert!(records[0]["wall_seconds"].as_f64().unwrap() >= 120.0);
    assert!(records[0]["cpu_total_seconds"].as_f64().unwrap() >= 0.0);
    assert_eq!(records[0]["connected_clients"], 1);
    keep_clock.abort();
    tokio::time::resume();
    client.actions.send(ClientAction::Logout).await.unwrap();
    client_until(&mut state, |s| s.username.is_none()).await;
    client.shutdown().await.unwrap();
    server.shutdown().await.unwrap();
}

#[tokio::test]
async fn authenticated_but_silent_client_expires_after_ninety_seconds() {
    let directory = TestDirectory::new();
    let server = RunningServer::start(
        "127.0.0.1:0",
        Store::open(":memory:").unwrap(),
        directory.0.join("cpu.jsonl"),
    )
    .await
    .unwrap();
    let mut state = server.state.clone();
    let mut client = WireClient::connect(&server).await;
    client.register_login("silent").await;
    let position = Coordinates::new(45.0, 9.0).unwrap();
    client
        .request(ClientCommand::Position {
            sequence: 1,
            position,
        })
        .await;
    server_until(&mut state, |s| {
        s.users.iter().any(|u| u.connected && u.position.is_some())
    })
    .await;
    tokio::time::pause();
    let keep_clock = tokio::spawn(async {
        loop {
            tokio::task::yield_now().await;
        }
    });
    tokio::time::advance(Duration::from_secs(89)).await;
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    assert!(state.borrow().users[0].connected);
    tokio::time::advance(Duration::from_secs(2)).await;
    server_until(&mut state, |s| !s.users[0].connected).await;
    assert_eq!(state.borrow().users[0].status, VehicleStatus::Disconnected);
    keep_clock.abort();
    tokio::time::resume();
    server.shutdown().await.unwrap();
}
