/*
    WARNING:

    This file is heavily done by Google Gemini since i never used ratatui and I knew it will take a while.
    Therefore, there might be some issues hiding somewhere I didn't check.
    Tho I've read the entire code, I've maybe gotten skill issued.
*/

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Flex, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
};

use std::io;

use crate::Command;
use crate::command::{Placeholder, extract_placeholders};

enum AppState {
    Browsing,
    Prompting {
        command_template: String,
        placeholders: Vec<Placeholder>,
        current_step: usize,
        text_input: String,
        option_state: ListState,
    },
    Filtering {
        filter: String,
    },
}
impl AppState {
    fn help_str(&self) -> &str {
        match self {
            AppState::Filtering { filter: _ } => "Esc: discart | Enter: set",
            _ => "↑/k: Up  |  ↓/j: Down  |  Enter: Select  |  q/Esc: Quit",
        }
    }
}

pub fn run(commands: &[Command]) -> io::Result<Option<String>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let mut filtered_commands: Vec<Command> = commands.to_vec();
    let mut current_filter = String::new();

    let mut state = ListState::default();
    state.select(Some(0));

    let mut app_state = AppState::Browsing;

    let result = loop {
        terminal.draw(|f| {
            render_main_list(
                f,
                &filtered_commands,
                &current_filter,
                app_state.help_str(),
                &mut state,
            );

            if let AppState::Prompting {
                placeholders,
                current_step,
                text_input,
                option_state,
                ..
            } = &mut app_state
                && let Some(placeholder) = placeholders.get(*current_step)
            {
                render_prompt_modal(
                    f,
                    placeholder,
                    text_input,
                    option_state,
                    *current_step,
                    placeholders.len(),
                );
            }

            if let AppState::Filtering { filter: new_filter } = &mut app_state {
                render_filter_modal(f, new_filter)
            }
        })?;

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }

            match &mut app_state {
                AppState::Browsing => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break Ok(None),
                    KeyCode::Down | KeyCode::Char('j') => {
                        let next = match state.selected() {
                            Some(i) => {
                                if i >= filtered_commands.len() - 1 {
                                    0
                                } else {
                                    i + 1
                                }
                            }
                            None => 0,
                        };
                        state.select(Some(next));
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        let prev = match state.selected() {
                            Some(i) => {
                                if i == 0 {
                                    filtered_commands.len() - 1
                                } else {
                                    i - 1
                                }
                            }
                            None => 0,
                        };
                        state.select(Some(prev));
                    }
                    KeyCode::Char('f') => {
                        app_state = AppState::Filtering {
                            filter: String::new(),
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(selected_idx) = state.selected() {
                            let cmd = &filtered_commands[selected_idx];
                            let placeholders = extract_placeholders(&cmd.command);

                            if placeholders.is_empty() {
                                break Ok(Some(cmd.command.clone()));
                            } else {
                                let mut opt_state = ListState::default();
                                opt_state.select(Some(0));
                                app_state = AppState::Prompting {
                                    command_template: cmd.command.clone(),
                                    placeholders,
                                    current_step: 0,
                                    text_input: String::new(),
                                    option_state: opt_state,
                                };
                            }
                        }
                    }
                    _ => {}
                },

                AppState::Prompting {
                    command_template,
                    placeholders,
                    current_step,
                    text_input,
                    option_state,
                } => {
                    let current_placeholder = &placeholders[*current_step];

                    match key.code {
                        KeyCode::Esc => {
                            app_state = AppState::Browsing;
                        }
                        KeyCode::Char(c) => {
                            text_input.push(c);
                        }
                        KeyCode::Backspace => {
                            text_input.pop();
                        }
                        _ if current_placeholder.choices.is_some() => {
                            let options = current_placeholder.choices.as_ref().unwrap();

                            match key.code {
                                KeyCode::Down | KeyCode::Char('j') => {
                                    let next = match option_state.selected() {
                                        Some(i) if i >= options.len() => 0,
                                        Some(i) => i + 1,
                                        None => 0,
                                    };
                                    option_state.select(Some(next));
                                }
                                KeyCode::Up | KeyCode::Char('k') => {
                                    let prev = match option_state.selected() {
                                        Some(0) => options.len(),
                                        Some(i) => i - 1,
                                        None => 0,
                                    };
                                    option_state.select(Some(prev));
                                }
                                KeyCode::Enter => {
                                    if let Some(i) = option_state.selected() {
                                        let value = match i {
                                            0 => &text_input,
                                            _ => &options[i - 1],
                                        };

                                        if !current_placeholder.required || !value.trim().is_empty()
                                        {
                                            *command_template = command_template
                                                .replace(&current_placeholder.raw, &value);
                                            *current_step += 1;
                                            *text_input = String::new();
                                            option_state.select(Some(0));

                                            if *current_step >= placeholders.len() {
                                                break Ok(Some(command_template.clone()));
                                            }
                                        }
                                    };
                                }

                                _ => {}
                            }
                        }
                        KeyCode::Enter => {
                            if !current_placeholder.required || !text_input.trim().is_empty() {
                                *command_template = command_template
                                    .replace(&current_placeholder.raw, text_input.trim());
                                *current_step += 1;
                                *text_input = String::new();
                                option_state.select(Some(0));

                                if *current_step >= placeholders.len() {
                                    break Ok(Some(command_template.clone()));
                                }
                            }
                        }
                        _ => {}
                    }
                }
                AppState::Filtering { filter } => {
                    match key.code {
                        KeyCode::Backspace => _ = filter.pop(),
                        KeyCode::Char(ch) => filter.push(ch),
                        KeyCode::Enter => {
                            filtered_commands = commands
                                .iter()
                                .filter(|c| c.name.contains(&filter.to_string()))
                                .cloned()
                                .collect();

                            current_filter = filter.to_string();
                            app_state = AppState::Browsing;
                        }
                        KeyCode::Esc => app_state = AppState::Browsing,
                        _ => {}
                    };
                }
            }
        }
    };

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

fn render_main_list(
    f: &mut Frame,
    commands: &[Command],
    current_filter: &str,
    help_str: &str,
    state: &mut ListState,
) {
    let chunks = Layout::default()
        .constraints([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(3),
        ])
        .split(f.area());

    let inner_width = chunks[0].width.saturating_sub(4) as usize;

    let items: Vec<ListItem> = commands
        .iter()
        .map(|cmd| {
            let name_str = format!("{:<16}", cmd.name);

            let path_str = cmd
                .file_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| cmd.file_path.to_string_lossy().to_string());

            let left_len = name_str.chars().count() - 2;
            let right_len = path_str.chars().count();

            let spaces_needed = inner_width.saturating_sub(left_len + right_len);
            let spacing = " ".repeat(spaces_needed);

            let text = Line::from(vec![
                Span::styled(
                    name_str,
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(spacing),
                Span::styled(path_str, Style::default().fg(Color::DarkGray)),
            ]);

            ListItem::new(text)
        })
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::TOP).title(format!(
            "Commands {}",
            if current_filter.len() != 0 {
                format!("/{}/", current_filter)
            } else {
                String::new()
            }
        )))
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(40, 40, 40))
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ")
        .highlight_spacing(ratatui::widgets::HighlightSpacing::Always);

    f.render_stateful_widget(list, chunks[0], state);

    let cmd_str: &str = match state.selected() {
        Some(index) => &commands[index].command,
        None => "",
    };

    f.render_widget(
        Paragraph::new(cmd_str)
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::NONE)),
        chunks[1],
    );

    let help_widget =
        Paragraph::new(help_str).block(Block::default().borders(Borders::TOP).title("Help "));
    f.render_widget(help_widget, chunks[2]);
}

fn render_prompt_modal(
    f: &mut Frame,
    p: &Placeholder,
    text_input: &str,
    option_state: &mut ListState,
    step: usize,
    total_steps: usize,
) {
    let area = centered_rect(
        Constraint::Percentage(60),
        Constraint::Percentage(35),
        f.area(),
    );
    f.render_widget(Clear, area);

    let req_label = if p.required {
        Span::styled(" (Required)", Style::default().fg(Color::Red))
    } else {
        Span::styled(" (Optional)", Style::default().fg(Color::DarkGray))
    };

    let title = Line::from(vec![
        Span::styled(
            format!(" [{}/{}] Variable: ", step + 1, total_steps),
            Style::default().fg(Color::White),
        ),
        Span::styled(
            &p.name,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        req_label,
        Span::raw(" "),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().bg(Color::Rgb(20, 20, 20)));

    f.render_widget(block.clone(), area);

    let inner_area = block.inner(area);

    let mut items: Vec<ListItem> = Vec::new();

    let span = if text_input.is_empty() {
        Span::styled("  (empty)", Style::default().fg(Color::DarkGray).italic())
    } else {
        Span::styled(
            format!("  {text_input}"),
            Style::default().fg(Color::DarkGray),
        )
    };

    items.push(ListItem::new(span));

    if let Some(options) = &p.choices {
        items.extend(
            options
                .iter()
                .map(|opt| ListItem::new(format!("  {}", opt))),
        );
    }

    let list = List::new(items)
        .highlight_style(
            Style::default()
                .fg(Color::Yellow)
                .bg(Color::Rgb(50, 50, 50))
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    f.render_stateful_widget(list, inner_area, option_state);
}

fn render_filter_modal(f: &mut Frame, new_filter: &mut String) {
    let area = centered_rect(Constraint::Length(60), Constraint::Length(3), f.area());
    f.render_widget(Clear, area);

    let title = Line::from(vec![Span::styled(
        format!("filter"),
        Style::default().fg(Color::White),
    )]);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().bg(Color::Rgb(20, 20, 20)));

    f.render_widget(block.clone(), area);

    let inner_area = block.inner(area);

    let text_input = Paragraph::new(new_filter.to_string());

    f.render_widget(text_input, inner_area);
}

fn centered_rect(x: Constraint, y: Constraint, r: Rect) -> Rect {
    let [area] = Layout::vertical([y]).flex(Flex::Center).areas(r);
    let [area] = Layout::horizontal([x]).flex(Flex::Center).areas(area);
    area
}
