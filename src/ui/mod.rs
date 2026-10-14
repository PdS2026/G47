pub mod client;
pub mod server;

use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use tokio::sync::mpsc;

pub const ACCENT: Color = Color::Cyan;
pub type AppTerminal = Terminal<CrosstermBackend<io::Stdout>>;

pub struct TerminalSession {
    pub terminal: AppTerminal,
    stop_input: Arc<AtomicBool>,
    input_thread: Option<thread::JoinHandle<()>>,
}

impl TerminalSession {
    pub fn enter() -> io::Result<(Self, mpsc::Receiver<io::Result<Event>>)> {
        enable_raw_mode()?;
        if let Err(error) = execute!(io::stdout(), EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(error);
        }
        let previous_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore_terminal();
            previous_hook(info);
        }));
        let terminal = match Terminal::new(CrosstermBackend::new(io::stdout())) {
            Ok(terminal) => terminal,
            Err(error) => {
                restore_terminal();
                return Err(error);
            }
        };
        let stop_input = Arc::new(AtomicBool::new(false));
        let stop = stop_input.clone();
        let (tx, rx) = mpsc::channel(128);
        let input_thread = thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let result = match event::poll(Duration::from_millis(100)) {
                    Ok(false) => continue,
                    Ok(true) => event::read(),
                    Err(error) => Err(error),
                };
                let failed = result.is_err();
                if matches!(
                    tx.try_send(result),
                    Err(mpsc::error::TrySendError::Closed(_))
                ) || failed
                {
                    break;
                }
            }
        });
        Ok((
            Self {
                terminal,
                stop_input,
                input_thread: Some(input_thread),
            },
            rx,
        ))
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        self.stop_input.store(true, Ordering::Relaxed);
        if let Some(thread) = self.input_thread.take() {
            let _ = thread.join();
        }
        restore_terminal();
    }
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
}

pub fn quit_key(key: KeyEvent) -> bool {
    key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
}

pub fn block(title: impl Into<String>) -> Block<'static> {
    Block::bordered()
        .title(title.into())
        .border_style(Style::default().fg(Color::DarkGray))
}

pub fn popup_area(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

pub fn too_small(frame: &mut Frame) -> bool {
    if frame.area().width < 60 || frame.area().height < 18 {
        frame.render_widget(
            Paragraph::new("GeoRuggine\nAllargare il terminale ad almeno 60 × 18.\nCtrl+C: uscita"),
            frame.area(),
        );
        return true;
    }
    false
}

#[derive(Clone)]
pub struct Field {
    pub label: String,
    pub value: String,
    pub secret: bool,
    pub max_chars: usize,
}

impl Field {
    pub fn new(label: &str, value: impl Into<String>, max_chars: usize) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            secret: false,
            max_chars,
        }
    }

    pub fn password() -> Self {
        Self {
            label: "Password (8-128 caratteri)".into(),
            value: String::new(),
            secret: true,
            max_chars: 128,
        }
    }
}

pub enum FormResult {
    Continue,
    Submit,
    Cancel,
}

pub struct Form {
    pub title: String,
    pub fields: Vec<Field>,
    pub focus: usize,
    pub error: String,
}

impl Form {
    pub fn new(title: impl Into<String>, fields: Vec<Field>) -> Self {
        Self {
            title: title.into(),
            fields,
            focus: 0,
            error: String::new(),
        }
    }

    pub fn key(&mut self, key: KeyEvent) -> FormResult {
        match key.code {
            KeyCode::Esc => return FormResult::Cancel,
            KeyCode::Tab | KeyCode::Down => self.focus = (self.focus + 1) % self.fields.len(),
            KeyCode::BackTab | KeyCode::Up => {
                self.focus = (self.focus + self.fields.len() - 1) % self.fields.len()
            }
            KeyCode::Enter => return FormResult::Submit,
            KeyCode::Backspace => {
                self.fields[self.focus].value.pop();
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.fields[self.focus].value.clear()
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                    && !c.is_control() =>
            {
                let field = &mut self.fields[self.focus];
                if field.value.chars().count() < field.max_chars {
                    field.value.push(c);
                }
            }
            _ => {}
        }
        FormResult::Continue
    }

    pub fn draw(&self, frame: &mut Frame) {
        let area = popup_area(frame.area(), 76, (self.fields.len() * 3 + 5) as u16);
        frame.render_widget(Clear, area);
        let outer = block(self.title.clone()).border_style(Style::default().fg(ACCENT));
        let inner = outer.inner(area);
        frame.render_widget(outer, area);
        let mut constraints = vec![Constraint::Length(3); self.fields.len()];
        constraints.push(Constraint::Min(2));
        let areas = Layout::vertical(constraints).split(inner);
        for (i, field) in self.fields.iter().enumerate() {
            let value = if field.secret {
                "*".repeat(field.value.chars().count())
            } else {
                field.value.clone()
            };
            // Show the end of long input, where insertions happen.
            let visible: String = value
                .chars()
                .rev()
                .take(areas[i].width.saturating_sub(3) as usize)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let style = if i == self.focus {
                Style::default().fg(ACCENT)
            } else {
                Style::default()
            };
            frame.render_widget(
                Paragraph::new(format!(
                    "{visible}{}",
                    if i == self.focus { "▏" } else { "" }
                ))
                .block(block(field.label.clone()).border_style(style)),
                areas[i],
            );
        }
        let footer = if self.error.is_empty() {
            "Tab: campo  Invio: conferma  Esc: annulla  Ctrl+U: svuota"
        } else {
            &self.error
        };
        frame.render_widget(
            Paragraph::new(footer)
                .wrap(Wrap { trim: false })
                .style(Style::default().fg(Color::Yellow)),
            areas[self.fields.len()],
        );
    }
}

pub fn help(frame: &mut Frame, text: &'static str) {
    let area = popup_area(frame.area(), 80, 22);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(text)
            .block(block("Aiuto — Esc o ? per chiudere"))
            .wrap(Wrap { trim: false }),
        area,
    );
}

pub fn header(title: &str, subtitle: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!(" {title} "),
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::raw(subtitle.to_string()),
    ])
}

pub fn duration(seconds: f64) -> String {
    let seconds = seconds.max(0.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// Render wrapped history and retain access to long messages as well as older lines.
pub fn history(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    lines: &std::collections::VecDeque<String>,
    scroll: usize,
) {
    let width = area.width.saturating_sub(2).max(1) as usize;
    let mut wrapped = Vec::new();
    for line in lines {
        let chars: Vec<_> = line.chars().collect();
        for chunk in chars.chunks(width) {
            wrapped.push(Line::raw(chunk.iter().collect::<String>()));
        }
    }
    if wrapped.is_empty() {
        wrapped.push(Line::raw("Nessun messaggio"));
    }
    let height = area.height.saturating_sub(2) as usize;
    let end = wrapped
        .len()
        .saturating_sub(scroll.min(wrapped.len().saturating_sub(height)));
    let start = end.saturating_sub(height);
    frame.render_widget(
        Paragraph::new(wrapped[start..end].to_vec()).block(block(title)),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    #[test]
    fn password_is_masked_and_unicode_backspace_is_safe() {
        let mut form = Form::new("Login", vec![Field::password()]);
        form.fields[0].value = "segretaè".into();
        form.key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        assert_eq!(form.fields[0].value, "segreta");
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| form.draw(frame)).unwrap();
        let text = format!("{:?}", terminal.backend().buffer());
        assert!(!text.contains("segreta"));
        assert!(text.contains("*******"));
    }
}
