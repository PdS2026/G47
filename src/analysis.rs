use crate::models::{Coordinates, DISCONNECT_AFTER, PositionSample};
use chrono::{DateTime, Datelike, Days, Local, NaiveDate, TimeZone, Utc};

#[derive(Clone, Copy, Debug)]
pub struct TimeRange {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl TimeRange {
    /// Costruisce un nuovo intervallo temporale `[start, end]` verificando che l'inizio preceda la fine.
    ///
    /// # Ritorna
    /// - `Ok(TimeRange)` se `start < end`.
    /// - `Err(String)` se l'istante iniziale è uguale o successivo a quello finale.
    pub fn new(start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Self, String> {
        if start >= end {
            return Err("L'inizio deve precedere la fine dell'intervallo".into());
        }
        Ok(Self { start, end })
    }

    /// Calcola l'intervallo temporale del periodo corrente (`Day`, `Week` da lunedì o `Month`)
    /// partendo dalla mezzanotte nel fuso locale del server fino all'istante attuale.
    ///
    /// # Ritorna
    /// - `Ok(TimeRange)` con gli estremi convertiti in UTC.
    /// - `Err(String)` se la data o la mezzanotte locale non sono rappresentabili.
    pub fn current(period: Period) -> Result<Self, String> {
        let now = Local::now();
        let today = now.date_naive();
        let start = match period {
            Period::Day => today,
            Period::Week => today
                .checked_sub_days(Days::new(today.weekday().num_days_from_monday() as u64))
                .ok_or("Data fuori intervallo")?,
            Period::Month => today.with_day(1).ok_or("Mese non valido")?,
        };
        Self::new(local_midnight(start)?, now.with_timezone(&Utc))
    }

    /// Costruisce un intervallo temporale a partire da due date nel formato `AAAA-MM-GG` (incluse),
    /// limitando l'estremo finale all'istante attuale.
    ///
    /// # Ritorna
    /// - `Ok(TimeRange)` se le date sono valide e l'inizio precede la fine.
    /// - `Err(String)` se il formato data non è valido o l'intervallo risulta vuoto/invertito.
    pub fn dates(start: &str, end: &str) -> Result<Self, String> {
        let start = NaiveDate::parse_from_str(start, "%Y-%m-%d")
            .map_err(|_| "Data iniziale: usare AAAA-MM-GG")?;
        let end = NaiveDate::parse_from_str(end, "%Y-%m-%d")
            .map_err(|_| "Data finale: usare AAAA-MM-GG")?;
        let following = end
            .checked_add_days(Days::new(1))
            .ok_or("Data finale fuori intervallo")?;
        Self::new(
            local_midnight(start)?,
            local_midnight(following)?.min(Utc::now()),
        )
    }
}

/// Converte la mezzanotte (`00:00:00`) di una data locale del server nel corrispondente istante UTC.
///
/// # Ritorna
/// - `Ok(DateTime<Utc>)` con l'istante UTC corrispondente alla mezzanotte locale.
/// - `Err(String)` se l'orario locale non è valido o non è rappresentabile (es. transizione ora legale).
fn local_midnight(date: NaiveDate) -> Result<DateTime<Utc>, String> {
    Local
        .from_local_datetime(&date.and_hms_opt(0, 0, 0).ok_or("Ora non valida")?)
        .earliest()
        .map(|at| at.with_timezone(&Utc))
        .ok_or_else(|| "Mezzanotte non rappresentabile nel fuso locale del server".into())
}

#[derive(Clone, Copy)]
pub enum Period {
    Day,
    Week,
    Month,
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub from: Coordinates,
    pub to: Coordinates,
    pub moving: bool,
    pub distance_m: f64,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub range: TimeRange,
    pub samples: Vec<PositionSample>,
    pub segments: Vec<Segment>,
    pub distance_m: f64,
    pub movement_seconds: f64,
    pub pause_seconds: f64,
    pub unknown_seconds: f64,
}

impl Report {
    /// Elabora i campioni di posizione nell'intervallo `range` analizzando coppie consecutive della stessa sessione,
    /// ritagliando i segmenti ai bordi dell'intervallo e calcolando distanza, tempo in movimento, pause e tempo senza dati.
    ///
    /// # Ritorna
    /// - `Report`: il riepilogo completo con statistiche aggregate, campioni filtrati e segmenti calcolati.
    pub fn calculate(samples: Vec<PositionSample>, range: TimeRange) -> Self {
        let mut report = Self {
            range,
            samples: Vec::new(),
            segments: Vec::new(),
            distance_m: 0.0,
            movement_seconds: 0.0,
            pause_seconds: 0.0,
            unknown_seconds: 0.0,
        };
        for pair in samples.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let total_ms = (b.at - a.at).num_milliseconds();
            if a.session_id != b.session_id
                || a.sequence.checked_add(1) != Some(b.sequence)
                || total_ms <= 0
                || total_ms > DISCONNECT_AFTER.as_millis() as i64
            {
                continue;
            }
            let start = a.at.max(range.start);
            let end = b.at.min(range.end);
            if start >= end {
                continue;
            }
            let fraction_start = (start - a.at).num_milliseconds() as f64 / total_ms as f64;
            let fraction_end = (end - a.at).num_milliseconds() as f64 / total_ms as f64;
            let seconds = (end - start).num_milliseconds() as f64 / 1000.0;
            let moving = a.position != b.position;
            let distance_m = a.position.distance_m(b.position) * (fraction_end - fraction_start);
            if moving {
                report.movement_seconds += seconds;
            } else {
                report.pause_seconds += seconds;
            }
            report.distance_m += distance_m;
            report.segments.push(Segment {
                start,
                end,
                from: a.position.interpolate(b.position, fraction_start),
                to: a.position.interpolate(b.position, fraction_end),
                moving,
                distance_m,
            });
        }
        report.samples = samples
            .into_iter()
            .filter(|p| p.at >= range.start && p.at < range.end)
            .collect();
        report.unknown_seconds = ((range.end - range.start).num_milliseconds() as f64 / 1000.0
            - report.movement_seconds
            - report.pause_seconds)
            .max(0.0);
        report
    }

    /// Calcola la velocità media in km/h considerando esclusivamente il tempo trascorso in movimento.
    ///
    /// # Ritorna
    /// - `Some(f64)` con la velocità media in km/h se `movement_seconds > 0.0`.
    /// - `None` se il veicolo non si è mai mosso nell'intervallo analizzato.
    pub fn average_kmh(&self) -> Option<f64> {
        (self.movement_seconds > 0.0).then(|| self.distance_m / self.movement_seconds * 3.6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(seconds, 0).unwrap()
    }
    fn sample(seconds: i64, lon: f64, sequence: u64, session_id: i64) -> PositionSample {
        PositionSample {
            at: at(seconds),
            position: Coordinates::new(0.0, lon).unwrap(),
            sequence,
            session_id,
        }
    }

    #[test]
    fn known_route_pause_and_clipped_boundaries() {
        let report = Report::calculate(
            vec![
                sample(0, 0.0, 1, 1),
                sample(30, 0.01, 2, 1),
                sample(60, 0.01, 3, 1),
                sample(90, 0.02, 4, 1),
            ],
            TimeRange::new(at(15), at(75)).unwrap(),
        );
        assert_eq!(report.movement_seconds, 30.0);
        assert_eq!(report.pause_seconds, 30.0);
        assert_eq!(report.unknown_seconds, 0.0);
        assert!((report.distance_m - 1111.9508).abs() < 0.1);
        assert!((report.average_kmh().unwrap() - 133.434).abs() < 0.01);
        assert_eq!(report.segments[0].start, at(15));
        assert_eq!(report.segments[2].end, at(75));
    }

    #[test]
    fn no_bridges_across_sessions_missing_samples_or_long_gaps() {
        for next in [
            sample(30, 1.0, 2, 2),
            sample(30, 1.0, 3, 1),
            sample(100, 1.0, 2, 1),
        ] {
            let report = Report::calculate(
                vec![sample(0, 0.0, 1, 1), next],
                TimeRange::new(at(0), at(120)).unwrap(),
            );
            assert_eq!(report.distance_m, 0.0);
            assert_eq!(report.unknown_seconds, 120.0);
            assert_eq!(report.average_kmh(), None);
        }
    }

    #[test]
    fn empty_and_single_sample_are_unknown_not_stationary() {
        for samples in [vec![], vec![sample(30, 0.0, 1, 1)]] {
            let report = Report::calculate(samples, TimeRange::new(at(0), at(60)).unwrap());
            assert_eq!(report.pause_seconds, 0.0);
            assert_eq!(report.unknown_seconds, 60.0);
        }
    }
}
