pub mod analysis;
pub mod client;
pub mod models;
pub mod protocol;
pub mod scenario;
pub mod server;
pub mod storage;
pub mod ui;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
