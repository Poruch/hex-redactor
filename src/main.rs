mod app;
mod buffer;
mod cli_params;
mod logger;
mod models;
mod ui;

use crossterm::event::poll;
use std::time::Duration;

use clap::Parser;
use cli_params::Cli;
use crossterm::event::{read, Event, KeyCode, KeyModifiers};

use buffer::{copy_selection, paste_clipboard};

use models::Mode;

use crate::{app::App, models::Selection};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::try_parse()?;

    if cli.version {
        println!("hex_editor {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let filename = match cli.file {
        Some(f) => f,
        None => {
            eprintln!("Файл не указан. Используйте --help для справки.");
            std::process::exit(1);
        }
    };
    let mut app = App::new(&filename, cli.offset)?;

    app.screen.setup()?;
    app.logger.borrow_mut().fix_log = true;
    loop {
        app.render()?;

        if poll(Duration::from_millis(50))? {
            match read()? {
                Event::Paste(_data) => {
                    app.logger.borrow_mut().add_debug_log("Ctrl+V (вставка)", 4);
                    let selection = app.screen.selection_range().map_or_else(
                        || Selection {
                            start: None,
                            end: None,
                        },
                        |(s, e)| Selection {
                            start: Some(s),
                            end: Some(e),
                        },
                    );
                    paste_clipboard(
                        &selection,
                        app.screen.get_pos(),
                        &mut app.hex_data.data,
                        &mut app.logger,
                    )?;
                }
                Event::Key(event) => {
                    // app.logger.borrow_mut().add_debug_log(
                    //     &format!(
                    //         "Key: code={:?}, modifiers={:?}",
                    //         event.code, event.modifiers
                    //     ),
                    //     3,
                    // );
                    let is_global = match (event.modifiers, event.code) {
                        (KeyModifiers::CONTROL, KeyCode::Char('s')) => {
                            // Ctrl+S: сохранить
                            if event.is_press() {
                                app.hex_data.save_to_file()?;
                                app.logger
                                    .borrow_mut()
                                    .add_user_log("Сохранение прошло успешно", 3);
                                true
                            } else {
                                false
                            }
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('q')) => {
                            // Ctrl+Q: выход
                            return Ok(());
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('f')) => {
                            if event.is_press() {
                                app.logger
                                    .borrow_mut()
                                    .add_debug_log("Ctrl+C (копирование)", 3);
                                if let Some((s, e)) = app.screen.selection_range() {
                                    app.logger
                                        .borrow_mut()
                                        .add_system_log(&format!("start copy:{} end:{}", s, e), 5);
                                    copy_selection(
                                        &Selection {
                                            start: Some(s),
                                            end: Some(e),
                                        },
                                        &app.hex_data.data,
                                    )?;
                                }
                                true
                            } else {
                                false
                            }
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('g')) => {
                            if event.is_press() {
                                app.logger
                                    .borrow_mut()
                                    .add_debug_log("Shift+V (Вставка)", 3);
                                let selection = app.screen.selection_range().map_or_else(
                                    || Selection {
                                        start: None,
                                        end: None,
                                    },
                                    |(s, e)| Selection {
                                        start: Some(s),
                                        end: Some(e),
                                    },
                                );
                                paste_clipboard(
                                    &selection,
                                    app.screen.get_pos(),
                                    &mut app.hex_data.data,
                                    &mut app.logger,
                                )?;
                                true
                            } else {
                                false
                            }
                        }
                        (_, KeyCode::Esc) => {
                            break;
                        }
                        _ => false,
                    };
                    if is_global {
                        continue;
                    }
                    match app.mode {
                        Mode::View => match (event.modifiers, event.code) {
                            (KeyModifiers::SHIFT, KeyCode::Right) => {
                                if event.is_press() {
                                    app.screen.move_selection_right(&app.hex_data);
                                }
                            }
                            (KeyModifiers::SHIFT, KeyCode::Left) => {
                                if event.is_press() {
                                    app.screen.move_selection_left(&app.hex_data);
                                }
                            }
                            (_, KeyCode::Right) => {
                                if event.is_press() {
                                    app.screen.move_right(&app.hex_data);
                                }
                            }
                            (_, KeyCode::Left) => {
                                if event.is_press() {
                                    app.screen.move_left(&app.hex_data);
                                }
                            }
                            (_, KeyCode::Up) => {
                                if event.is_press() {
                                    app.screen.move_up(&app.hex_data);
                                }
                            }
                            (_, KeyCode::Down) => {
                                if event.is_press() {
                                    app.screen.move_down(&app.hex_data);
                                }
                            }
                            (_, KeyCode::Char('e') | KeyCode::Char('E') | KeyCode::Enter) => {
                                if event.is_press() {
                                    app.mode = Mode::Edit {
                                        input: "".to_string(),
                                    };
                                }
                            }

                            _ => {}
                        },
                        Mode::Edit { ref mut input } => match event.code {
                            KeyCode::Backspace => {
                                if event.is_press() {
                                    input.pop();
                                }
                            }
                            KeyCode::Char(c) => {
                                if event.is_press() && c.is_ascii_hexdigit() {
                                    if input.len() < 2 {
                                        input.push(c);
                                    }
                                }
                            }
                            KeyCode::Enter => {
                                if event.is_press() {
                                    if let Ok(byte) = u8::from_str_radix(input, 16) {
                                        app.hex_data.edit_byte(*app.screen.get_pos(), byte);
                                        app.logger
                                            .borrow_mut()
                                            .add_user_log("Байт успешно изменен", 3);
                                    }
                                    app.mode = Mode::View;
                                }
                            }
                            _ => {}
                        },
                        _ => {}
                    }
                }
                _other => {
                    // app.logger
                    //     .borrow_mut()
                    //     .add_debug_log(&format!("Необработанное событие: {:?}", other), 3);
                }
            }
        }
        app.logger.borrow_mut().retain()
    }
    app.dispose()?;
    Ok(())
}
