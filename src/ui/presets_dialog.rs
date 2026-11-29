use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};

use crate::audio::presets::VisualizerType;
use crate::audio::AudioController;
use crate::ui::theme::Theme;

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

pub fn render_preset_browser(
    f: &mut Frame,
    area: Rect,
    audio: &AudioController,
    selected_index: usize,
    theme: &Theme,
) {
    let dialog_area = centered_rect(75, 75, area);
    f.render_widget(Clear, dialog_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.primary))
        .title(Span::styled(
            " 🌿 Preset Soundscape Library ",
            Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(dialog_area);
    f.render_widget(block, dialog_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(8),    // List of presets
            Constraint::Length(4), // Preset details / preview
            Constraint::Length(1), // Footer instruction
        ])
        .split(inner);

    let mut lines = Vec::new();
    let total_factory = audio.factory_presets.len();

    // 1. Factory Presets Section
    lines.push(Line::from(Span::styled(
        "── Factory Soundscapes ────────────────────────",
        Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
    )));

    for (i, preset) in audio.factory_presets.iter().enumerate() {
        let is_selected = i == selected_index;
        let is_active = audio.active_preset_name.as_deref() == Some(&preset.name);

        let marker = if is_selected { " ▶ " } else { "   " };
        let active_badge = if is_active { " [ACTIVE]" } else { "" };

        let row_style = if is_selected {
            Style::default().bg(theme.highlight)
        } else {
            Style::default()
        };

        lines.push(Line::from(vec![
            Span::styled(marker, Style::default().fg(theme.accent)),
            Span::styled(
                format!("{:<20}{}", preset.name, active_badge),
                if is_selected {
                    Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)
                } else if is_active {
                    Style::default().fg(theme.success)
                } else {
                    Style::default().fg(theme.text)
                },
            ),
            Span::raw("  "),
            Span::styled(&preset.description, Style::default().fg(theme.text_muted)),
        ]).style(row_style));
    }

    lines.push(Line::raw(""));

    // 2. User Presets Section
    lines.push(Line::from(Span::styled(
        "── Saved User Mixes ──────────────────────────",
        Style::default().fg(theme.secondary).add_modifier(Modifier::BOLD),
    )));

    if audio.user_presets.is_empty() {
        lines.push(Line::from(Span::styled(
            "   (No saved mixes yet. Customize tracks and press 'S' to save current mix)",
            Style::default().fg(theme.text_muted).add_modifier(Modifier::ITALIC),
        )));
    } else {
        for (i, preset) in audio.user_presets.iter().enumerate() {
            let actual_idx = total_factory + i;
            let is_selected = actual_idx == selected_index;
            let is_active = audio.active_preset_name.as_deref() == Some(&preset.name);

            let marker = if is_selected { " ▶ " } else { "   " };
            let active_badge = if is_active { " [ACTIVE]" } else { "" };

            let row_style = if is_selected {
                Style::default().bg(theme.highlight)
            } else {
                Style::default()
            };

            lines.push(Line::from(vec![
                Span::styled(marker, Style::default().fg(theme.accent)),
                Span::styled(
                    format!("{:<20}{}", preset.name, active_badge),
                    if is_selected {
                        Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)
                    } else if is_active {
                        Style::default().fg(theme.success)
                    } else {
                        Style::default().fg(theme.text)
                    },
                ),
                Span::raw("  "),
                Span::styled(&preset.description, Style::default().fg(theme.text_muted)),
            ]).style(row_style));
        }
    }

    f.render_widget(Paragraph::new(lines), chunks[0]);

    // Selected Preset Details
    let selected_preset = if selected_index < total_factory {
        audio.factory_presets.get(selected_index)
    } else {
        audio.user_presets.get(selected_index - total_factory)
    };

    if let Some(preset) = selected_preset {
        let mut track_desc = Vec::new();
        for (track_id, vol) in &preset.tracks {
            let pct = (*vol * 100.0).round() as u32;
            track_desc.push(format!("{} ({}%)", track_id, pct));
        }
        let tracks_str = if track_desc.is_empty() {
            "None".to_string()
        } else {
            track_desc.join(", ")
        };

        let details_block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .title(Span::styled(" Preset Details ", Style::default().fg(theme.secondary)));

        let details_inner = details_block.inner(chunks[1]);
        f.render_widget(details_block, chunks[1]);

        let binaural_info = match preset.binaural_hz {
            Some(hz) => format!("Binaural: {:.1} Hz | ", hz),
            None => String::new(),
        };

        let text = vec![
            Line::from(vec![
                Span::styled("Tracks: ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
                Span::styled(tracks_str, Style::default().fg(theme.text)),
            ]),
            Line::from(vec![
                Span::styled(binaural_info, Style::default().fg(theme.accent)),
                Span::styled("Visualizer: ", Style::default().fg(theme.primary)),
                Span::styled(preset.visualizer.name(), Style::default().fg(theme.text)),
            ]),
        ];
        f.render_widget(Paragraph::new(text), details_inner);
    }

    // Modal Footer Instructions
    let footer_hints = Line::from(vec![
        Span::styled("[↑/↓] ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
        Span::raw("Select  "),
        Span::styled("[Enter] ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
        Span::raw("Apply  "),
        Span::styled("[d] ", Style::default().fg(theme.error).add_modifier(Modifier::BOLD)),
        Span::raw("Delete User Preset  "),
        Span::styled("[Esc] ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
        Span::raw("Close"),
    ]);
    f.render_widget(
        Paragraph::new(footer_hints).alignment(Alignment::Center),
        chunks[2],
    );
}

pub fn render_visualizer_menu(
    f: &mut Frame,
    area: Rect,
    current_mode: VisualizerType,
    selected_index: usize,
    theme: &Theme,
) {
    let dialog_area = centered_rect(80, 85, area);
    f.render_widget(Clear, dialog_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent))
        .title(Span::styled(
            " 🌌 Ambient Atmosphere Visualizers ",
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(dialog_area);
    f.render_widget(block, dialog_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(14),   // Visualizer list
            Constraint::Length(4), // Details box
            Constraint::Length(1), // Footer instruction
        ])
        .split(inner);

    let mut lines = Vec::new();

    // Nature & Atmosphere Header
    lines.push(Line::from(Span::styled(
        "── Nature & Atmospheres ──────────────────────────────────────",
        Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
    )));

    for (i, &v_type) in VisualizerType::ALL.iter().enumerate() {
        if i == 8 {
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(
                "── Cosmic & Focus Aids ───────────────────────────────────────",
                Style::default().fg(theme.secondary).add_modifier(Modifier::BOLD),
            )));
        }

        let is_selected = i == selected_index;
        let is_active = v_type == current_mode;

        let marker = if is_selected { " ▶ " } else { "   " };
        let active_badge = if is_active { " [ACTIVE]" } else { "" };

        let row_style = if is_selected {
            Style::default().bg(theme.highlight)
        } else {
            Style::default()
        };

        lines.push(
            Line::from(vec![
                Span::styled(marker, Style::default().fg(theme.accent)),
                Span::raw(format!("{} ", v_type.icon())),
                Span::styled(
                    format!("{:<22}{}", v_type.name(), active_badge),
                    if is_selected {
                        Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)
                    } else if is_active {
                        Style::default().fg(theme.success).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(theme.text)
                    },
                ),
                Span::raw("  "),
                Span::styled(v_type.description(), Style::default().fg(theme.text_muted)),
            ])
            .style(row_style),
        );
    }

    f.render_widget(Paragraph::new(lines), chunks[0]);

    // Selected Visualizer Details Box
    if let Some(&selected_v) = VisualizerType::ALL.get(selected_index) {
        let details_block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .title(Span::styled(
                format!(" {} Atmosphere Info ", selected_v.icon()),
                Style::default().fg(theme.secondary),
            ));

        let details_inner = details_block.inner(chunks[1]);
        f.render_widget(details_block, chunks[1]);

        let is_active_str = if selected_v == current_mode { " [Currently Active]" } else { "" };
        let details_lines = vec![
            Line::from(vec![
                Span::styled(
                    format!("{}{}", selected_v.name(), is_active_str),
                    Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
                ),
                Span::raw("  -  "),
                Span::styled(selected_v.description(), Style::default().fg(theme.text)),
            ]),
            Line::from(vec![
                Span::styled("Ideal Companion Tracks: ", Style::default().fg(theme.accent)),
                Span::styled(selected_v.companion_tracks(), Style::default().fg(theme.text_muted)),
            ]),
        ];

        f.render_widget(Paragraph::new(details_lines), details_inner);
    }

    // Modal Footer Instructions
    let footer_hints = Line::from(vec![
        Span::styled("[↑/↓/j/k] ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        Span::raw("Select  "),
        Span::styled("[Enter] ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
        Span::raw("Apply Atmosphere  "),
        Span::styled("[Esc / v] ", Style::default().fg(theme.text_muted)),
        Span::raw("Close"),
    ]);
    f.render_widget(
        Paragraph::new(footer_hints).alignment(Alignment::Center),
        chunks[2],
    );
}

pub fn render_save_preset_modal(
    f: &mut Frame,
    area: Rect,
    input_text: &str,
    theme: &Theme,
) {
    let dialog_area = centered_rect(50, 30, area);
    f.render_widget(Clear, dialog_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent))
        .title(Span::styled(
            " 💾 Save Current Mix as Preset ",
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(dialog_area);
    f.render_widget(block, dialog_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Prompt
            Constraint::Length(3), // Input box
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Footer hint
        ])
        .split(inner);

    f.render_widget(
        Paragraph::new("Enter a name for your custom soundscape preset:").style(Style::default().fg(theme.text)),
        chunks[0],
    );

    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.primary));

    let input_p = Paragraph::new(format!("  {}█", input_text))
        .style(Style::default().fg(theme.primary).add_modifier(Modifier::BOLD))
        .block(input_block);
    f.render_widget(input_p, chunks[1]);

    let footer_hints = Line::from(vec![
        Span::styled("[Enter] ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
        Span::raw("Save Preset    "),
        Span::styled("[Esc] ", Style::default().fg(theme.text_muted)),
        Span::raw("Cancel"),
    ]);
    f.render_widget(
        Paragraph::new(footer_hints).alignment(Alignment::Center),
        chunks[3],
    );
}

pub fn render_help_modal(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
) {
    let dialog_area = centered_rect(75, 88, area);
    f.render_widget(Clear, dialog_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.primary))
        .title(Span::styled(
            " 📖 Zeno Keybindings & Help ",
            Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(dialog_area);
    f.render_widget(block, dialog_area);

    let shortcuts = [
        ("Tab / Shift+Tab", "Switch focus between Timer ↔ Sound Mixer ↔ Visualizer"),
        ("f", "Toggle Fullscreen for the currently focused module"),
        ("Timer: Space/Enter", "Start / Pause active timer"),
        ("Timer: h / l", "Adjust duration (±5 mins) for Pomodoro & Countdown"),
        ("Timer: j / k", "Switch Timer mode (Pomodoro, Stopwatch, Countdown)"),
        ("Timer: r", "Reset active timer or skip to next Pomodoro interval"),
        ("Timer: 1 / 2 / 3", "Direct jump to Pomodoro, Stopwatch, or Countdown"),
        ("Mixer: j / k", "Navigate sound tracks in mixer"),
        ("Mixer: h / l", "Decrease / Increase volume of selected track"),
        ("Mixer: Enter", "Toggle selected track ON / OFF"),
        ("Mixer: a", "Add an audio file"),
        ("Mixer: R / Ctrl+D", "Rename / delete the selected custom sound entry"),
        ("v", "Open Atmosphere Menu (select from 12 living animations)"),
        ("p", "Open Preset Browser modal (select, preview, apply, or delete)"),
        ("S / Ctrl+S", "Save current mix as a new User Preset"),
        ("b", "Cycle binaural beats frequency (Alpha 10Hz / Beta 14Hz / Gamma 40Hz)"),
        ("m", "Mute / Unmute all audio output"),
        ("+ / -", "Master volume up / down"),
        ("?", "Toggle this Help overlay"),
        ("q / Esc", "Quit application (or close modal / exit fullscreen)"),
    ];

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        "Zeno is a calm terminal focus companion and ambient noise generator.",
        Style::default().fg(theme.secondary).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::raw(""));

    for (key, desc) in shortcuts {
        lines.push(Line::from(vec![
            Span::styled(format!("{:<18}", key), Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
            Span::styled(desc, Style::default().fg(theme.text)),
        ]));
    }

    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        "Press [Esc], [q], or [?] to close this help window.",
        Style::default().fg(theme.text_muted).add_modifier(Modifier::ITALIC),
    )));

    f.render_widget(Paragraph::new(lines), inner);
}
