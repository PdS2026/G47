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

/// The partial frame belongs to the reader, so cancelling `receive` in select!
/// does not lose bytes already consumed from the socket.
pub struct JsonReader<R> {
    reader: BufReader<R>,
    partial: Vec<u8>,
}

impl<R: AsyncRead + Unpin> JsonReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader: BufReader::new(reader),
            partial: Vec::new(),
        }
    }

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
