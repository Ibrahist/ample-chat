use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

use super::app::App;
use crate::client::DisplayMessage;

/// Renders the full TUI layout:
/// - Top header bar (Title, TLS security status, connection state)
/// - Center: Left messages pane + Right online users pane
/// - Bottom: Input text box with live cursor and help instructions
pub fn render(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Header
            Constraint::Min(5),    // Messages & Users
            Constraint::Length(3), // Input box
        ])
        .split(f.area());

    render_header(f, app, chunks[0]);
    render_body(f, app, chunks[1]);
    render_input(f, app, chunks[2]);
}

fn render_header(f: &mut Frame, app: &App, area: Rect) {
    let tls_badge = if app.is_tls {
        Span::styled(
            " [TLS SECURE] ",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " [PLAINTEXT TRANSPORT] ",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
    };

    let status_badge = if app.connected {
        Span::styled(" ● Connected ", Style::default().fg(Color::Green))
    } else {
        Span::styled(
            format!(" ○ {} ", app.status),
            Style::default().fg(Color::Red),
        )
    };

    let title_line = Line::from(vec![
        Span::styled(
            " ample-chat ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("─ "),
        tls_badge,
        Span::raw("─ "),
        status_badge,
        Span::raw(format!("─ User: @{}", app.username)),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(title_line)
        .style(Style::default().fg(Color::DarkGray));

    f.render_widget(block, area);
}

fn render_body(f: &mut Frame, app: &App, area: Rect) {
    let body_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(80), // Messages
            Constraint::Percentage(20), // Users
        ])
        .split(area);

    render_messages(f, app, body_chunks[0]);
    render_users(f, app, body_chunks[1]);
}

fn format_short_time(timestamp: &str) -> &str {
    if timestamp.len() >= 19 {
        &timestamp[11..19]
    } else {
        timestamp
    }
}

fn display_width(text: &str) -> usize {
    Span::raw(text).width()
}

fn push_wrapped_token(
    token: &str,
    has_trailing_space: bool,
    max_width: usize,
    current: &mut String,
    lines: &mut Vec<String>,
) {
    let mut current_w = display_width(current);
    for ch in token.chars() {
        let mut buf = [0u8; 4];
        let ch_w = display_width(ch.encode_utf8(&mut buf));
        if current_w + ch_w > max_width && !current.is_empty() {
            lines.push(std::mem::take(current));
            current_w = 0;
        }
        current.push(ch);
        current_w += ch_w;
    }
    if has_trailing_space && current_w < max_width {
        current.push(' ');
    }
}

/// Wraps message text to fit within `max_width` terminal columns while preserving newlines.
fn wrap_message_lines(text: &str, max_width: usize) -> Vec<String> {
    let max_w = max_width.max(1);
    let mut result = Vec::new();

    for raw_line in text.split('\n') {
        if raw_line.is_empty() {
            result.push(String::new());
            continue;
        }

        let mut current = String::new();
        for token in raw_line.split_inclusive(' ') {
            let has_space = token.ends_with(' ');
            let word = token.trim_end_matches(' ');
            let word_w = display_width(word);
            let current_w = display_width(&current);

            if !current.is_empty() && current_w + word_w > max_w {
                result.push(current.trim_end_matches(' ').to_string());
                current.clear();
            }

            if word_w <= max_w {
                current.push_str(word);
                if has_space && display_width(&current) < max_w {
                    current.push(' ');
                }
            } else {
                push_wrapped_token(word, has_space, max_w, &mut current, &mut result);
            }
        }

        if !current.is_empty() {
            result.push(current.trim_end_matches(' ').to_string());
        }
    }

    if result.is_empty() {
        result.push(String::new());
    }

    result
}

/// Formats a single message as a WhatsApp-style left or right aligned block:
/// - Self messages (`msg.is_self`) align right with green accents.
/// - Peer messages (`!msg.is_self`) align left with cyan accents.
fn build_message_lines(msg: &DisplayMessage, inner_width: usize) -> Vec<Line<'static>> {
    let time_short = format_short_time(&msg.timestamp);
    let max_bubble_width = if inner_width >= 24 {
        (inner_width * 70 / 100).max(16)
    } else {
        inner_width.max(4)
    };
    let max_content_width = max_bubble_width.saturating_sub(3).max(1);

    let accent_color = if msg.failed {
        Color::Red
    } else if msg.is_self {
        Color::Green
    } else {
        Color::Cyan
    };

    let border_style = Style::default().fg(accent_color);
    let sender_style = Style::default()
        .fg(accent_color)
        .add_modifier(Modifier::BOLD);
    let time_style = Style::default().fg(Color::DarkGray);
    let content_style = if msg.failed {
        Style::default()
            .fg(Color::Red)
            .add_modifier(Modifier::ITALIC)
    } else {
        Style::default().fg(Color::White)
    };

    let wrapped = wrap_message_lines(&msg.content, max_content_width);
    let mut lines = Vec::with_capacity(wrapped.len() + 2);

    if msg.is_self {
        lines.push(
            Line::from(vec![
                Span::styled(format!("[{time_short}] "), time_style),
                Span::styled(format!("{} (you)", msg.sender), sender_style),
                Span::styled(" ╮", border_style),
            ])
            .alignment(Alignment::Right),
        );

        for segment in wrapped {
            lines.push(
                Line::from(vec![
                    Span::styled(segment, content_style),
                    Span::styled(" │", border_style),
                ])
                .alignment(Alignment::Right),
            );
        }

        lines.push(Line::from(Span::styled("───╯", border_style)).alignment(Alignment::Right));
    } else {
        lines.push(
            Line::from(vec![
                Span::styled("╭ ", border_style),
                Span::styled(msg.sender.clone(), sender_style),
                Span::styled(format!(" [{time_short}]"), time_style),
            ])
            .alignment(Alignment::Left),
        );

        for segment in wrapped {
            lines.push(
                Line::from(vec![
                    Span::styled("│ ", border_style),
                    Span::styled(segment, content_style),
                ])
                .alignment(Alignment::Left),
            );
        }

        lines.push(Line::from(Span::styled("╰───", border_style)).alignment(Alignment::Left));
    }

    lines
}

fn render_messages(f: &mut Frame, app: &App, area: Rect) {
    let inner_width = area.width.saturating_sub(2) as usize;
    let visible_height = area.height.saturating_sub(2) as usize;

    let mut lines: Vec<Line<'static>> = Vec::new();
    if app.messages.is_empty() {
        lines.push(
            Line::from(Span::styled(
                "No messages yet. Type below and press Enter to start chatting.",
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::ITALIC),
            ))
            .alignment(Alignment::Center),
        );
    } else {
        for (idx, msg) in app.messages.iter().enumerate() {
            lines.extend(build_message_lines(msg, inner_width));
            if idx + 1 < app.messages.len() {
                lines.push(Line::default());
            }
        }
    }

    // Auto-scroll based on visual line count so latest messages stay visible
    let scroll = if lines.len() > visible_height {
        (lines.len() - visible_height) as u16
    } else {
        0
    };

    let messages_widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Messages ({}) ", app.messages.len()))
                .style(Style::default().fg(Color::DarkGray)),
        )
        .scroll((scroll, 0));

    f.render_widget(messages_widget, area);
}

fn render_users(f: &mut Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = app
        .users
        .iter()
        .map(|u| {
            let is_self = u.username.eq_ignore_ascii_case(&app.username);
            let style = if is_self {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            ListItem::new(Line::from(vec![
                Span::styled(" • ", Style::default().fg(Color::Green)),
                Span::styled(&u.username, style),
            ]))
        })
        .collect();

    let users_list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(" Online ({}) ", app.users.len()))
            .style(Style::default().fg(Color::DarkGray)),
    );

    f.render_widget(users_list, area);
}

fn render_input(f: &mut Frame, app: &App, area: Rect) {
    let input = Paragraph::new(app.input.as_str())
        .style(Style::default().fg(Color::White))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Send Message (Enter to send • Esc to exit) ")
                .style(Style::default().fg(Color::Cyan)),
        );

    f.render_widget(input, area);

    // Place cursor in input box
    f.set_cursor_position((area.x + app.cursor_pos as u16 + 1, area.y + 1));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};

    fn sample_msg(sender: &str, content: &str, is_self: bool) -> DisplayMessage {
        DisplayMessage {
            id: "msg-1".to_string(),
            sender: sender.to_string(),
            counter: 0,
            timestamp: "2026-12-01T14:32:05Z".to_string(),
            content: content.to_string(),
            is_self,
            failed: false,
        }
    }

    #[test]
    fn test_wrap_message_lines_preserves_newlines_and_wraps_long_words() {
        let wrapped = wrap_message_lines("hello\nsuperlongwordtest", 8);
        assert_eq!(wrapped, vec!["hello", "superlon", "gwordtes", "t"]);
    }

    #[test]
    fn test_tui_renders_peer_on_left_and_self_on_right() {
        let backend = TestBackend::new(100, 20);
        let mut terminal = Terminal::new(backend).expect("test terminal");

        let mut app = App::new("alice", true);
        app.add_message(sample_msg("bob", "Hey Alice!", false));
        app.add_message(sample_msg("alice", "Hi Bob!", true));

        terminal.draw(|f| render(f, &app)).expect("draw");
        let buf = terminal.backend().buffer();

        let mut peer_col = None;
        let mut self_col = None;

        for y in 0..buf.area.height {
            let row: String = (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().chars().next().unwrap_or(' '))
                .collect();

            if let Some(pos) = row.find("Hey Alice!") {
                peer_col = Some(pos);
            }
            if let Some(pos) = row.find("Hi Bob!") {
                self_col = Some(pos);
            }
        }

        let peer_x = peer_col.expect("peer message should be rendered");
        let self_x = self_col.expect("self message should be rendered");

        // Messages pane occupies 80 cols (0..80), inner area is cols 1..79
        assert!(
            peer_x < 10,
            "expected peer message near left, got col {peer_x}"
        );
        assert!(
            self_x > 50,
            "expected self message near right edge of 80-col pane, got col {self_x}"
        );
    }

    #[test]
    fn test_tui_handles_narrow_terminal_without_panic() {
        let backend = TestBackend::new(20, 10);
        let mut terminal = Terminal::new(backend).expect("test terminal");

        let mut app = App::new("alice", false);
        app.add_message(sample_msg("bob", "Narrow terminal test 🚀", false));
        app.add_message(sample_msg("alice", "Reply here!", true));

        terminal.draw(|f| render(f, &app)).expect("narrow draw");
    }
}
