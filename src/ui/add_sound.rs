use std::fs;
use std::path::{MAIN_SEPARATOR, Path, PathBuf, is_separator};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Modifier, Style},
    text::Line,
    widgets::{Block, Clear, Paragraph, Wrap},
};

use crate::audio::loader::is_audio_file;
use crate::ui::theme::Theme;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    name: String,
    directory: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddSound {
    input: String,
    cursor: usize,
    directory: Option<PathBuf>,
    entries: Vec<Entry>,
    matches: Vec<usize>,
    selected: Option<usize>,
    directory_error: Option<String>,
    pub error: Option<String>,
}

pub enum Action {
    Cancel,
    Import(PathBuf),
}

impl AddSound {
    pub fn new(folder: Option<PathBuf>) -> Self {
        let input = folder
            .filter(|path| path.is_dir())
            .or_else(dirs::home_dir)
            .as_deref()
            .and_then(Path::to_str)
            .map(|path| format!("{path}{MAIN_SEPARATOR}"))
            .unwrap_or_default();
        let mut dialog = Self {
            cursor: input.len(),
            input,
            directory: None,
            entries: Vec::new(),
            matches: Vec::new(),
            selected: None,
            directory_error: None,
            error: None,
        };
        dialog.refresh();
        dialog
    }

    fn split_input(&self) -> (&str, &str) {
        let end = self
            .input
            .rmatch_indices(is_separator)
            .next()
            .map_or(0, |(i, _)| i + 1);
        self.input.split_at(end)
    }

    fn refresh(&mut self) {
        let (parent, prefix) = self.split_input();
        let directory = if parent.is_empty() {
            PathBuf::from(".")
        } else {
            expand_home(parent)
        };
        let prefix = prefix.to_lowercase();
        if self.directory.as_ref() != Some(&directory) {
            self.entries.clear();
            self.directory_error = None;
            match fs::read_dir(&directory) {
                Ok(entries) => {
                    self.entries = entries
                        .flatten()
                        .filter_map(|entry| {
                            let path = entry.path();
                            let directory = path.is_dir();
                            if !directory && !(is_audio_file(&path) && path.is_file()) {
                                return None;
                            }
                            let name = entry.file_name().into_string().ok()?;
                            if name.chars().any(char::is_control) {
                                return None;
                            }
                            Some(Entry { name, directory })
                        })
                        .collect();
                    if directory.join("..").is_dir() {
                        self.entries.push(Entry {
                            name: "..".into(),
                            directory: true,
                        });
                    }
                    self.entries.sort_by_cached_key(|entry| {
                        (
                            !entry.directory,
                            entry.name.to_lowercase(),
                            entry.name.clone(),
                        )
                    });
                }
                Err(err) => self.directory_error = Some(format!("Cannot open folder: {err}")),
            }
            self.directory = Some(directory);
        }
        self.matches = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.name.to_lowercase().starts_with(&prefix))
            .map(|(index, _)| index)
            .collect();
        self.selected = None;
        self.error = None;
    }

    pub fn paste(&mut self, value: &str) {
        let value: String = value.chars().filter(|ch| !ch.is_control()).collect();
        // A pasted absolute or home-relative path replaces the starting folder.
        if Path::new(&value).is_absolute() || value.starts_with("~/") || value.starts_with("~\\") {
            self.input = value;
            self.cursor = self.input.len();
        } else {
            self.input.insert_str(self.cursor, &value);
            self.cursor += value.len();
        }
        self.refresh();
    }

    fn complete(&mut self, index: usize) -> bool {
        let entry = &self.entries[self.matches[index]];
        let (parent, _) = self.split_input();
        let directory = entry.directory;
        self.input = if entry.name == ".." {
            fs::canonicalize(expand_home(parent).join(".."))
                .ok()
                .and_then(|path| path.into_os_string().into_string().ok())
                .unwrap_or_else(|| format!("{parent}.."))
        } else {
            format!("{parent}{}", entry.name)
        };
        if directory && !self.input.ends_with(is_separator) {
            self.input.push(MAIN_SEPARATOR);
        }
        self.cursor = self.input.len();
        self.refresh();
        directory
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<Action> {
        let prev = self.input[..self.cursor]
            .char_indices()
            .next_back()
            .map(|(index, _)| index);
        let next = self.input[self.cursor..]
            .chars()
            .next()
            .map(|ch| self.cursor + ch.len_utf8());
        match key.code {
            KeyCode::Esc => return Some(Action::Cancel),
            KeyCode::Up if !self.matches.is_empty() => {
                self.selected = Some(
                    self.selected.map_or(self.matches.len() - 1, |i| {
                        if i == 0 {
                            self.matches.len() - 1
                        } else {
                            i - 1
                        }
                    }),
                );
            }
            KeyCode::Down if !self.matches.is_empty() => {
                self.selected = Some(
                    self.selected
                        .map_or(0, |i| (i + 1) % self.matches.len()),
                );
            }
            KeyCode::Tab if !self.matches.is_empty() => {
                let index = self.selected.unwrap_or_else(|| {
                    self.matches
                        .iter()
                        .position(|&i| self.entries[i].name != "..")
                        .unwrap_or(0)
                });
                self.complete(index);
            }
            KeyCode::Enter => {
                if let Some(index) = self.selected {
                    if self.complete(index) {
                        return None;
                    }
                }
                if self.input.is_empty() {
                    self.error = Some("Enter a path or select a sound.".into());
                    return None;
                }
                let path = expand_home(&self.input);
                if path.is_dir() {
                    if !self.input.ends_with(is_separator) {
                        self.input.push(MAIN_SEPARATOR);
                        self.cursor = self.input.len();
                        self.refresh();
                    }
                    return None;
                }
                return Some(Action::Import(path));
            }
            KeyCode::Left => self.cursor = prev.unwrap_or(self.cursor),
            KeyCode::Right => self.cursor = next.unwrap_or(self.cursor),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.input.len(),
            KeyCode::Backspace => {
                if let Some(prev) = prev {
                    self.input.drain(prev..self.cursor);
                    self.cursor = prev;
                    self.refresh();
                }
            }
            KeyCode::Delete => {
                if let Some(next) = next {
                    self.input.drain(self.cursor..next);
                    self.refresh();
                }
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input.clear();
                self.cursor = 0;
                self.refresh();
            }
            KeyCode::Char(ch)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                    && !ch.is_control() =>
            {
                self.input.insert(self.cursor, ch);
                self.cursor += ch.len_utf8();
                self.refresh();
            }
            _ => {}
        }
        None
    }
}

fn expand_home(input: &str) -> PathBuf {
    if let Some(home) = dirs::home_dir() {
        if input == "~" {
            return home;
        }
        if let Some(rest) = input
            .strip_prefix('~')
            .filter(|rest| rest.starts_with(is_separator))
        {
            return home.join(rest.trim_start_matches(is_separator));
        }
    }
    PathBuf::from(input)
}

pub fn render(f: &mut Frame, dialog: &AddSound, theme: &Theme) {
    let area = f.area();
    let width = area.width.min(88);
    let height = area.height.min(16);
    let popup = ratatui::layout::Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    f.render_widget(Clear, popup);
    let block = Block::bordered()
        .title(" Add sound · MP3, WAV, Ogg Vorbis, FLAC ")
        .style(Style::default().fg(theme.text).bg(theme.surface))
        .border_style(Style::default().fg(theme.border_active));
    let inner = block.inner(popup);
    f.render_widget(block, popup);
    if inner.height < 4 || inner.width < 2 {
        return;
    }

    let [path, list, status, help] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .areas(inner);
    let mut start = 0;
    while Line::raw(&dialog.input[start..dialog.cursor]).width() >= path.width as usize {
        start += dialog.input[start..].chars().next().unwrap().len_utf8();
    }
    f.render_widget(Paragraph::new(&dialog.input[start..]), path);
    let cursor = Line::raw(&dialog.input[start..dialog.cursor]).width() as u16;
    f.set_cursor_position((path.x + cursor, path.y));

    let visible = list.height as usize;
    let offset = dialog
        .selected
        .map_or(0, |i| (i + 1).saturating_sub(visible));
    let rows: Vec<_> = dialog
        .matches
        .iter()
        .enumerate()
        .skip(offset)
        .take(visible)
        .map(|(index, &entry)| {
            let entry = &dialog.entries[entry];
            let suffix = if entry.directory {
                MAIN_SEPARATOR.to_string()
            } else {
                String::new()
            };
            let line = Line::raw(format!(" {}{suffix}", entry.name));
            if dialog.selected == Some(index) {
                line.style(
                    Style::default()
                        .fg(theme.accent)
                        .bg(theme.highlight)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                line
            }
        })
        .collect();
    f.render_widget(Paragraph::new(rows), list);

    let error = dialog
        .error
        .as_deref()
        .or(dialog.directory_error.as_deref());
    let message = error.unwrap_or(if dialog.matches.is_empty() {
        "No matching folders or sounds."
    } else {
        ""
    });
    let style = Style::default().fg(if error.is_some() {
        theme.error
    } else {
        theme.text_muted
    });
    f.render_widget(
        Paragraph::new(message)
            .style(style)
            .wrap(Wrap { trim: true }),
        status,
    );
    f.render_widget(
        Paragraph::new("↑/↓ Select  Tab Complete  Enter Open/Choose  Ctrl+U Clear  Esc Close"),
        help,
    );
}

pub fn render_name(f: &mut Frame, input: &str, adding: bool, importing: bool, error: Option<&str>, theme: &Theme) {
    let (title, help) = if adding {
        (" Name new sound ", "Enter Add (blank uses filename)  Ctrl+U Clear  Esc Cancel")
    } else {
        (" Rename sound ", "Enter Save  Ctrl+U Clear  Esc Cancel")
    };
    let popup = render_sound_popup(f, title, theme);
    if popup.width < 2 || popup.height < 4 {
        return;
    }
    let [field, status, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(2),
        Constraint::Length(1),
    ]).areas(popup);
    let mut visible = input;
    while Line::raw(visible).width() >= field.width as usize {
        visible = &visible[visible.chars().next().unwrap().len_utf8()..];
    }
    f.render_widget(Paragraph::new(visible), field);
    if importing {
        f.render_widget(Paragraph::new("Importing sound…"), status);
    } else {
        f.set_cursor_position((field.x + Line::raw(visible).width() as u16, field.y));
        if let Some(error) = error {
            f.render_widget(Paragraph::new(error).style(Style::default().fg(theme.error)).wrap(Wrap { trim: true }), status);
        }
        f.render_widget(Paragraph::new(help), footer);
    }
}

pub fn render_error(f: &mut Frame, error: &str, theme: &Theme) {
    let popup = render_sound_popup(f, " Sound settings ", theme);
    f.render_widget(
        Paragraph::new(vec![Line::raw(error), Line::raw("Enter / Esc Close")]).wrap(Wrap { trim: true }),
        popup,
    );
}

fn render_sound_popup(f: &mut Frame, title: &str, theme: &Theme) -> ratatui::layout::Rect {
    let area = f.area();
    let width = area.width.min(70);
    let height = area.height.min(7);
    let popup = ratatui::layout::Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    f.render_widget(Clear, popup);
    let block = Block::bordered()
        .title(title)
        .style(Style::default().fg(theme.text).bg(theme.surface))
        .border_style(Style::default().fg(theme.border_active));
    let inner = block.inner(popup);
    f.render_widget(block, popup);
    inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(dialog: &mut AddSound, code: KeyCode) -> Option<Action> {
        dialog.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn completes_case_insensitively_and_opens_selected_folder() {
        let temp = tempfile::tempdir().unwrap();
        let music = temp.path().join("Music Room");
        fs::create_dir(&music).unwrap();
        fs::write(music.join("Rain.WAV"), []).unwrap();
        fs::write(music.join("rain.txt"), []).unwrap();
        let mut dialog = AddSound::new(Some(temp.path().to_path_buf()));

        dialog.paste("mu");
        key(&mut dialog, KeyCode::Down);
        assert!(key(&mut dialog, KeyCode::Enter).is_none());
        dialog.paste("rAi");
        assert_eq!(dialog.matches.len(), 1);
        key(&mut dialog, KeyCode::Tab);
        assert_eq!(dialog.input, music.join("Rain.WAV").to_str().unwrap());
        assert!(matches!(
            key(&mut dialog, KeyCode::Enter),
            Some(Action::Import(path)) if path == music.join("Rain.WAV")
        ));
    }

    #[test]
    fn pasted_absolute_path_replaces_starting_folder() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("a sound.flac");
        fs::write(&path, []).unwrap();
        let mut dialog = AddSound::new(Some(temp.path().to_path_buf()));

        dialog.paste(path.to_str().unwrap());
        assert!(matches!(
            key(&mut dialog, KeyCode::Enter),
            Some(Action::Import(selected)) if selected == path
        ));
    }
}
