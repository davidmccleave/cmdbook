use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, List, ListItem, Padding, Paragraph};
use ratatui::Frame;

use crate::app::{App, Mode, View};

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(3)])
        .split(area);
    let list_area = chunks[0];
    let status_area = chunks[1];

    // Leave room for the block border + highlight symbol on each side.
    let wrap_width = (list_area.width as usize).saturating_sub(6).max(10);
    let divider = "─".repeat(list_area.width.saturating_sub(2).max(1) as usize);
    let selected = app.state.selected();

    let items: Vec<ListItem> = app
        .filtered
        .iter()
        .enumerate()
        .map(|(pos, &idx)| {
            let exe = &app.all[idx];
            let is_selected = selected == Some(pos);
            let is_favorite = app.favorites.contains(&exe.name);

            // Paint the highlight ourselves (padded to the content width) so
            // it covers only the name/description lines, not the divider —
            // ratatui's built-in highlight_style would tint the whole item
            // including the divider row.
            let mut name_style = Style::default().add_modifier(Modifier::BOLD);
            let mut desc_style = Style::default();
            if is_selected {
                name_style = name_style.bg(Color::Blue).fg(Color::White);
                desc_style = desc_style.bg(Color::Blue).fg(Color::White);
            }

            let mut lines = vec![Line::from(Span::styled(
                name_line(&exe.name, is_favorite, wrap_width),
                name_style,
            ))];
            for wrapped in wrap_text(&exe.description, wrap_width) {
                lines.push(Line::from(Span::styled(pad(&wrapped, wrap_width), desc_style)));
            }
            lines.push(Line::from(Span::styled(
                divider.clone(),
                Style::default().fg(Color::DarkGray),
            )));
            ListItem::new(Text::from(lines))
        })
        .collect();

    let view_label = match app.view {
        View::All => "All",
        View::Favorites => "Favorites",
    };
    let title = format!(" cmdbook — {view_label} ({}) ", app.filtered.len());
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title)
                .padding(Padding::new(0, 0, 1, 0)),
        )
        .highlight_symbol("▶ ");

    frame.render_stateful_widget(list, list_area, &mut app.state);

    let status_text = match app.mode {
        Mode::Search => format!("/{}", app.query),
        Mode::Normal if !app.query.is_empty() => format!(
            "filter: \"{}\"  (Esc clears)   j/k move · f favorite · Tab view · q quit",
            app.query
        ),
        Mode::Normal => {
            "j/k move · g/G top/bottom · f favorite · Tab view · / search · q quit".to_string()
        }
    };
    let status = Paragraph::new(status_text).block(Block::default().borders(Borders::ALL));
    frame.render_widget(status, status_area);
}

/// Render the name line, right-aligning a star for favorited executables.
/// Truncates long names (rare) so the star always has room to sit flush
/// against the right edge of the content area.
fn name_line(name: &str, is_favorite: bool, width: usize) -> String {
    if !is_favorite {
        return pad(name, width);
    }

    const STAR: &str = " ★";
    let reserved = STAR.chars().count();
    let name_width = width.saturating_sub(reserved);
    let name_count = name.chars().count();

    let truncated = if name_count > name_width && name_width > 1 {
        let mut s: String = name.chars().take(name_width - 1).collect();
        s.push('…');
        s
    } else if name_count > name_width {
        name.chars().take(name_width).collect()
    } else {
        name.to_string()
    };

    format!("{}{STAR}", pad(&truncated, name_width))
}

/// Pad with trailing spaces so a highlighted line's background fills the
/// full content width instead of stopping at the end of the text.
fn pad(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len >= width {
        text.to_string()
    } else {
        format!("{text}{}", " ".repeat(width - len))
    }
}

/// Naive greedy word-wrap so descriptions read cleanly at any terminal width.
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.len() + 1 + word.len() <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}
