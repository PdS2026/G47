use super::{
    ACCENT, Field, Form, FormResult, TerminalSession, block, duration, header, help, history,
    quit_key, too_small,
};
use crate::{
    Result,
    analysis::{Period, Report, TimeRange},
    models::{VehicleStatus, validate_message},
    server::{RunningServer, ServerCommand, ServerSnapshot},
};
use chrono::Local;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Color, Style},
    text::Line,
    widgets::{Paragraph, Row, Table, TableState, Tabs, Wrap},
};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

const HELP: &str = "SERVER GEORUGGINE\n\n1 Flotta   2 Messaggi   3 Analisi   4 Eventi\nTab: schermata successiva\nFreccia su/giù: seleziona utente o scorri\nM: messaggio all'utente selezionato\nB: broadcast agli utenti connessi\n\nAnalisi dell'utente selezionato nella flotta:\nG: giorno corrente   W: settimana corrente\nN: mese corrente     I: date personalizzate\nV: alterna percorso e dettaglio degli intervalli\nPagSu/PagGiù: scorri dieci righe\n\nLe date seguono il fuso orario del server.\nLe statistiche sono stime dai campioni ogni 30 s.\nCPU: una misura su file ogni 120 secondi.\n\nQ o Ctrl+C: arresta server e chiude le sessioni";

enum DialogKind {
    Message(Option<i64>),
    Range,
}
struct Dialog {
    kind: DialogKind,
    form: Form,
}
type ReportReceiver = oneshot::Receiver<std::result::Result<Arc<Report>, String>>;

#[derive(Default)]
struct View {
    tab: usize,
    users: TableState,
    route: TableState,
    scroll: usize,
    dialog: Option<Dialog>,
    show_help: bool,
    show_segments: bool,
    report: Option<Arc<Report>>,
    report_user: String,
    pending_report: Option<ReportReceiver>,
    notice: String,
}

pub async fn run(server: &RunningServer) -> Result<()> {
    let (mut terminal, mut input) = TerminalSession::enter()?;
    let mut updates = server.state.clone();
    let mut snapshot = updates.borrow_and_update().clone();
    let mut view = View {
        notice: snapshot.notice.clone(),
        ..View::default()
    };
    view.users.select((!snapshot.users.is_empty()).then_some(0));
    loop {
        terminal
            .terminal
            .draw(|frame| draw(frame, &snapshot, &mut view, &server.address.to_string()))?;
        tokio::select! {
            changed = updates.changed() => {
                if changed.is_err() { return Err("Server terminato".into()); }
                let next = updates.borrow_and_update().clone();
                if next.notice != snapshot.notice { view.notice = next.notice.clone(); }
                snapshot = next;
                if view.users.selected().is_none() && !snapshot.users.is_empty() { view.users.select(Some(0)); }
            }
            event = input.recv() => match event {
                Some(Ok(Event::Key(key))) if key.kind == KeyEventKind::Press => {
                    if handle_key(&mut view, &snapshot, key, &server.commands) { return Ok(()); }
                }
                Some(Ok(_)) => {},
                Some(Err(error)) => return Err(error.into()),
                None => return Err("Input terminale non disponibile".into()),
            },
            result = async {
                match &mut view.pending_report {
                    Some(receiver) => receiver.await,
                    None => std::future::pending().await,
                }
            } => {
                view.pending_report = None;
                match result {
                    Ok(Ok(report)) => {
                        view.report = Some(report);
                        view.route.select(Some(0));
                        view.notice = "Analisi completata. V: percorso/intervalli; frecce: scorri.".into();
                    }
                    Ok(Err(error)) => view.notice = format!("Analisi: {error}"),
                    Err(_) => view.notice = "Analisi interrotta".into(),
                }
            }
            _ = tokio::signal::ctrl_c() => return Ok(()),
        }
    }
}

fn handle_key(
    view: &mut View,
    snapshot: &ServerSnapshot,
    key: KeyEvent,
    commands: &mpsc::Sender<ServerCommand>,
) -> bool {
    if quit_key(key) {
        return true;
    }
    if let Some(mut dialog) = view.dialog.take() {
        match dialog.form.key(key) {
            FormResult::Cancel => {}
            FormResult::Continue => view.dialog = Some(dialog),
            FormResult::Submit => {
                let result = match dialog.kind {
                    DialogKind::Message(user_id) => {
                        let text = dialog.form.fields[0].value.trim().to_string();
                        validate_message(&text).and_then(|_| {
                            commands
                                .try_send(ServerCommand::Send { user_id, text })
                                .map_err(|_| "Server occupato: riprovare".to_string())
                        })
                    }
                    DialogKind::Range => {
                        TimeRange::dates(&dialog.form.fields[0].value, &dialog.form.fields[1].value)
                            .and_then(|range| analyze(view, snapshot, commands, range))
                    }
                };
                if let Err(error) = result {
                    dialog.form.error = error;
                    view.dialog = Some(dialog);
                }
            }
        }
        return false;
    }
    if view.show_help {
        if matches!(key.code, KeyCode::Esc | KeyCode::Char('?') | KeyCode::F(1)) {
            view.show_help = false;
        }
        return false;
    }
    match key.code {
        KeyCode::Char('q') => return true,
        KeyCode::Char('?') | KeyCode::F(1) => view.show_help = true,
        KeyCode::Tab => {
            view.tab = (view.tab + 1) % 4;
            view.scroll = 0;
        }
        KeyCode::Char(c @ '1'..='4') => {
            view.tab = c as usize - '1' as usize;
            view.scroll = 0;
        }
        KeyCode::Up | KeyCode::PageUp => navigate(
            view,
            snapshot,
            false,
            if key.code == KeyCode::PageUp { 10 } else { 1 },
        ),
        KeyCode::Down | KeyCode::PageDown => navigate(
            view,
            snapshot,
            true,
            if key.code == KeyCode::PageDown { 10 } else { 1 },
        ),
        KeyCode::Char('m') => {
            if let Some(user) = view.users.selected().and_then(|i| snapshot.users.get(i)) {
                if user.connected {
                    view.dialog = Some(Dialog {
                        kind: DialogKind::Message(Some(user.id)),
                        form: Form::new(
                            format!("Messaggio a {}", user.username),
                            vec![Field::new("Testo", "", 1000)],
                        ),
                    });
                } else {
                    view.notice = "L'utente selezionato è sconnesso".into();
                }
            } else {
                view.notice = "Selezionare un utente nella flotta".into();
            }
        }
        KeyCode::Char('b') => {
            view.dialog = Some(Dialog {
                kind: DialogKind::Message(None),
                form: Form::new(
                    "Broadcast a tutti gli utenti connessi",
                    vec![Field::new("Testo", "", 1000)],
                ),
            })
        }
        KeyCode::Char('g' | 'w' | 'n') => {
            let period = match key.code {
                KeyCode::Char('w') => Period::Week,
                KeyCode::Char('n') => Period::Month,
                _ => Period::Day,
            };
            if let Err(error) = TimeRange::current(period)
                .and_then(|range| analyze(view, snapshot, commands, range))
            {
                view.notice = error;
            }
        }
        KeyCode::Char('i') => {
            let date = Local::now().format("%Y-%m-%d").to_string();
            view.dialog = Some(Dialog {
                kind: DialogKind::Range,
                form: Form::new(
                    "Intervallo (date incluse, fuso del server)",
                    vec![
                        Field::new("Dal giorno AAAA-MM-GG", date.clone(), 10),
                        Field::new("Al giorno AAAA-MM-GG", date, 10),
                    ],
                ),
            });
        }
        KeyCode::Char('v') if view.tab == 2 => {
            view.show_segments = !view.show_segments;
            view.route.select(Some(0));
        }
        _ => {}
    }
    false
}

fn analyze(
    view: &mut View,
    snapshot: &ServerSnapshot,
    commands: &mpsc::Sender<ServerCommand>,
    range: TimeRange,
) -> std::result::Result<(), String> {
    if view.pending_report.is_some() {
        return Err("Analisi già in corso".into());
    }
    let user = view
        .users
        .selected()
        .and_then(|i| snapshot.users.get(i))
        .ok_or("Selezionare un utente nella flotta")?;
    let (reply, receiver) = oneshot::channel();
    commands
        .try_send(ServerCommand::Analyze {
            user_id: user.id,
            range,
            reply,
        })
        .map_err(|_| "Server occupato, riprovare")?;
    view.report_user = user.username.clone();
    view.report = None;
    view.pending_report = Some(receiver);
    view.tab = 2;
    view.notice = format!("Analisi di {} in corso...", user.username);
    Ok(())
}

fn navigate(view: &mut View, snapshot: &ServerSnapshot, down: bool, amount: usize) {
    let table = match view.tab {
        0 => Some((&mut view.users, snapshot.users.len())),
        2 => view.report.as_ref().map(|report| {
            (
                &mut view.route,
                if view.show_segments {
                    report.segments.len()
                } else {
                    report.samples.len()
                },
            )
        }),
        _ => None,
    };
    if let Some((state, len)) = table {
        if len > 0 {
            let selected = state.selected().unwrap_or(0);
            state.select(Some(if down {
                selected.saturating_add(amount).min(len - 1)
            } else {
                selected.saturating_sub(amount)
            }));
        }
    } else if down {
        view.scroll = view.scroll.saturating_sub(amount);
    } else {
        view.scroll = view.scroll.saturating_add(amount).min(30_000);
    }
}

fn draw(frame: &mut Frame, snapshot: &ServerSnapshot, view: &mut View, address: &str) {
    if too_small(frame) {
        return;
    }
    let areas = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Min(10),
        Constraint::Length(3),
    ])
    .split(frame.area());
    let connected = snapshot.users.iter().filter(|u| u.connected).count();
    frame.render_widget(
        Paragraph::new(header(
            "GEORUGGINE / SERVER",
            &format!(
                "{address} | {connected}/{} utenti connessi",
                snapshot.users.len()
            ),
        )),
        areas[0],
    );
    frame.render_widget(
        Tabs::new(["1 Flotta", "2 Messaggi", "3 Analisi", "4 Eventi"])
            .select(view.tab)
            .highlight_style(Style::default().fg(ACCENT)),
        areas[1],
    );
    match view.tab {
        0 => {
            let rows = snapshot.users.iter().map(|user| {
                let status = if user.connected && user.position.is_none() {
                    "In attesa di posizione".into()
                } else {
                    user.status.to_string()
                };
                let color = match user.status {
                    VehicleStatus::Disconnected => Color::DarkGray,
                    VehicleStatus::Stopped => Color::Yellow,
                    VehicleStatus::Moving => Color::Green,
                };
                Row::new(vec![
                    user.username.clone(),
                    status,
                    user.position.map_or("—".into(), |p| p.to_string()),
                    user.last_seen.map_or("—".into(), |t| {
                        t.with_timezone(&Local).format("%d/%m %H:%M:%S").to_string()
                    }),
                ])
                .style(Style::default().fg(color))
            });
            let table = Table::new(
                rows,
                [
                    Constraint::Percentage(20),
                    Constraint::Percentage(22),
                    Constraint::Percentage(35),
                    Constraint::Percentage(23),
                ],
            )
            .header(
                Row::new(["Utente", "Stato", "Coordinate", "Ultimo campione"])
                    .style(Style::default().fg(ACCENT)),
            )
            .block(block("Flotta — ↑↓ seleziona | M messaggio | G/W/N analisi"))
            .row_highlight_style(Style::default().bg(Color::DarkGray).fg(Color::White))
            .highlight_symbol("› ");
            frame.render_stateful_widget(table, areas[2], &mut view.users);
            if snapshot.users.is_empty() {
                let area = block("").inner(areas[2]);
                frame.render_widget(
                    Paragraph::new("\nNessun account. Aprire un client e registrarsi (F3)."),
                    area,
                );
            }
        }
        1 => history(
            frame,
            areas[2],
            "Messaggi — M diretto | B broadcast | ↑↓ scorri",
            &snapshot.messages,
            view.scroll,
        ),
        2 => draw_report(frame, areas[2], view),
        _ => {
            let parts =
                Layout::vertical([Constraint::Length(5), Constraint::Min(3)]).split(areas[2]);
            let cpu = snapshot.cpu.as_ref().map_or("Prima misura CPU dopo 120 secondi dall'avvio.".into(), |cpu| format!(
                "Ultima misura: {}\nCPU totale: {:.3} s | intervallo: {:.3} s / {:.1} s\nUso equivalente di un core: {:.2}% | client: {}",
                cpu.timestamp, cpu.cpu_total_seconds, cpu.cpu_interval_seconds, cpu.wall_seconds, cpu.cpu_percent_one_core, cpu.connected_clients));
            frame.render_widget(
                Paragraph::new(cpu).block(block("Tempo CPU del processo")),
                parts[0],
            );
            history(
                frame,
                parts[1],
                "Eventi — ↑↓ scorri",
                &snapshot.events,
                view.scroll,
            );
        }
    }
    frame.render_widget(Paragraph::new(vec![Line::raw(view.notice.clone()), Line::raw("Tab: schermata | M: diretto | B: broadcast | G/W/N/I: analisi | ?: aiuto | Q: esci")])
        .wrap(Wrap { trim: false }), areas[3]);
    if view.show_help {
        help(frame, HELP);
    }
    if let Some(dialog) = &view.dialog {
        dialog.form.draw(frame);
    }
}

fn draw_report(frame: &mut Frame, area: ratatui::layout::Rect, view: &mut View) {
    let Some(report) = &view.report else {
        frame.render_widget(Paragraph::new("Selezionare un utente nella flotta, poi:\n\nG: giorno corrente\nW: settimana corrente (da lunedì)\nN: mese corrente\nI: intervallo di date personalizzato\n\nLe analisi si aggiornano su richiesta.")
            .block(block("Analisi del movimento")).wrap(Wrap { trim: false }), area);
        return;
    };
    let parts = Layout::vertical([Constraint::Length(7), Constraint::Min(3)]).split(area);
    let speed = report
        .average_kmh()
        .map_or("non applicabile".into(), |speed| format!("{speed:.2} km/h"));
    let summary = format!(
        "{} — {} → {}\nDistanza: {:.3} km | Velocità media in movimento: {}\nMovimento: {} | Pause: {}\nTempo senza dati: {} | Campioni: {}\nStime ogni 30 s; nessun collegamento attraverso disconnessioni.",
        view.report_user,
        report
            .range
            .start
            .with_timezone(&Local)
            .format("%d/%m/%Y %H:%M"),
        report
            .range
            .end
            .with_timezone(&Local)
            .format("%d/%m/%Y %H:%M"),
        report.distance_m / 1000.0,
        speed,
        duration(report.movement_seconds),
        duration(report.pause_seconds),
        duration(report.unknown_seconds),
        report.samples.len()
    );
    frame.render_widget(
        Paragraph::new(summary)
            .block(block("Statistiche — G/W/N/I aggiorna periodo"))
            .wrap(Wrap { trim: false }),
        parts[0],
    );
    // Only format one page, even when a month contains tens of thousands of samples.
    let selected = view.route.selected().unwrap_or(0);
    let page_start = selected / 100 * 100;
    let mut visible_route = TableState::default();
    visible_route.select(Some(selected - page_start));
    let (rows, headers, title): (Vec<Row>, _, _) = if view.show_segments {
        (
            report
                .segments
                .iter()
                .skip(page_start)
                .take(100)
                .map(|s| {
                    Row::new(vec![
                        s.start
                            .with_timezone(&Local)
                            .format("%d/%m %H:%M:%S")
                            .to_string(),
                        s.end.with_timezone(&Local).format("%H:%M:%S").to_string(),
                        if s.moving {
                            "Movimento".into()
                        } else {
                            "Pausa".into()
                        },
                        format!(
                            "{:.1} m / {}",
                            s.distance_m,
                            duration((s.end - s.start).num_milliseconds() as f64 / 1000.0)
                        ),
                    ])
                })
                .collect(),
            ["Inizio", "Fine", "Tipo", "Distanza / durata"],
            "Intervalli osservati — V percorso | ↑↓ scorri",
        )
    } else {
        (
            report
                .samples
                .iter()
                .skip(page_start)
                .take(100)
                .map(|s| {
                    Row::new(vec![
                        s.at.with_timezone(&Local)
                            .format("%d/%m %H:%M:%S")
                            .to_string(),
                        s.session_id.to_string(),
                        format!("{:.6}", s.position.latitude),
                        format!("{:.6}", s.position.longitude),
                    ])
                })
                .collect(),
            ["Orario", "Sessione", "Latitudine", "Longitudine"],
            "Tragitto campionato — V intervalli | ↑↓ scorri",
        )
    };
    frame.render_stateful_widget(
        Table::new(
            rows,
            [
                Constraint::Percentage(28),
                Constraint::Percentage(18),
                Constraint::Percentage(24),
                Constraint::Percentage(30),
            ],
        )
        .header(Row::new(headers).style(Style::default().fg(ACCENT)))
        .block(block(title))
        .row_highlight_style(Style::default().bg(Color::DarkGray))
        .highlight_symbol("› "),
        parts[1],
        &mut visible_route,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn all_tabs_render_at_supported_and_small_sizes() {
        for (width, height) in [(100, 30), (60, 18), (20, 5)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut view = View::default();
            for tab in 0..4 {
                view.tab = tab;
                terminal
                    .draw(|frame| {
                        draw(
                            frame,
                            &ServerSnapshot::default(),
                            &mut view,
                            "127.0.0.1:7878",
                        )
                    })
                    .unwrap();
            }
        }
    }
}
