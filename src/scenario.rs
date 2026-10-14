use crate::models::Coordinates;
use std::{io::Read, path::Path, time::Duration};
use tokio::time::Instant;

const MAX_SCENARIO_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Waypoint {
    pub seconds: u64,
    pub position: Coordinates,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub points: Vec<Waypoint>,
}

impl Scenario {
    pub fn load(path: impl AsRef<Path>) -> crate::Result<Self> {
        let mut text = String::new();
        std::fs::File::open(path)?
            .take(MAX_SCENARIO_BYTES + 1)
            .read_to_string(&mut text)?;
        if text.len() as u64 > MAX_SCENARIO_BYTES {
            return Err("Scenario troppo grande (massimo 1 MiB)".into());
        }
        Self::parse(&text).map_err(Into::into)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        if lines.next().map(str::trim) != Some("secondi,latitudine,longitudine") {
            return Err("Intestazione attesa: secondi,latitudine,longitudine".into());
        }
        let mut points: Vec<Waypoint> = Vec::new();
        for (index, line) in lines.enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let invalid = || format!("Riga {} non valida", index + 2);
            let fields: Vec<_> = line.split(',').map(str::trim).collect();
            if fields.len() != 3 {
                return Err(invalid());
            }
            let seconds: u64 = fields[0].parse().map_err(|_| invalid())?;
            let position = Coordinates::new(
                fields[1].parse().map_err(|_| invalid())?,
                fields[2].parse().map_err(|_| invalid())?,
            )
            .map_err(|e| format!("Riga {}: {e}", index + 2))?;
            if seconds > u32::MAX as u64
                || points.last().is_some_and(|p| p.seconds >= seconds)
                || (points.is_empty() && seconds != 0)
            {
                return Err(format!(
                    "Riga {}: tempi crescenti, prima riga a 0 secondi",
                    index + 2
                ));
            }
            points.push(Waypoint { seconds, position });
        }
        if points.is_empty() {
            return Err("Lo scenario deve contenere almeno una posizione".into());
        }
        Ok(Self { points })
    }

    pub fn position_at(&self, elapsed: Duration) -> Coordinates {
        let index = self
            .points
            .partition_point(|p| p.seconds <= elapsed.as_secs());
        self.points[index.saturating_sub(1)].position
    }

    pub fn duration(&self) -> Duration {
        Duration::from_secs(
            self.points
                .last()
                .expect("validated nonempty scenario")
                .seconds,
        )
    }
}

pub struct Player {
    pub scenario: Scenario,
    accumulated: Duration,
    started: Option<Instant>,
}

impl Player {
    pub fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            accumulated: Duration::ZERO,
            started: None,
        }
    }

    pub fn elapsed(&self) -> Duration {
        (self.accumulated + self.started.map_or(Duration::ZERO, |at| at.elapsed()))
            .min(self.scenario.duration())
    }

    pub fn position(&self) -> Coordinates {
        self.scenario.position_at(self.elapsed())
    }

    pub fn restart(&mut self) {
        self.accumulated = Duration::ZERO;
        self.started = Some(Instant::now());
    }

    pub fn toggle_pause(&mut self) {
        if self.started.is_some() {
            self.accumulated = self.elapsed();
            self.started = None;
        } else {
            self.started = Some(Instant::now());
        }
    }

    pub fn pause(&mut self) {
        if self.started.is_some() {
            self.toggle_pause();
        }
    }

    pub fn label(&self) -> &'static str {
        if self.elapsed() >= self.scenario.duration() {
            "Terminato (posizione finale)"
        } else if self.started.is_some() {
            "In esecuzione"
        } else {
            "In pausa / pronto"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CSV: &str = "secondi,latitudine,longitudine\n0,45,9\n30,46,10\n240,47,11\n";

    #[test]
    fn validates_order_coordinates_and_empty_file() {
        assert!(Scenario::parse("secondi,latitudine,longitudine\n").is_err());
        assert!(Scenario::parse("secondi,latitudine,longitudine\n1,45,9").is_err());
        assert!(Scenario::parse("secondi,latitudine,longitudine\n0,45,9\n0,46,9").is_err());
        assert!(Scenario::parse("secondi,latitudine,longitudine\n0,NaN,9").is_err());
        let route = Scenario::parse(CSV).unwrap();
        assert_eq!(route.position_at(Duration::from_secs(239)).latitude, 46.0);
        assert_eq!(route.position_at(Duration::from_secs(900)).latitude, 47.0);
    }

    #[tokio::test(start_paused = true)]
    async fn pause_resume_and_finish_keep_position() {
        let mut player = Player::new(Scenario::parse(CSV).unwrap());
        player.restart();
        tokio::time::advance(Duration::from_secs(30)).await;
        player.pause();
        tokio::time::advance(Duration::from_secs(600)).await;
        assert_eq!(player.elapsed().as_secs(), 30);
        assert_eq!(player.position().latitude, 46.0);
        player.toggle_pause();
        tokio::time::advance(Duration::from_secs(300)).await;
        assert_eq!(player.position().latitude, 47.0);
        assert_eq!(player.elapsed().as_secs(), 240);
    }
}
