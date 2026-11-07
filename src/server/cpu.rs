use crate::Result;
use cpu_time::ProcessTime;
use serde::Serialize;
use std::{path::Path, time::Duration};
use tokio::{io::AsyncWriteExt, time::Instant};

#[derive(Clone, Debug, Default, Serialize)]
pub struct CpuRecord {
    pub timestamp: String,
    pub process_id: u32,
    pub wall_seconds: f64,
    pub cpu_total_seconds: f64,
    pub cpu_interval_seconds: f64,
    pub cpu_percent_one_core: f64,
    pub connected_clients: usize,
}

pub struct CpuLogger {
    file: tokio::fs::File,
    origin: ProcessTime,
    previous_cpu: Duration,
    previous_wall: Instant,
}

impl CpuLogger {
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        let file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .await?;
        Ok(Self {
            file,
            origin: ProcessTime::try_now()?,
            previous_cpu: Duration::ZERO,
            previous_wall: Instant::now(),
        })
    }

    pub async fn sample(&mut self, connected_clients: usize) -> Result<CpuRecord> {
        let cpu = self.origin.try_elapsed()?;
        let now = Instant::now();
        let wall_seconds = now.duration_since(self.previous_wall).as_secs_f64();
        let cpu_interval_seconds = cpu.saturating_sub(self.previous_cpu).as_secs_f64();
        let record = CpuRecord {
            timestamp: chrono::Utc::now().to_rfc3339(),
            process_id: std::process::id(),
            wall_seconds,
            cpu_total_seconds: cpu.as_secs_f64(),
            cpu_interval_seconds,
            cpu_percent_one_core: if wall_seconds > 0.0 {
                cpu_interval_seconds / wall_seconds * 100.0
            } else {
                0.0
            },
            connected_clients,
        };
        let mut bytes = serde_json::to_vec(&record)?;
        bytes.push(b'\n');
        self.file.write_all(&bytes).await?;
        self.file.flush().await?;
        self.previous_cpu = cpu;
        self.previous_wall = now;
        Ok(record)
    }
}
