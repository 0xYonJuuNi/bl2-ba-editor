//! Interactive badass-token distribution editor rendered with Ratatui.
//!
//! [`InteractiveSession`] contains the editable state and is independent of the
//! terminal. The terminal loop is a thin layer around that state so profile
//! changes are only persisted by an explicit save operation.

use std::{
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use crossterm::{
    cursor::{Hide, Show},
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{
        Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode,
    },
};
use ratatui::{
    Frame, Terminal,
    backend::{Backend, CrosstermBackend},
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders, Clear as ClearWidget, Paragraph},
};

use crate::profile::{data::ProfileData, entry::ProfileEntry, stats::STAT_COUNT};

use super::{
    backup,
    profile::{self, LoadedProfile, STAT_NAMES},
};

#[derive(Debug, Clone)]
struct RestoreDialog {
    backups: Vec<PathBuf>,
    selected: usize,
}

/// Editable state for one interactive profile session.
#[derive(Debug)]
pub struct InteractiveSession {
    path: PathBuf,
    entries: Vec<ProfileEntry>,
    data: ProfileData,
    selected: usize,
    dirty: bool,
    confirming_quit: bool,
    restore_dialog: Option<RestoreDialog>,
    message: Option<String>,
}

impl InteractiveSession {
    /// Load a profile without changing its file.
    pub fn load(path: &Path) -> Result<Self> {
        let loaded = profile::load_profile(path)
            .with_context(|| format!("Cannot load interactive profile: {}", path.display()))?;
        Ok(Self::from_loaded(path, &loaded))
    }

    /// Create a session from an already loaded profile.
    pub fn from_loaded(path: &Path, loaded: &LoadedProfile) -> Self {
        Self {
            path: path.to_path_buf(),
            entries: loaded.entries().to_vec(),
            data: loaded.data().clone(),
            selected: 0,
            dirty: false,
            confirming_quit: false,
            restore_dialog: None,
            message: None,
        }
    }

    pub fn data(&self) -> &ProfileData {
        &self.data
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn selected_name(&self) -> &'static str {
        STAT_NAMES[self.selected]
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn is_confirming_quit(&self) -> bool {
        self.confirming_quit
    }

    pub fn is_restore_dialog_open(&self) -> bool {
        self.restore_dialog.is_some()
    }

    pub fn restore_dialog_backups(&self) -> &[PathBuf] {
        self.restore_dialog
            .as_ref()
            .map(|dialog| dialog.backups.as_slice())
            .unwrap_or(&[])
    }

    pub fn restore_dialog_selected(&self) -> Option<usize> {
        self.restore_dialog.as_ref().map(|dialog| dialog.selected)
    }

    /// Request quitting, requiring confirmation when changes are unsaved.
    ///
    /// Returns true immediately for a clean session. For a dirty session, this
    /// opens the save/discard/abort confirmation prompt and returns false.
    pub fn request_quit(&mut self) -> bool {
        if self.dirty {
            self.confirming_quit = true;
            self.message = None;
            false
        } else {
            self.confirming_quit = false;
            true
        }
    }

    /// Cancel a pending quit and keep the editable session intact.
    pub fn cancel_quit(&mut self) {
        self.confirming_quit = false;
        self.message = Some("Quit cancelled; unsaved changes retained.".to_string());
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
    }

    /// Move selection down, wrapping at the end of the category list.
    pub fn select_next(&mut self) {
        self.selected = (self.selected + 1) % STAT_COUNT;
        self.message = None;
    }

    /// Move selection up, wrapping at the beginning of the category list.
    pub fn select_previous(&mut self) {
        self.selected = if self.selected == 0 {
            STAT_COUNT - 1
        } else {
            self.selected - 1
        };
        self.message = None;
    }

    /// Spend one available token on the selected category.
    pub fn spend_token(&mut self) -> Result<()> {
        self.data.add_bonus_tokens(self.selected, 1)?;
        self.dirty = true;
        self.message = Some(format!("Spent one token on {}.", self.selected_name()));
        Ok(())
    }

    /// Refund one token from the selected category.
    pub fn refund_token(&mut self) -> Result<()> {
        self.data.remove_bonus_tokens(self.selected, 1)?;
        self.dirty = true;
        self.message = Some(format!("Refunded one token from {}.", self.selected_name()));
        Ok(())
    }

    /// Refund every token allocated to the selected category.
    pub fn refund_all_tokens(&mut self) -> Result<()> {
        let tokens = self
            .data
            .stats()
            .token_count(self.selected)
            .expect("valid category index");
        if tokens == 0 {
            self.message = Some(format!(
                "No tokens to refund from {}.",
                self.selected_name()
            ));
            return Ok(());
        }

        self.data.remove_bonus_tokens(self.selected, tokens)?;
        self.dirty = true;
        self.message = Some(format!(
            "Refunded all {tokens} token(s) from {}.",
            self.selected_name()
        ));
        Ok(())
    }

    /// Invest every available token in the selected category.
    pub fn invest_all_tokens(&mut self) -> Result<()> {
        let tokens = self.data.badass_tokens();
        if tokens == 0 {
            self.message = Some("No available tokens to invest.".to_string());
            return Ok(());
        }

        self.data.add_bonus_tokens(self.selected, tokens)?;
        self.dirty = true;
        self.message = Some(format!(
            "Invested all {tokens} token(s) into {}.",
            self.selected_name()
        ));
        Ok(())
    }

    /// Write the current distribution to the profile file.
    ///
    /// The file is not touched by spending, refunding, or navigating. Saving an
    /// existing profile first creates a timestamped backup of its on-disk bytes.
    pub fn save(&mut self) -> Result<()> {
        if self.path.exists() {
            backup::create_backup(&self.path).with_context(|| {
                format!("Cannot create backup before saving {}", self.path.display())
            })?;
        }
        profile::save_profile(&self.path, &self.data, &self.entries)
            .with_context(|| format!("Cannot save profile: {}", self.path.display()))?;
        self.dirty = false;
        self.confirming_quit = false;
        self.message = Some("Profile saved.".to_string());
        Ok(())
    }

    /// Create a timestamped backup of the current on-disk profile.
    ///
    /// Backup deliberately does not save unsaved in-memory changes. The dirty
    /// flag and the editable distribution are left untouched.
    pub fn backup(&mut self) -> Result<PathBuf> {
        let backup = backup::create_backup(&self.path)?;
        self.message = Some(format!("Backup saved: {}", backup.display()));
        Ok(backup)
    }

    /// List backups and open the restore-selection dialog.
    pub fn show_restore_dialog(&mut self) -> Result<()> {
        let backups = backup::list_backups(&self.path)?;
        if backups.is_empty() {
            self.message = Some("No backups found.".to_string());
            return Ok(());
        }
        self.restore_dialog = Some(RestoreDialog {
            backups,
            selected: 0,
        });
        self.message = None;
        Ok(())
    }

    /// Close the restore dialog without changing the profile or dirty state.
    pub fn cancel_restore_dialog(&mut self) {
        self.restore_dialog = None;
        self.message = Some("Restore cancelled.".to_string());
    }

    fn select_next_backup(&mut self) {
        if let Some(dialog) = self.restore_dialog.as_mut()
            && !dialog.backups.is_empty()
        {
            dialog.selected = (dialog.selected + 1) % dialog.backups.len();
        }
    }

    fn select_previous_backup(&mut self) {
        if let Some(dialog) = self.restore_dialog.as_mut()
            && !dialog.backups.is_empty()
        {
            dialog.selected = if dialog.selected == 0 {
                dialog.backups.len() - 1
            } else {
                dialog.selected - 1
            };
        }
    }

    /// Restore the backup currently selected in the restore dialog.
    pub fn restore_selected_backup(&mut self) -> Result<PathBuf> {
        let backup = self
            .restore_dialog
            .as_ref()
            .and_then(|dialog| dialog.backups.get(dialog.selected))
            .cloned()
            .context("No backup selected")?;
        let restored = backup::restore_backup(&self.path, &backup)?;
        self.complete_restore(restored.clone())?;
        Ok(restored)
    }

    /// Delete the backup currently selected in the restore dialog.
    ///
    /// Deletion does not change the profile or its unsaved in-memory edits. The
    /// dialog remains open while other backups remain and closes after the last
    /// one is deleted.
    pub fn delete_selected_backup(&mut self) -> Result<PathBuf> {
        let backup = self
            .restore_dialog
            .as_ref()
            .and_then(|dialog| dialog.backups.get(dialog.selected))
            .cloned()
            .context("No backup selected")?;
        let deleted = backup::delete_backup(&self.path, &backup)?;
        let mut no_backups_remain = false;
        if let Some(dialog) = self.restore_dialog.as_mut() {
            dialog.backups.retain(|candidate| candidate != &deleted);
            if dialog.backups.is_empty() {
                no_backups_remain = true;
            } else {
                dialog.selected = dialog.selected.min(dialog.backups.len() - 1);
            }
        }
        if no_backups_remain {
            self.restore_dialog = None;
        }
        self.message = Some(if no_backups_remain {
            format!("Deleted backup: {}; no backups remain.", deleted.display())
        } else {
            format!("Deleted backup: {}", deleted.display())
        });
        Ok(deleted)
    }

    /// Restore the newest timestamped backup and reload the session from disk.
    ///
    /// Restoring replaces the on-disk profile, so any unsaved in-memory changes
    /// are discarded. A successful restore clears the dirty flag.
    pub fn restore(&mut self) -> Result<PathBuf> {
        let restored = backup::restore_newest(&self.path)?;
        self.complete_restore(restored.clone())?;
        Ok(restored)
    }

    fn complete_restore(&mut self, restored: PathBuf) -> Result<()> {
        let loaded = profile::load_profile(&self.path)
            .with_context(|| format!("Cannot reload restored profile: {}", self.path.display()))?;
        self.entries = loaded.entries().to_vec();
        self.data = loaded.data().clone();
        self.dirty = false;
        self.confirming_quit = false;
        self.restore_dialog = None;
        self.message = Some(format!(
            "Restored from {}; unsaved changes discarded.",
            restored.display()
        ));
        Ok(())
    }
}

/// Run the interactive editor until the user quits.
pub fn run(path: &Path) -> Result<()> {
    let mut session = InteractiveSession::load(path)?;
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Interactive mode requires a terminal"
    );

    let _terminal_guard = TerminalGuard::enter()?;
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend).context("Cannot initialize Ratatui terminal")?;
    terminal
        .clear()
        .context("Cannot clear interactive terminal")?;
    event_loop(&mut session, &mut terminal)
}

/// Restore the terminal even when rendering or input returns an error.
struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> Result<Self> {
        enable_raw_mode().context("Cannot enable terminal raw mode")?;
        let guard = Self;

        if let Err(error) = execute!(
            io::stdout(),
            EnterAlternateScreen,
            Hide,
            Clear(ClearType::All)
        ) {
            drop(guard);
            return Err(error).context("Cannot initialize interactive terminal");
        }

        Ok(guard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
    }
}

fn event_loop<B: Backend>(
    session: &mut InteractiveSession,
    terminal: &mut Terminal<B>,
) -> Result<()> {
    terminal
        .draw(|frame| draw(frame, session))
        .context("Cannot render interactive display")?;

    loop {
        if !event::poll(Duration::from_millis(200)).context("Cannot poll terminal input")? {
            continue;
        }

        let quit = match event::read().context("Cannot read terminal input")? {
            Event::Key(key) if key.kind != KeyEventKind::Release => handle_key(session, key),
            Event::Resize(_, _) => false,
            _ => false,
        };
        if quit {
            return Ok(());
        }

        terminal
            .draw(|frame| draw(frame, session))
            .context("Cannot render interactive display")?;
    }
}

/// Handle one key and return true when the session should exit.
fn handle_key(session: &mut InteractiveSession, key: KeyEvent) -> bool {
    if session.is_restore_dialog_open() {
        return match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                session.select_previous_backup();
                false
            }
            KeyCode::Down | KeyCode::Char('j') => {
                session.select_next_backup();
                false
            }
            KeyCode::Enter => {
                if let Err(error) = session.restore_selected_backup() {
                    session.set_message(format!("Restore failed: {error:#}"));
                }
                false
            }
            KeyCode::Char('d') => {
                if let Err(error) = session.delete_selected_backup() {
                    session.set_message(format!("Delete failed: {error:#}"));
                }
                false
            }
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => {
                session.cancel_restore_dialog();
                false
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                session.cancel_restore_dialog();
                session.request_quit()
            }
            _ => false,
        };
    }

    if session.is_confirming_quit() {
        return match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => match session.save() {
                Ok(()) => true,
                Err(error) => {
                    session.set_message(format!("Save failed: {error:#}"));
                    false
                }
            },
            KeyCode::Char('n') | KeyCode::Char('N') => true,
            KeyCode::Char('a') | KeyCode::Char('A') | KeyCode::Esc => {
                session.cancel_quit();
                false
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => true,
            _ => false,
        };
    }

    match key.code {
        KeyCode::Up | KeyCode::Char('k') => session.select_previous(),
        KeyCode::Down | KeyCode::Char('j') => session.select_next(),
        KeyCode::Left | KeyCode::Char('h') => {
            if let Err(error) = session.refund_token() {
                session.set_message(format!("Cannot refund token: {error:#}"));
            }
        }
        KeyCode::Right | KeyCode::Char('l') => {
            if let Err(error) = session.spend_token() {
                session.set_message(format!("Cannot spend token: {error:#}"));
            }
        }
        KeyCode::Char('r') => {
            if let Err(error) = session.refund_all_tokens() {
                session.set_message(format!("Cannot refund all tokens: {error:#}"));
            }
        }
        KeyCode::Char('R') => {
            if let Err(error) = session.show_restore_dialog() {
                session.set_message(format!("Restore failed: {error:#}"));
            }
        }
        KeyCode::Char('i') | KeyCode::Char('I') => {
            if let Err(error) = session.invest_all_tokens() {
                session.set_message(format!("Cannot invest all tokens: {error:#}"));
            }
        }
        KeyCode::Char('B') => {
            if let Err(error) = session.backup() {
                session.set_message(format!("Backup failed: {error:#}"));
            }
        }
        KeyCode::Char('u') | KeyCode::Char('U') => {
            if let Err(error) = session.restore() {
                session.set_message(format!("Restore failed: {error:#}"));
            }
        }
        KeyCode::Char('s') => {
            if let Err(error) = session.save() {
                session.set_message(format!("Save failed: {error:#}"));
            }
        }
        KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
            return session.request_quit();
        }
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            return session.request_quit();
        }
        _ => {}
    }

    false
}

const CATEGORY_CARD_HEIGHT: u16 = 3;
const TOKEN_DIGIT_COUNT: usize = 6;
const TOKEN_NUMBER_WIDTH: usize = 5;
const TOKEN_NUMBER_HEIGHT: usize = 5;
const TOKEN_NUMBER_AREA_HEIGHT: usize = 4;
const TOKEN_LARGE_NUMBER_AREA_HEIGHT: usize = TOKEN_NUMBER_HEIGHT + 3;
const TOKEN_COMPACT_PANEL_HEIGHT: u16 = TOKEN_NUMBER_AREA_HEIGHT as u16 + 5;
const TOKEN_LARGE_PANEL_HEIGHT: u16 = TOKEN_LARGE_NUMBER_AREA_HEIGHT as u16 + 5;
const TOKEN_FOREGROUND: Color = Color::Cyan;
const MUTED_TEXT: Color = Color::Gray;
const SELECTED_BACKGROUND: Color = Color::Rgb(173, 216, 230);
const SELECTED_FOREGROUND: Color = Color::Rgb(25, 45, 65);

fn draw(frame: &mut Frame, session: &InteractiveSession) {
    let area = frame.area();
    if area.width == 0 || area.height == 0 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(4),
        ])
        .split(area);

    draw_header(frame, chunks[0], session);
    draw_main(frame, chunks[1], session);
    draw_footer(frame, chunks[2], session);
    if session.is_restore_dialog_open() {
        draw_restore_dialog(frame, session);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, session: &InteractiveSession) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let separator = "─".repeat(area.width.saturating_sub(1) as usize);
    let header = Paragraph::new(vec![
        Line::from("BL2 Badass Editor").style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Line::from(format!("Profile: {}", session.path.display()))
            .style(Style::default().fg(MUTED_TEXT)),
        Line::from(separator).style(Style::default().fg(Color::DarkGray)),
    ]);
    frame.render_widget(header, area);
}

fn draw_main(frame: &mut Frame, area: Rect, session: &InteractiveSession) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let left_width = if area.width >= 80 {
        42
    } else if area.width >= 60 {
        38
    } else {
        ((area.width / 3) + 10).min(area.width).max(1)
    };
    let gap = if area.width >= 40 { 2 } else { 0 };
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(left_width),
            Constraint::Length(gap),
            Constraint::Min(1),
        ])
        .split(area);

    draw_left(frame, chunks[0], session);
    draw_categories(frame, chunks[2], session);
}

fn token_number_text(value: u32) -> String {
    format!("{value:>width$}", width = TOKEN_DIGIT_COUNT)
}

fn blank_digit_rows() -> [&'static str; TOKEN_NUMBER_HEIGHT] {
    ["     "; TOKEN_NUMBER_HEIGHT]
}

fn large_number_lines(value: u32, max_width: usize) -> Option<Vec<String>> {
    let digits = token_number_text(value);
    let width = digits.len() * TOKEN_NUMBER_WIDTH + digits.len().saturating_sub(1);
    if width > max_width {
        return None;
    }

    let glyphs = digits
        .chars()
        .map(|digit| {
            if digit == ' ' {
                blank_digit_rows()
            } else {
                digit_rows(digit)
            }
        })
        .collect::<Vec<_>>();
    let mut lines = Vec::with_capacity(TOKEN_NUMBER_HEIGHT);
    for row in 0..TOKEN_NUMBER_HEIGHT {
        let mut line = String::new();
        for (index, glyph) in glyphs.iter().enumerate() {
            if index > 0 {
                line.push(' ');
            }
            line.push_str(glyph[row]);
        }
        lines.push(line);
    }
    Some(lines)
}

fn digit_rows(digit: char) -> [&'static str; TOKEN_NUMBER_HEIGHT] {
    match digit {
        '0' => ["█████", "█   █", "     ", "█   █", "█████"],
        '1' => ["    █", "    █", "     ", "    █", "    █"],
        '2' => [" ████", "    █", " ███ ", "█    ", "█████"],
        '3' => [" ████", "    █", " ███ ", "    █", " ████"],
        '4' => ["█   █", "█   █", " ███ ", "    █", "    █"],
        '5' => ["█████", "█    ", " ███ ", "    █", "█████"],
        '6' => ["█████", "█    ", " ███ ", "█   █", "█████"],
        '7' => [" ████", "    █", "     ", "    █", "    █"],
        '8' => ["█████", "█   █", " ███ ", "█   █", "█████"],
        '9' => ["█████", "█   █", " ███ ", "    █", "█████"],
        _ => unreachable!("token counts contain only decimal digits"),
    }
}

fn center_line(text: &str, width: usize) -> String {
    let available = width.saturating_sub(text.chars().count());
    let left_padding = available / 2;
    let right_padding = available - left_padding;
    format!(
        "{}{}{}",
        " ".repeat(left_padding),
        text,
        " ".repeat(right_padding)
    )
}

fn right_aligned_line(left: &str, right: &str, width: usize) -> String {
    let text_width = left.chars().count() + right.chars().count();
    let padding = width.saturating_sub(text_width).max(3);
    format!("{}{}{}", left, " ".repeat(padding), right)
}

fn draw_left(frame: &mut Frame, area: Rect, session: &InteractiveSession) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let number = session.data.badass_tokens();
    let inner_width = area.width.saturating_sub(2) as usize;
    let large_lines = large_number_lines(number, inner_width);
    let (number_lines, number_area_height, token_panel_height) = match large_lines {
        Some(lines) => (
            lines,
            TOKEN_LARGE_NUMBER_AREA_HEIGHT,
            TOKEN_LARGE_PANEL_HEIGHT,
        ),
        None => (
            vec![token_number_text(number)],
            TOKEN_NUMBER_AREA_HEIGHT,
            TOKEN_COMPACT_PANEL_HEIGHT,
        ),
    };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(token_panel_height), Constraint::Min(1)])
        .split(area);
    let token_style = Style::default().fg(TOKEN_FOREGROUND);
    let token_text_style = token_style.add_modifier(Modifier::BOLD);
    let mut token_lines = vec![Line::from("")];
    let vertical_padding = number_area_height.saturating_sub(number_lines.len()) / 2;
    let remaining = number_area_height.saturating_sub(vertical_padding + number_lines.len());
    for _ in 0..vertical_padding {
        token_lines.push(Line::from(""));
    }
    for line in number_lines {
        token_lines.push(Line::from(center_line(&line, inner_width)).style(token_text_style));
    }
    for _ in 0..remaining {
        token_lines.push(Line::from(""));
    }
    token_lines.push(
        Line::from(right_aligned_line(
            "[Right] invest 1",
            "[i] invest all",
            inner_width,
        ))
        .style(token_style),
    );
    token_lines.push(
        Line::from(right_aligned_line(
            "[Left]  refund 1",
            "[r] refund all",
            inner_width,
        ))
        .style(token_style),
    );
    let tokens = Paragraph::new(token_lines).style(token_style).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(" Available Badass Tokens ")
            .title_style(token_text_style)
            .border_style(Style::default().fg(TOKEN_FOREGROUND))
            .style(token_style),
    );
    if chunks[0].height > 0 {
        frame.render_widget(tokens, chunks[0]);
    }

    let values = session.data.stats().values();
    let token_counts = session.data.stats().token_counts();
    let muted_style = Style::default().fg(Color::DarkGray);
    let accent_style = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let details = Paragraph::new(vec![
        Line::from("Selected").style(accent_style),
        Line::from(session.selected_name()).style(accent_style),
        Line::from(format!("Bonus: {:.1}%", values[session.selected]))
            .style(Style::default().fg(Color::White)),
        Line::from(format!(
            "Invested: {} token(s)",
            token_counts[session.selected]
        ))
        .style(Style::default().fg(Color::White)),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(" Category Details ")
            .title_style(accent_style)
            .border_style(muted_style),
    );
    if chunks[1].height > 0 {
        frame.render_widget(details, chunks[1]);
    }
}

fn draw_categories(frame: &mut Frame, area: Rect, session: &InteractiveSession) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let visible = ((area.height / CATEGORY_CARD_HEIGHT) as usize).clamp(1, STAT_COUNT);
    let max_start = STAT_COUNT.saturating_sub(visible);
    let start = session.selected.saturating_sub(visible / 2).min(max_start);
    let end = (start + visible).min(STAT_COUNT);
    let values = session.data.stats().values();
    let token_counts = session.data.stats().token_counts();
    let name_width = usize::from(area.width.saturating_sub(23).clamp(23, 27));

    for (item, index) in (start..end).enumerate() {
        let offset = item as u16 * CATEGORY_CARD_HEIGHT;
        let remaining = area.height.saturating_sub(offset);
        if remaining == 0 {
            break;
        }
        let card_area = Rect::new(
            area.x,
            area.y.saturating_add(offset),
            area.width,
            CATEGORY_CARD_HEIGHT.min(remaining),
        );
        let selected = index == session.selected;
        let (style, border_style) = if selected {
            (
                Style::default()
                    .fg(SELECTED_FOREGROUND)
                    .bg(SELECTED_BACKGROUND)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .fg(SELECTED_FOREGROUND)
                    .bg(SELECTED_BACKGROUND),
            )
        } else {
            (
                Style::default().fg(Color::Gray),
                Style::default().fg(Color::DarkGray),
            )
        };
        let marker = if selected { ">" } else { " " };
        let category = format!(
            "{} {:<name_width$} {:>9.1}% {:>7}",
            marker, STAT_NAMES[index], values[index], token_counts[index]
        );
        let card = Paragraph::new(category).style(style).block(
            Block::default()
                .borders(Borders::ALL)
                .style(style)
                .border_style(border_style),
        );
        frame.render_widget(card, card_area);
    }
}

fn draw_footer(frame: &mut Frame, area: Rect, session: &InteractiveSession) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let (message, actions, controls) = if session.is_confirming_quit() {
        (
            "Do you want to save your changes?",
            "[y] Yes  [n] No  [a] Abort",
            session
                .message
                .as_deref()
                .unwrap_or("y save & quit  n quit w/o saving  a/Esc abort"),
        )
    } else {
        let default_message = if session.dirty {
            "Unsaved changes: s saves; R selects a backup to restore."
        } else {
            ""
        };
        (
            session.message.as_deref().unwrap_or(default_message),
            if session.dirty {
                "  [s] Save (unsaved changes)"
            } else {
                "  [s] Save"
            },
            "[Up/Down] select   [Left/Right] ±1   [B] backup   [R] restore   [q] quit",
        )
    };
    let confirming = session.is_confirming_quit();
    let separator = "─".repeat(area.width.saturating_sub(1) as usize);
    let message_style = if confirming {
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Cyan)
    };
    let actions_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);
    let controls_style = if confirming && session.message.is_some() {
        Style::default().fg(Color::Red)
    } else {
        Style::default().fg(MUTED_TEXT)
    };
    let footer = Paragraph::new(vec![
        Line::from(separator).style(Style::default().fg(Color::DarkGray)),
        Line::from(message).style(message_style),
        Line::from(actions).style(actions_style),
        Line::from(controls).style(controls_style),
    ]);
    frame.render_widget(footer, area);
}

fn draw_restore_dialog(frame: &mut Frame, session: &InteractiveSession) {
    let area = frame.area();
    if area.width == 0 || area.height == 0 {
        return;
    }

    let width = area.width.saturating_sub(4).clamp(1, 80);
    let height = area.height.saturating_sub(4).clamp(1, 18);
    let dialog_area = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    frame.render_widget(ClearWidget, dialog_area);

    let backups = session.restore_dialog_backups();
    let selected = session.restore_dialog_selected().unwrap_or(0);
    let visible = (dialog_area.height.saturating_sub(5) as usize).max(1);
    let start = selected
        .saturating_sub(visible / 2)
        .min(backups.len().saturating_sub(visible));
    let end = (start + visible).min(backups.len());
    let mut lines = Vec::new();
    for (index, backup_path) in backups.iter().enumerate().take(end).skip(start) {
        let name = backup::backup_display_name(backup_path);
        let marker = if index == selected { ">" } else { " " };
        let style = if index == selected {
            Style::default()
                .fg(SELECTED_FOREGROUND)
                .bg(SELECTED_BACKGROUND)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        lines.push(Line::from(format!("{marker} {name}")).style(style));
    }
    lines.push(Line::from(""));
    lines.push(
        Line::from("Up/Down select  Enter restore  d delete  Esc/q cancel")
            .style(Style::default().fg(Color::Cyan)),
    );
    if let Some(message) = session.message() {
        lines.push(Line::from(message).style(Style::default().fg(Color::Yellow)));
    }

    let dialog = Paragraph::new(lines).block(
        Block::default()
            .title(" Restore Backup ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Cyan)),
    );
    frame.render_widget(dialog, dialog_area);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> InteractiveSession {
        let path = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/profile1.bin"
        ));
        let loaded = profile::load_profile(path).unwrap();
        InteractiveSession::from_loaded(path, &loaded)
    }

    fn temp_session() -> (InteractiveSession, PathBuf) {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "bl2-ba-editor-save-dialog-test-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.bin");
        std::fs::write(
            &path,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/profile1.bin"
            )),
        )
        .unwrap();
        let loaded = profile::load_profile(&path).unwrap();
        (InteractiveSession::from_loaded(&path, &loaded), dir)
    }

    fn write_backup(session: &InteractiveSession, timestamp: u128, tokens: u32) -> PathBuf {
        let path = session
            .path()
            .with_file_name(format!("profile.bin.{timestamp}"));
        let loaded = profile::load_profile(session.path()).unwrap();
        let data = loaded.data().clone().with_badass_tokens(tokens);
        profile::save_profile(&path, &data, loaded.entries()).unwrap();
        path
    }

    fn render_buffer(
        session: &InteractiveSession,
        width: u16,
        height: u16,
    ) -> ratatui::buffer::Buffer {
        let backend = ratatui::backend::TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, session)).unwrap();
        terminal.backend().buffer().clone()
    }

    fn render_lines(session: &InteractiveSession, width: u16, height: u16) -> Vec<String> {
        let buffer = render_buffer(session, width, height);
        (0..height)
            .map(|y| {
                let mut line = String::new();
                for x in 0..width {
                    line.push_str(buffer[(x, y)].symbol());
                }
                line
            })
            .collect()
    }

    #[test]
    fn display_contains_tokens_all_categories_and_actions() {
        let session = session();
        let display = render_lines(&session, 120, 60).join("\n");

        assert!(display.contains("BL2 Badass Editor"));
        assert!(display.contains("Available Badass Tokens"));
        assert!(!display.contains("AVAILABLE BADASS TOKENS"));
        assert!(display.contains('█'));
        assert!(display.contains("Selected"));
        assert!(display.contains("Bonus: 0.0%"));
        assert!(display.contains("Invested: 0 token(s)"));
        assert!(display.contains("Save"));
        assert!(
            display.contains(
                "[Up/Down] select   [Left/Right] ±1   [B] backup   [R] restore   [q] quit"
            )
        );
        for name in STAT_NAMES {
            assert!(display.contains(name), "missing category {name}");
        }
    }

    #[test]
    fn footer_save_label_and_details_status_are_updated() {
        let assert_no_details_status = |lines: &[String]| {
            let details_top = lines
                .iter()
                .position(|line| line.contains(" Category Details "))
                .unwrap();
            let details = &lines[details_top + 1..=details_top + 5];
            assert!(details.iter().all(|line| !line.contains("Unsaved changes")));
            assert!(
                details
                    .iter()
                    .all(|line| !line.contains("No unsaved changes"))
            );
        };

        let clean = session();
        let clean_lines = render_lines(&clean, 80, 60);
        let clean_display = clean_lines.join("\n");
        assert!(clean_display.contains("[s] Save"));
        assert!(!clean_display.contains("[s] Save *"));
        assert_no_details_status(&clean_lines);

        let mut dirty = session();
        dirty.spend_token().unwrap();
        let dirty_lines = render_lines(&dirty, 80, 60);
        let dirty_display = dirty_lines.join("\n");
        assert!(dirty_display.contains("[s] Save (unsaved changes)"));
        assert!(!dirty_display.contains("[s] Save *"));
        assert_no_details_status(&dirty_lines);
    }

    #[test]
    fn token_number_is_centered_in_six_digit_field() {
        assert_eq!(token_number_text(0), "     0");
        assert_eq!(token_number_text(10), "    10");
        assert_eq!(token_number_text(999_999), "999999");

        assert_eq!(
            center_line("10", 40),
            format!("{}10{}", " ".repeat(19), " ".repeat(19))
        );
        let centered = center_line(&token_number_text(10), 40);
        assert_eq!(centered.chars().count(), 40);
        assert_eq!(
            centered,
            format!("{}{}{}", " ".repeat(17), "    10", " ".repeat(17))
        );
    }

    #[test]
    fn maximum_token_number_is_centered_in_buffer() {
        let mut session = session();
        session.data = session
            .data
            .clone()
            .with_badass_tokens(crate::profile::data::MAX_BADASS_TOKENS);
        let lines = render_lines(&session, 80, 30);
        let inner = |row: usize| lines[row].chars().skip(1).take(40).collect::<String>();
        let actual = (6..=10).map(inner).collect::<Vec<_>>();
        let expected = large_number_lines(crate::profile::data::MAX_BADASS_TOKENS, 40)
            .unwrap()
            .iter()
            .map(|line| center_line(line, 40))
            .collect::<Vec<_>>();

        assert_eq!(actual, expected);
    }

    #[test]
    fn token_number_uses_five_column_seven_segment_digits() {
        let lines = large_number_lines(10, 35).unwrap();
        assert_eq!(lines.len(), TOKEN_NUMBER_HEIGHT);
        assert!(lines.iter().all(|line| line.chars().count() == 35));
        assert!(large_number_lines(999_999, 35).is_some());
        assert!(large_number_lines(999_999, 34).is_none());
        assert!(large_number_lines(u32::MAX, 10).is_none());

        for digit in '0'..='9' {
            let rows = digit_rows(digit);
            assert_eq!(rows.len(), TOKEN_NUMBER_HEIGHT);
            assert!(
                rows.iter()
                    .all(|row| row.chars().count() == TOKEN_NUMBER_WIDTH)
            );
        }

        assert_eq!(
            digit_rows('0'),
            ["█████", "█   █", "     ", "█   █", "█████"]
        );
        assert_eq!(
            digit_rows('1'),
            ["    █", "    █", "     ", "    █", "    █"]
        );
        assert_eq!(
            digit_rows('4'),
            ["█   █", "█   █", " ███ ", "    █", "    █"]
        );
        assert_eq!(
            digit_rows('7'),
            [" ████", "    █", "     ", "    █", "    █"]
        );
        assert_eq!(
            digit_rows('8'),
            ["█████", "█   █", " ███ ", "█   █", "█████"]
        );
    }

    #[test]
    fn token_number_has_two_blank_lines_above_and_below_it() {
        let session = session();
        let lines = render_lines(&session, 80, 30);
        let inner = |row: usize| lines[row].chars().skip(1).take(40).collect::<String>();

        assert!(inner(4).trim().is_empty());
        assert!(inner(5).trim().is_empty());
        let number_rows = (6..=10)
            .map(|row| inner(row).trim().to_string())
            .collect::<Vec<_>>();
        let expected_rows = large_number_lines(session.data().badass_tokens(), 40)
            .unwrap()
            .iter()
            .map(|line| line.trim().to_string())
            .collect::<Vec<_>>();
        assert_eq!(number_rows, expected_rows);
        assert!(inner(11).trim().is_empty());
        assert!(inner(12).trim().is_empty());
        assert!(inner(13).starts_with("[Right] invest 1"));
        assert!(inner(13).ends_with("[i] invest all"));
        assert!(inner(14).starts_with("[Left]  refund 1"));
        assert!(inner(14).ends_with("[r] refund all"));
    }

    #[test]
    fn compact_token_number_has_two_blank_lines_above_and_below_it() {
        let session = session();
        let lines = render_lines(&session, 40, 30);
        let inner = |row: usize| lines[row].chars().skip(1).take(21).collect::<String>();

        assert!(inner(4).trim().is_empty());
        assert!(inner(5).trim().is_empty());
        assert_eq!(inner(6).trim(), "999990");
        assert!(inner(7).trim().is_empty());
        assert!(inner(8).trim().is_empty());
        assert!(inner(9).starts_with("[Right] invest 1"));
        assert!(inner(10).starts_with("[Left]  refund 1"));
    }

    #[test]
    fn category_cards_have_borders_and_selected_highlight() {
        let initial = session();
        let lines = render_lines(&initial, 80, 24);
        assert!(lines.iter().any(|line| line.contains('┌')));
        assert!(lines.iter().any(|line| line.contains('│')));
        assert!(lines.iter().any(|line| line.contains('└')));
        assert!(lines.iter().any(|line| line.contains('╭')));

        let buffer = render_buffer(&initial, 80, 24);
        assert_eq!(buffer[(41, 3)].symbol(), "╮");
        assert_eq!(buffer[(44, 3)].symbol(), "┌");
        assert_eq!(buffer[(0, 1)].fg, MUTED_TEXT);
        assert_eq!(buffer[(0, 23)].fg, MUTED_TEXT);
        assert!(
            buffer
                .content()
                .iter()
                .any(|cell| { cell.fg == TOKEN_FOREGROUND && cell.bg == Color::Reset })
        );
        assert!(
            !buffer
                .content()
                .iter()
                .any(|cell| { cell.bg == Color::Rgb(255, 247, 190) })
        );
        assert!(
            buffer
                .content()
                .iter()
                .any(|cell| { cell.bg == SELECTED_BACKGROUND && cell.fg == SELECTED_FOREGROUND })
        );

        let mut scrolled = session();
        for _ in 0..13 {
            scrolled.select_next();
        }
        let scrolled_lines = render_lines(&scrolled, 80, 24);
        assert!(
            scrolled_lines
                .iter()
                .any(|line| line.contains("Critical Hit Damage"))
        );
    }

    #[test]
    fn arrow_keys_navigate_spend_and_refund() {
        let mut session = session();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)
        ));
        assert_eq!(session.selected(), 1);
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Right, KeyModifiers::NONE)
        ));
        assert_eq!(session.data().badass_tokens(), 999_989);
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)
        ));
        assert_eq!(session.data().badass_tokens(), 999_990);
    }

    #[test]
    fn bulk_refund_and_invest_keys_move_whole_amounts() {
        let mut session = session();
        session.select_next();
        assert_eq!(session.selected(), 1);

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE)
        ));
        assert_eq!(session.data().stats().token_count(1), Some(0));
        assert_eq!(session.data().stats().token_count(0), Some(0));
        assert_eq!(session.data().badass_tokens(), 999_991);
        assert!(session.is_dirty());

        let after_refund = session.data().clone();
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE)
        ));
        assert_eq!(session.data(), &after_refund);
        assert!(session.message().unwrap().contains("No tokens to refund"));

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE)
        ));
        assert_eq!(session.data().stats().token_count(1), Some(999_991));
        assert_eq!(session.data().stats().token_count(0), Some(0));
        assert_eq!(session.data().badass_tokens(), 0);

        let after_invest = session.data().clone();
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE)
        ));
        assert_eq!(session.data(), &after_invest);
        assert!(session.message().unwrap().contains("No available tokens"));
    }

    #[test]
    fn refund_all_key_respects_balance_limit() {
        let mut session = session();
        session.select_next();
        session.data = session
            .data
            .clone()
            .with_badass_tokens(crate::profile::data::MAX_BADASS_TOKENS);
        let before = session.data().clone();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE)
        ));
        assert_eq!(session.data(), &before);
        assert!(!session.is_dirty());
        assert!(session.message().unwrap().contains("maximum of 999999"));
    }

    #[test]
    fn f2_does_not_save_the_profile() {
        let (mut session, dir) = temp_session();
        session.spend_token().unwrap();
        let before = session.data().clone();
        let original = std::fs::read(session.path()).unwrap();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE)
        ));
        assert_eq!(session.data(), &before);
        assert!(session.is_dirty());
        assert_eq!(std::fs::read(session.path()).unwrap(), original);
        assert!(backup::list_backups(session.path()).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn uppercase_s_does_not_save_the_profile() {
        let (mut session, dir) = temp_session();
        session.spend_token().unwrap();
        let before = session.data().clone();
        let original = std::fs::read(session.path()).unwrap();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('S'), KeyModifiers::NONE)
        ));
        assert_eq!(session.data(), &before);
        assert!(session.is_dirty());
        assert_eq!(std::fs::read(session.path()).unwrap(), original);
        assert!(backup::list_backups(session.path()).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn enter_does_not_save_the_profile_outside_the_restore_dialog() {
        let (mut session, dir) = temp_session();
        session.spend_token().unwrap();
        let before = session.data().clone();
        let original = std::fs::read(session.path()).unwrap();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)
        ));
        assert_eq!(session.data(), &before);
        assert!(session.is_dirty());
        assert_eq!(std::fs::read(session.path()).unwrap(), original);
        assert!(backup::list_backups(session.path()).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn backup_key_is_uppercase_b() {
        let (mut session, dir) = temp_session();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE)
        ));
        assert!(backup::list_backups(session.path()).unwrap().is_empty());

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('B'), KeyModifiers::NONE)
        ));
        assert_eq!(backup::list_backups(session.path()).unwrap().len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restore_dialog_lists_backups_and_restores_selected() {
        let (mut session, dir) = temp_session();
        let older = write_backup(&session, 100, 1_111);
        let newer = write_backup(&session, 200, 2_222);
        session.spend_token().unwrap();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('R'), KeyModifiers::NONE)
        ));
        assert!(session.is_restore_dialog_open());
        assert_eq!(
            session.restore_dialog_backups().to_vec(),
            vec![newer.clone(), older.clone()]
        );
        assert_eq!(session.restore_dialog_selected(), Some(0));

        let display = render_lines(&session, 120, 40).join("\n");
        assert!(display.contains("Restore Backup"));
        assert!(display.contains("[1970-01-01 00:00]  profile.bin.200"));
        assert!(display.contains("[1970-01-01 00:00]  profile.bin.100"));
        assert!(display.contains("Enter restore"));
        assert!(display.contains("d delete"));
        assert!(display.contains("Esc/q cancel"));

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)
        ));
        assert_eq!(session.restore_dialog_selected(), Some(1));
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)
        ));
        assert!(!session.is_restore_dialog_open());
        assert!(!session.is_dirty());
        assert_eq!(session.data().badass_tokens(), 1_111);
        assert_eq!(
            std::fs::read(session.path()).unwrap(),
            std::fs::read(&older).unwrap()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restore_dialog_deletes_selected_backup() {
        let (mut session, dir) = temp_session();
        let older = write_backup(&session, 100, 1_111);
        let newer = write_backup(&session, 200, 2_222);
        session.spend_token().unwrap();
        let before = session.data().clone();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('R'), KeyModifiers::NONE)
        ));
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE)
        ));
        assert!(session.is_restore_dialog_open());
        assert_eq!(
            session.restore_dialog_backups().to_vec(),
            vec![older.clone()]
        );
        assert_eq!(session.restore_dialog_selected(), Some(0));
        assert!(!newer.exists());
        assert!(older.exists());
        assert_eq!(session.data(), &before);
        assert!(session.is_dirty());
        assert!(session.message().unwrap().contains("Deleted backup"));

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE)
        ));
        assert!(!session.is_restore_dialog_open());
        assert!(!older.exists());
        assert!(backup::list_backups(session.path()).unwrap().is_empty());
        assert_eq!(session.data(), &before);
        assert!(session.is_dirty());
        assert!(session.message().unwrap().contains("no backups remain"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restore_dialog_can_be_cancelled_without_losing_changes() {
        let (mut session, dir) = temp_session();
        write_backup(&session, 100, 1_111);
        session.spend_token().unwrap();
        let before = session.data().clone();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('R'), KeyModifiers::NONE)
        ));
        assert!(session.is_restore_dialog_open());
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
        ));
        assert!(!session.is_restore_dialog_open());
        assert_eq!(session.data(), &before);
        assert!(session.is_dirty());
        assert!(session.message().unwrap().contains("cancelled"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restore_dialog_reports_when_no_backups_exist() {
        let (mut session, dir) = temp_session();
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('R'), KeyModifiers::NONE)
        ));
        assert!(!session.is_restore_dialog_open());
        assert!(session.message().unwrap().contains("No backups found"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn clean_quit_is_immediate() {
        let mut session = session();

        assert!(handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
        ));
        assert!(!session.is_confirming_quit());
    }

    #[test]
    fn dirty_quit_requires_confirmation_and_can_be_cancelled() {
        let mut session = session();
        session.spend_token().unwrap();
        let before = session.data().clone();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
        ));
        assert!(session.is_confirming_quit());
        let display = render_lines(&session, 80, 24).join("\n");
        assert!(display.contains("Do you want to save your changes?"));
        assert!(display.contains("[y] Yes"));
        assert!(display.contains("[n] No"));
        assert!(display.contains("[a] Abort"));

        // The confirmation prompt is modal; editing keys do not change data.
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Right, KeyModifiers::NONE)
        ));
        assert_eq!(session.data(), &before);

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE)
        ));
        assert!(!session.is_confirming_quit());
        assert!(session.is_dirty());
        assert_eq!(session.data(), &before);

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
        ));
        assert!(session.is_confirming_quit());
        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
        ));
        assert!(!session.is_confirming_quit());

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
        ));
        assert!(handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE)
        ));
        assert!(session.is_dirty());
    }

    #[test]
    fn yes_in_confirmation_saves_and_quits() {
        let (mut session, dir) = temp_session();
        let path = session.path().to_path_buf();
        let original = std::fs::read(&path).unwrap();
        session.spend_token().unwrap();

        assert!(!handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
        ));
        assert!(handle_key(
            &mut session,
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE)
        ));
        assert!(!session.is_confirming_quit());
        assert!(!session.is_dirty());
        assert_ne!(std::fs::read(&path).unwrap(), original);

        let saved = profile::load_profile(&path).unwrap();
        assert_eq!(saved.data().stats().token_count(0), Some(1));
        assert_eq!(saved.data().badass_tokens(), 999_989);

        std::fs::remove_dir_all(dir).unwrap();
    }
}
