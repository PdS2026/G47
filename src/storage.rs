use crate::{
    Result,
    analysis::{Report, TimeRange},
    models::{
        Coordinates, PositionSample, UserView, VehicleStatus, validate_password, validate_username,
    },
};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use chrono::{DateTime, Utc};
use rand_core::OsRng;
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};

#[derive(Clone)]
pub struct Store(Arc<Mutex<Connection>>);

impl Store {
    /// Apre o crea il database SQLite al percorso indicato, attiva la modalità WAL e i vincoli
    /// di chiave esterna, inizializza le tabelle (`users`, `sessions`, `positions`) e chiude
    /// eventuali sessioni rimaste aperte da esecuzioni precedenti.
    ///
    /// # Ritorna
    /// - `Ok(Store)` con la connessione protetta da `Arc<Mutex<Connection>>`.
    /// - `Err(Box<dyn Error + Send + Sync>)` se l'apertura o l'inizializzazione del database fallisce.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let connection = Connection::open(path)?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS users (
                id INTEGER PRIMARY KEY,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sessions (
                id INTEGER PRIMARY KEY,
                user_id INTEGER NOT NULL REFERENCES users(id),
                started_at INTEGER NOT NULL,
                ended_at INTEGER
            );
            CREATE TABLE IF NOT EXISTS positions (
                id INTEGER PRIMARY KEY,
                user_id INTEGER NOT NULL REFERENCES users(id),
                session_id INTEGER NOT NULL REFERENCES sessions(id),
                sequence INTEGER NOT NULL,
                at INTEGER NOT NULL,
                latitude REAL NOT NULL,
                longitude REAL NOT NULL,
                UNIQUE(session_id, sequence)
            );
            CREATE INDEX IF NOT EXISTS positions_user_time ON positions(user_id, at);
            PRAGMA user_version = 1;
        ",
        )?;
        connection.execute(
            "UPDATE sessions SET ended_at = ?1 WHERE ended_at IS NULL",
            [Utc::now().timestamp_millis()],
        )?;
        Ok(Self(Arc::new(Mutex::new(connection))))
    }

    /// Esegue un'operazione sincrona sulla connessione SQLite all'interno di un thread
    /// bloccante (`tokio::task::spawn_blocking`) per non bloccare i worker asincroni di Tokio.
    ///
    /// # Ritorna
    /// - `Ok(T)` con il valore restituito dalla chiusura `operation`.
    /// - `Err(Box<dyn Error + Send + Sync>)` se il mutex è avvelenato, il task fallisce o la query restituisce errore.
    pub async fn run<T, F>(&self, operation: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        let connection = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let mut connection = connection.lock().map_err(|_| "Database non disponibile")?;
            operation(&mut connection)
        })
        .await?
    }

    /// Valida username e password, calcola l'hash Argon2id con salt casuale (`OsRng`)
    /// e inserisce il nuovo utente nella tabella `users`.
    ///
    /// # Ritorna
    /// - `Ok(i64)` con l'`id` univoco dell'utente appena registrato.
    /// - `Err(Box<dyn Error + Send + Sync>)` se i dati non sono validi, lo username esiste già o il database fallisce.
    pub async fn register(&self, username: String, password: String) -> Result<i64> {
        validate_username(&username)?;
        validate_password(&password)?;
        let hash = tokio::task::spawn_blocking(move || {
            let salt = SaltString::generate(&mut OsRng);
            Argon2::default()
                .hash_password(password.as_bytes(), &salt)
                .map(|hash| hash.to_string())
                .map_err(|_| "Impossibile criptare la password")
        })
        .await??;
        self.run(move |db| {
            match db.execute(
                "INSERT INTO users(username, password_hash) VALUES (?1, ?2)",
                params![username, hash],
            ) {
                Ok(_) => Ok(db.last_insert_rowid()),
                Err(rusqlite::Error::SqliteFailure(error, _))
                    if error.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    Err("Username già registrato".into())
                }
                Err(error) => Err(error.into()),
            }
        })
        .await
    }

    /// Verifica le credenziali di accesso confrontando la password fornita con l'hash Argon2id
    /// salvato nel database per lo `username` indicato.
    ///
    /// # Ritorna
    /// - `Ok(i64)` con l'`id` dell'utente autenticato.
    /// - `Err(Box<dyn Error + Send + Sync>)` se l'utente non esiste, la password è errata o il formato è invalido.
    pub async fn authenticate(&self, username: String, password: String) -> Result<i64> {
        validate_username(&username)?;
        validate_password(&password)?;
        let user: Option<(i64, String)> = self
            .run(move |db| {
                Ok(db
                    .query_row(
                        "SELECT id, password_hash FROM users WHERE username = ?1",
                        [username],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .optional()?)
            })
            .await?;
        let (id, hash) = user.ok_or("Credenziali non valide")?;
        tokio::task::spawn_blocking(move || {
            let hash = PasswordHash::new(&hash).map_err(|_| "Hash della password non valido")?;
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .map_err(|_| "Credenziali non valide")?;
            Ok::<_, &'static str>(id)
        })
        .await?
        .map_err(Into::into)
    }

    /// Carica l'elenco completo degli utenti registrati ordinati per username,
    /// associando a ciascuno l'ultima posizione nota registrata in `positions`.
    ///
    /// # Ritorna
    /// - `Ok(Vec<UserView>)` con gli utenti inizialmente impostati come `Disconnected`.
    /// - `Err(Box<dyn Error + Send + Sync>)` in caso di errore SQLite.
    pub async fn users(&self) -> Result<Vec<UserView>> {
        self.run(|db| {
            let mut query = db.prepare(
                "
                SELECT u.id, u.username, p.latitude, p.longitude, p.at FROM users u
                LEFT JOIN positions p ON p.id = (
                    SELECT id FROM positions WHERE user_id = u.id ORDER BY at DESC, id DESC LIMIT 1
                ) ORDER BY u.username",
            )?;
            let rows = query.query_map([], |row| {
                let latitude: Option<f64> = row.get(2)?;
                let longitude: Option<f64> = row.get(3)?;
                let at: Option<i64> = row.get(4)?;
                Ok(UserView {
                    id: row.get(0)?,
                    username: row.get(1)?,
                    connected: false,
                    status: VehicleStatus::Disconnected,
                    position: latitude
                        .zip(longitude)
                        .map(|(latitude, longitude)| Coordinates {
                            latitude,
                            longitude,
                        }),
                    last_seen: at.and_then(DateTime::from_timestamp_millis),
                })
            })?;
            Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
        })
        .await
    }

    /// Apre una nuova sessione nel database per l'utente `user_id` registrando il timestamp di inizio.
    ///
    /// # Ritorna
    /// - `Ok(i64)` con l'`id` della sessione creata nella tabella `sessions`.
    /// - `Err(Box<dyn Error + Send + Sync>)` se l'inserimento nel database fallisce.
    pub async fn start_session(&self, user_id: i64) -> Result<i64> {
        self.run(move |db| {
            db.execute(
                "INSERT INTO sessions(user_id, started_at) VALUES (?1, ?2)",
                params![user_id, Utc::now().timestamp_millis()],
            )?;
            Ok(db.last_insert_rowid())
        })
        .await
    }

    /// Chiude la sessione `session_id` impostando il timestamp di fine (`ended_at`) all'istante corrente.
    ///
    /// # Ritorna
    /// - `Ok(())` se l'aggiornamento è andato a buon fine.
    /// - `Err(Box<dyn Error + Send + Sync>)` in caso di errore SQLite.
    pub async fn end_session(&self, session_id: i64) -> Result<()> {
        self.run(move |db| {
            db.execute(
                "UPDATE sessions SET ended_at = ?1 WHERE id = ?2",
                params![Utc::now().timestamp_millis(), session_id],
            )?;
            Ok(())
        })
        .await
    }

    /// Valida e salva un campione di posizione nella tabella `positions` associandolo all'utente e alla sessione.
    ///
    /// # Ritorna
    /// - `Ok(())` se il campione è stato memorizzato nel database.
    /// - `Err(Box<dyn Error + Send + Sync>)` se le coordinate o la sequenza non sono valide o se il vincolo UNIQUE viene violato.
    pub async fn save_position(&self, user_id: i64, sample: PositionSample) -> Result<()> {
        sample.position.validate()?;
        let sequence = i64::try_from(sample.sequence).map_err(|_| "Sequenza fuori intervallo")?;
        self.run(move |db| {
            db.execute("INSERT INTO positions(user_id, session_id, sequence, at, latitude, longitude) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![user_id, sample.session_id, sequence, sample.at.timestamp_millis(), sample.position.latitude, sample.position.longitude])?;
            Ok(())
        }).await
    }

    /// Estrae dal database i campioni dell'utente `user_id` nell'intervallo `range` (con margine di `DISCONNECT_AFTER` = 90 s ai bordi),
    /// rilascia il lock sul database e calcola il report statistico in un thread dedicato (`spawn_blocking`).
    ///
    /// # Ritorna
    /// - `Ok(Report)` con le statistiche di movimento, i campioni e i segmenti calcolati.
    /// - `Err(Box<dyn Error + Send + Sync>)` se la query SQLite o il task di calcolo falliscono.
    pub async fn report(&self, user_id: i64, range: TimeRange) -> Result<Report> {
        let samples = self
            .run(move |db| {
                let mut query = db.prepare(
                    "SELECT session_id, sequence, at, latitude, longitude FROM positions
                WHERE user_id = ?1 AND at >= ?2 AND at <= ?3 ORDER BY at, id",
                )?;
                let margin = crate::models::DISCONNECT_AFTER.as_millis() as i64;
                let rows = query.query_map(
                    params![
                        user_id,
                        range.start.timestamp_millis().saturating_sub(margin),
                        range.end.timestamp_millis().saturating_add(margin)
                    ],
                    |row| {
                        let at: i64 = row.get(2)?;
                        Ok(PositionSample {
                            session_id: row.get(0)?,
                            sequence: u64::try_from(row.get::<_, i64>(1)?)
                                .map_err(|_| rusqlite::Error::InvalidQuery)?,
                            at: DateTime::from_timestamp_millis(at)
                                .ok_or(rusqlite::Error::InvalidQuery)?,
                            position: Coordinates {
                                latitude: row.get(3)?,
                                longitude: row.get(4)?,
                            },
                        })
                    },
                )?;
                let samples = rows.collect::<std::result::Result<Vec<_>, _>>()?;
                drop(query);
                Ok(samples)
            })
            .await?;
        Ok(tokio::task::spawn_blocking(move || Report::calculate(samples, range)).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn registration_hashes_password_and_rejects_duplicates() {
        let store = Store::open(":memory:").unwrap();
        let id = store
            .register("alice".into(), "password-test".into())
            .await
            .unwrap();
        assert_eq!(
            store
                .authenticate("alice".into(), "password-test".into())
                .await
                .unwrap(),
            id
        );
        assert!(
            store
                .authenticate("alice".into(), "wrong-password".into())
                .await
                .is_err()
        );
        assert!(
            store
                .register("alice".into(), "password-test".into())
                .await
                .is_err()
        );
        let hash: String = store
            .run(|db| Ok(db.query_row("SELECT password_hash FROM users", [], |row| row.get(0))?))
            .await
            .unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains("password-test"));
    }
}
