use super::{
    ACCENT, Field, Form, FormResult, TerminalSession, block, duration, header, help, history,
    quit_key, too_small,
};
use crate::{
    Result,
    client::{ClientAction, ClientSnapshot, RunningClient},
    models::{validate_message, validate_password, validate_username},
};
use chrono::Local;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Color, Style},
    text::Line,
    widgets::{Paragraph, Tabs, Wrap},
};
use tokio::sync::mpsc;

const HELP: &str = "CLIENT GEORUGGINE\n\n1 Veicolo   2 Messaggi   Tab cambia schermata\nF: carica scenario CSV (prima del login)\nC: registra un nuovo account\nA: accedi con username e password\nR: ricollegati se il server non è raggiungibile\n\nS: avvia o riavvia lo scenario dall'inizio\nP: metti in pausa o riprendi lo scenario\nM: scrivi un messaggio al server\nL: logout\nFreccia su/giù: scorri messaggi\n\nLa posizione viene inviata ogni 30 secondi,\nanche durante le pause e alla fine del percorso.\nCaricare un altro scenario richiede il logout.\nLa disconnessione sospende la simulazione.\n\nQ o Ctrl+C: esci";

enum DialogKind {
    Register,
    Login,
    Scenario,
    Message,
}
struct Dialog {
    kind: DialogKind,
    form: Form,
}

#[derive(Default)]
struct View {
    tab: usize,
    scroll: usize,
    dialog: Option<Dialog>,
    show_help: bool,
    notice: String,
}

pub async fn run(client: &RunningClient, address: &str) -> Result<()> {
    let (mut terminal, mut input) = TerminalSession::enter()?;
    let mut updates = client.state.clone();
    let mut snapshot = updates.borrow_and_update().clone();
    let mut view = View {
        notice: snapshot.notice.clone(),
        ..View::default()
    };
    loop {
        terminal
            .terminal
            .draw(|frame| draw(frame, &snapshot, &view, address))?;
        tokio::select! {
            changed = updates.changed() => {
                if changed.is_err() { return Err("Attività client terminata".into()); }
                let next = updates.borrow_and_update().clone();
                if next.notice != snapshot.notice { view.notice = next.notice.clone(); }
                snapshot = next;
            }
            event = input.recv() => match event {
                Some(Ok(Event::Key(key))) if key.kind == KeyEventKind::Press => {
                    if handle_key(&mut view, &snapshot, key, &client.actions) { return Ok(()); }
                }
                Some(Ok(_)) => {},
                Some(Err(error)) => return Err(error.into()),
                None => return Err("Input terminale non disponibile".into()),
            },
            _ = tokio::signal::ctrl_c() => return Ok(()),
        }
    }
}

fn handle_key(
    view: &mut View,
    snapshot: &ClientSnapshot,
    key: KeyEvent,
    actions: &mpsc::Sender<ClientAction>,
) -> bool {
    if quit_key(key) {
        return true;
    }
    if let Some(mut dialog) = view.dialog.take() {
        match dialog.form.key(key) {
            FormResult::Continue => view.dialog = Some(dialog),
            FormResult::Cancel => {}
            FormResult::Submit => {
                let action = match dialog.kind {
                    DialogKind::Register | DialogKind::Login => {
                        let username = dialog.form.fields[0].value.trim().to_string();
                        let password = dialog.form.fields[1].value.clone();
                        validate_username(&username)
                            .and_then(|_| validate_password(&password))
                            .map(|_| {
                                if matches!(dialog.kind, DialogKind::Register) {
                                    ClientAction::Register { username, password }
                                } else {
                                    ClientAction::Login { username, password }
                                }
                            })
                    }
                    DialogKind::Scenario => {
                        let path = dialog.form.fields[0].value.trim().to_string();
                        if path.is_empty() {
                            Err("Indicare il percorso del file CSV".into())
                        } else {
                            Ok(ClientAction::LoadScenario { path })
                        }
                    }
                    DialogKind::Message => {
                        let text = dialog.form.fields[0].value.trim().to_string();
                        validate_message(&text).map(|_| ClientAction::Message { text })
                    }
                };
                match action.and_then(|action| {
                    actions
                        .try_send(action)
                        .map_err(|_| "Client occupato, riprovare".to_string())
                }) {
                    Ok(()) => view.notice = "Operazione in corso...".into(),
                    Err(error) => {
                        dialog.form.error = error;
                        view.dialog = Some(dialog);
                    }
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
    let action = match key.code {
        KeyCode::Char('q') => return true,
        KeyCode::Char('?') | KeyCode::F(1) => {
            view.show_help = true;
            None
        }
        KeyCode::Tab => {
            view.tab = (view.tab + 1) % 2;
            None
        }
        KeyCode::Char('1') => {
            view.tab = 0;
            None
        }
        KeyCode::Char('2') => {
            view.tab = 1;
            None
        }
        KeyCode::Char('f') if snapshot.username.is_none() && !snapshot.busy => {
            let path = if snapshot.scenario_path.is_empty() {
                "scenarios/milano.csv"
            } else {
                &snapshot.scenario_path
            };
            view.dialog = Some(Dialog {
                kind: DialogKind::Scenario,
                form: Form::new(
                    "Carica scenario CSV",
                    vec![Field::new("Percorso del file", path, 1024)],
                ),
            });
            None
        }
        KeyCode::Char('c') if snapshot.username.is_none() && !snapshot.busy => {
            view.dialog = Some(Dialog {
                kind: DialogKind::Register,
                form: Form::new(
                    "Registra account",
                    vec![
                        Field::new("Username (3-32 caratteri)", "", 32),
                        Field::password(),
                    ],
                ),
            });
            None
        }
        KeyCode::Char('a') if snapshot.username.is_none() && !snapshot.busy => {
            view.dialog = Some(Dialog {
                kind: DialogKind::Login,
                form: Form::new(
                    "Login",
                    vec![Field::new("Username", "", 32), Field::password()],
                ),
            });
            None
        }
        KeyCode::Char('m') if snapshot.username.is_some() => {
            view.dialog = Some(Dialog {
                kind: DialogKind::Message,
                form: Form::new("Messaggio al server", vec![Field::new("Testo", "", 1000)]),
            });
            None
        }
        KeyCode::Char('s') => Some(ClientAction::Restart),
        KeyCode::Char('p') => Some(ClientAction::Pause),
        KeyCode::Char('r') => Some(ClientAction::Connect),
        KeyCode::Char('l') => Some(ClientAction::Logout),
        KeyCode::Up => {
            view.scroll = view.scroll.saturating_add(1).min(30_000);
            None
        }
        KeyCode::Down => {
            view.scroll = view.scroll.saturating_sub(1);
            None
        }
        _ => None,
    };
    if let Some(action) = action
        && actions.try_send(action).is_err()
    {
        view.notice = "Client occupato, riprovare".into();
    }
    false
}

fn draw(frame: &mut Frame, snapshot: &ClientSnapshot, view: &View, address: &str) {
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
    frame.render_widget(
        Paragraph::new(header(
            "GEORUGGINE / CLIENT",
            &format!(
                "{address} | {}",
                if snapshot.connected {
                    "Connesso"
                } else {
                    "Scollegato"
                }
            ),
        )),
        areas[0],
    );
    frame.render_widget(
        Tabs::new(["1 Veicolo", "2 Messaggi"])
            .select(view.tab)
            .highlight_style(Style::default().fg(ACCENT)),
        areas[1],
    );
    if view.tab == 0 {
        if snapshot.username.is_none() {
            let text = format!(
                "Benvenuto in GeoRuggine\n\nF: carica un percorso CSV\nC: registra un account\nA: accedi\nR: collega nuovamente il client\n\nScenario: {}\n{}\n\nUsername e password vengono inseriti nei moduli della TUI.",
                if snapshot.scenario_path.is_empty() {
                    "nessuno"
                } else {
                    &snapshot.scenario_path
                },
                if snapshot.busy {
                    "Richiesta in corso, attendere..."
                } else {
                    "Caricare uno scenario prima del login."
                }
            );
            frame.render_widget(
                Paragraph::new(text)
                    .block(block("Accesso e configurazione"))
                    .wrap(Wrap { trim: false }),
                areas[2],
            );
        } else {
            let parts =
                Layout::vertical([Constraint::Length(7), Constraint::Min(3)]).split(areas[2]);
            let status = if snapshot.last_ack.is_none() {
                "In attesa di conferma".to_string()
            } else {
                snapshot.status.to_string()
            };
            let position = snapshot
                .position
                .map_or("—".into(), |point| point.to_string());
            let ack = snapshot.last_ack.map_or("nessuna".into(), |at| {
                at.with_timezone(&Local).format("%H:%M:%S").to_string()
            });
            let next = snapshot
                .next_send_seconds
                .map_or("—".into(), |seconds| format!("{seconds} s"));
            frame.render_widget(
                Paragraph::new(format!(
                    "Utente: {}\nStato rilevato dal server: {status}\nPosizione simulata: {position}\nUltima conferma: {ack} | Prossimo invio: {next}",
                    snapshot.username.as_deref().unwrap_or("")
                ))
                .block(block("Veicolo"))
                .wrap(Wrap { trim: false }),
                parts[0],
            );
            frame.render_widget(
                Paragraph::new(format!(
                    "File: {}\n{} — {} / {}\n\nS: avvia da inizio | P: pausa/riprendi\nM: messaggio al server | L: logout\n\nLe posizioni continuano a essere inviate durante le pause.",
                    snapshot.scenario_path,
                    snapshot.scenario_label,
                    duration(snapshot.elapsed_seconds as f64),
                    duration(snapshot.duration_seconds as f64)
                ))
                .block(block("Simulazione"))
                .wrap(Wrap { trim: false }),
                parts[1],
            );
        }
    } else {
        history(
            frame,
            areas[2],
            "Conversazione con il server — M scrivi | ↑↓ scorri",
            &snapshot.messages,
            view.scroll,
        );
    }
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(view.notice.clone(), Style::default().fg(Color::Yellow)),
            Line::raw(
                "F: scenario | C: registra | A: login | S/P: simulazione | M: messaggio | ?: aiuto | Q: esci",
            ),
        ])
        .wrap(Wrap { trim: false }),
        areas[3],
    );
    if view.show_help {
        help(frame, HELP);
    }
    if let Some(dialog) = &view.dialog {
        dialog.form.draw(frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn login_vehicle_and_messages_render_on_small_terminals() {
        for (width, height) in [(100, 30), (60, 18), (20, 5)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut snapshot = ClientSnapshot::default();
            let mut view = View::default();
            terminal
                .draw(|frame| draw(frame, &snapshot, &view, "localhost:7878"))
                .unwrap();
            snapshot.username = Some("alice".into());
            terminal
                .draw(|frame| draw(frame, &snapshot, &view, "localhost:7878"))
                .unwrap();
            view.tab = 1;
            terminal
                .draw(|frame| draw(frame, &snapshot, &view, "localhost:7878"))
                .unwrap();
        }
    }
}
