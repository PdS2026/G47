use crate::models::{Coordinates, VehicleStatus};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

pub const MAX_FRAME_BYTES: usize = 16 * 1024;

#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub command: ClientCommand,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientCommand {
    Register {
        username: String,
        password: String,
    },
    Login {
        username: String,
        password: String,
    },
    Logout,
    Position {
        sequence: u64,
        position: Coordinates,
    },
    Message {
        text: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    Registered,
    LoggedIn {
        username: String,
    },
    LoggedOut,
    PositionStored {
        status: VehicleStatus,
        at: DateTime<Utc>,
    },
    MessageReceived,
    Error {
        message: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Response {
        id: u64,
        result: Reply,
    },
    Chat {
        from: String,
        text: String,
        broadcast: bool,
        at: DateTime<Utc>,
    },
    Notice {
        text: String,
    },
}

pub struct JsonReader<R> {
    reader: BufReader<R>,
    partial: Vec<u8>,
}

impl<R: AsyncRead + Unpin> JsonReader<R> {
    /// Avvolge uno stream di lettura asincrono in un `BufReader` e inizializza il buffer
    /// interno per ricomporre i frame NDJSON frammentati in modo cancel-safe.
    ///
    /// # Ritorna
    /// - `JsonReader<R>`: il nuovo lettore pronto a ricevere messaggi JSON.
    pub fn new(reader: R) -> Self {
        Self {
            reader: BufReader::new(reader),
            partial: Vec::new(),
        }
    }

    /// Legge dallo stream fino al carattere `\n` (massimo `MAX_FRAME_BYTES` = 16 KiB)
    /// e deserializza il frame JSON ricevuto nel tipo `T`.
    /// Conserva i byte parziali in `self.partial` se la future viene cancellata da `tokio::select!`.
    ///
    /// # Ritorna
    /// - `Ok(Some(T))` quando un messaggio JSON completo è stato letto e deserializzato.
    /// - `Ok(None)` se lo stream viene chiuso in modo pulito (EOF) senza byte in sospeso.
    /// - `Err(io::Error)` se il frame supera i 16 KiB, è troncato a EOF o non è JSON valido.
    pub async fn receive<T: DeserializeOwned>(&mut self) -> io::Result<Option<T>> {
        loop {
            let available = self.reader.fill_buf().await?;
            if available.is_empty() {
                return if self.partial.is_empty() {
                    Ok(None)
                } else {
                    Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Messaggio incompleto",
                    ))
                };
            }
            let newline = available.iter().position(|b| *b == b'\n');
            let count = newline.map_or(available.len(), |index| index + 1);
            if self.partial.len() + count > MAX_FRAME_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Messaggio troppo grande",
                ));
            }
            self.partial.extend_from_slice(&available[..count]);
            self.reader.consume(count);
            if newline.is_some() {
                let parsed = serde_json::from_slice(&self.partial).map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "Messaggio JSON non valido")
                });
                self.partial.clear();
                return parsed.map(Some);
            }
        }
    }
}

/// Serializza `value` in formato JSON, aggiunge il delimitatore di riga `\n`
/// e invia l'intero frame sullo stream di scrittura asincrono `writer`.
///
/// # Ritorna
/// - `Ok(())` se il frame è stato serializzato e scritto interamente sullo stream.
/// - `Err(io::Error)` se la serializzazione fallisce, il frame supera `MAX_FRAME_BYTES` (16 KiB) o la scrittura I/O fallisce.
pub async fn send_json<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    value: &T,
) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
    bytes.push(b'\n');
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Messaggio troppo grande",
        ));
    }
    writer.write_all(&bytes).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fragmented_coalesced_and_cancelled_reads() {
        let (mut writer, reader) = tokio::io::duplex(1024);
        let mut reader = JsonReader::new(reader);
        writer.write_all(b"{\"id\":1,").await.unwrap();
        assert!(
            tokio::time::timeout(
                std::time::Duration::from_millis(5),
                reader.receive::<Request>()
            )
            .await
            .is_err()
        );
        writer.write_all(b"\"command\":{\"type\":\"logout\"}}\n{\"id\":2,\"command\":{\"type\":\"logout\"}}\n").await.unwrap();
        assert_eq!(reader.receive::<Request>().await.unwrap().unwrap().id, 1);
        assert_eq!(reader.receive::<Request>().await.unwrap().unwrap().id, 2);
        drop(writer);
        assert!(reader.receive::<Request>().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn rejects_oversized_and_truncated_frames() {
        let oversized = vec![b'x'; MAX_FRAME_BYTES + 1];
        assert!(
            JsonReader::new(oversized.as_slice())
                .receive::<Request>()
                .await
                .is_err()
        );
        assert!(
            JsonReader::new(&b"{\"id\":1"[..])
                .receive::<Request>()
                .await
                .is_err()
        );
    }
}
