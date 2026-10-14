use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{fmt, time::Duration};
use tokio::time::Instant;

pub const POSITION_INTERVAL: Duration = Duration::from_secs(30);
pub const STOP_AFTER: Duration = Duration::from_secs(180);
pub const DISCONNECT_AFTER: Duration = Duration::from_secs(90);
pub const CPU_INTERVAL: Duration = Duration::from_secs(120);
pub const MAX_MESSAGE_CHARS: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coordinates {
    pub latitude: f64,
    pub longitude: f64,
}

impl Coordinates {
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, String> {
        let point = Self {
            latitude,
            longitude,
        };
        point.validate()?;
        Ok(point)
    }

    pub fn validate(self) -> Result<(), String> {
        if !self.latitude.is_finite()
            || !(-90.0..=90.0).contains(&self.latitude)
            || !self.longitude.is_finite()
            || !(-180.0..=180.0).contains(&self.longitude)
        {
            return Err(
                "Coordinate non valide: latitudine [-90,90], longitudine [-180,180]".into(),
            );
        }
        Ok(())
    }

    /// Great-circle distance on a sphere, adequate for simulated routes.
    pub fn distance_m(self, other: Self) -> f64 {
        let lat_delta = (other.latitude - self.latitude).to_radians();
        let lon_delta = (other.longitude - self.longitude).to_radians();
        let a = (lat_delta / 2.0).sin().powi(2)
            + self.latitude.to_radians().cos()
                * other.latitude.to_radians().cos()
                * (lon_delta / 2.0).sin().powi(2);
        6_371_008.8 * 2.0 * a.clamp(0.0, 1.0).sqrt().asin()
    }

    pub fn interpolate(self, other: Self, fraction: f64) -> Self {
        let longitude_delta = (other.longitude - self.longitude + 180.0).rem_euclid(360.0) - 180.0;
        Self {
            latitude: self.latitude + (other.latitude - self.latitude) * fraction,
            longitude: (self.longitude + longitude_delta * fraction + 180.0).rem_euclid(360.0)
                - 180.0,
        }
    }
}

impl fmt::Display for Coordinates {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.6}, {:.6}", self.latitude, self.longitude)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VehicleStatus {
    #[default]
    Disconnected,
    Stopped,
    Moving,
}

impl fmt::Display for VehicleStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Disconnected => "Sconnesso",
            Self::Stopped => "Fermo",
            Self::Moving => "In movimento",
        })
    }
}

pub struct MovementTracker {
    pub position: Coordinates,
    pub status: VehicleStatus,
    last_change: Instant,
}

impl MovementTracker {
    pub fn new(position: Coordinates, now: Instant) -> Self {
        Self {
            position,
            status: VehicleStatus::Stopped,
            last_change: now,
        }
    }

    pub fn observe(&mut self, position: Coordinates, now: Instant) -> VehicleStatus {
        if position != self.position {
            self.status = VehicleStatus::Moving;
            self.last_change = now;
        } else if now.duration_since(self.last_change) >= STOP_AFTER {
            self.status = VehicleStatus::Stopped;
        }
        self.position = position;
        self.status
    }
}

#[derive(Clone, Debug)]
pub struct UserView {
    pub id: i64,
    pub username: String,
    pub connected: bool,
    pub status: VehicleStatus,
    pub position: Option<Coordinates>,
    pub last_seen: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug)]
pub struct PositionSample {
    pub session_id: i64,
    pub sequence: u64,
    pub at: DateTime<Utc>,
    pub position: Coordinates,
}

pub fn validate_username(username: &str) -> Result<(), String> {
    if !(3..=32).contains(&username.len())
        || !username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("Username: 3-32 caratteri ASCII, lettere, numeri, _ oppure -".into());
    }
    Ok(())
}

pub fn validate_password(password: &str) -> Result<(), String> {
    if !(8..=128).contains(&password.chars().count()) {
        return Err("Password: da 8 a 128 caratteri".into());
    }
    Ok(())
}

pub fn validate_message(message: &str) -> Result<(), String> {
    if message.trim().is_empty()
        || message.chars().count() > MAX_MESSAGE_CHARS
        || message.chars().any(char::is_control)
    {
        return Err("Messaggio: 1-1000 caratteri, senza caratteri di controllo".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_and_distance() {
        assert!(Coordinates::new(f64::NAN, 0.0).is_err());
        assert!(Coordinates::new(91.0, 0.0).is_err());
        assert!(Coordinates::new(0.0, f64::INFINITY).is_err());
        let a = Coordinates::new(0.0, 0.0).unwrap();
        let b = Coordinates::new(0.0, 1.0).unwrap();
        assert!((a.distance_m(b) - 111_195.08).abs() < 1.0);
        assert_eq!(a.distance_m(a), 0.0);
    }

    #[tokio::test(start_paused = true)]
    async fn stop_requires_exactly_three_minutes_and_movement_resets_timer() {
        let a = Coordinates::new(45.0, 9.0).unwrap();
        let b = Coordinates::new(45.1, 9.0).unwrap();
        let mut tracker = MovementTracker::new(a, Instant::now());
        assert_eq!(tracker.status, VehicleStatus::Stopped);
        assert_eq!(tracker.observe(b, Instant::now()), VehicleStatus::Moving);
        tokio::time::advance(Duration::from_secs(179)).await;
        assert_eq!(tracker.observe(b, Instant::now()), VehicleStatus::Moving);
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(tracker.observe(b, Instant::now()), VehicleStatus::Stopped);
        assert_eq!(tracker.observe(a, Instant::now()), VehicleStatus::Moving);
        tokio::time::advance(Duration::from_secs(100)).await;
        tracker.observe(b, Instant::now());
        tokio::time::advance(Duration::from_secs(100)).await;
        assert_eq!(tracker.observe(b, Instant::now()), VehicleStatus::Moving);
    }
}
