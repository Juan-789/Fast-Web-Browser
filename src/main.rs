#![allow(unused)]

mod app;
mod chrome;
mod css;
mod input;
mod layout;
mod nav;
mod net;
mod page;
mod paint;
mod parse;
mod style;
mod text;
mod theme;

use std::{cmp::{max, min}, num::NonZeroU32};
use std::rc::Rc;

use arboard::Clipboard;
use winit::{
    event::{Event, KeyEvent, MouseScrollDelta, WindowEvent}, event_loop::{ControlFlow, EventLoop}, keyboard::{KeyCode, ModifiersState, PhysicalKey}, window::WindowBuilder,
};

#[cfg(windows)]
use insomnio::get_process_stats;

use crate::app::{App, Focus};
use crate::page::Page;
use input::Action;
use paint::Canvas;
use text::Text;

#[cfg(windows)]
fn log_memory(stage: &str) {
    match get_process_stats() {
        Ok(stats) => {
            let mib = 1_048_576.0;

            println!(
                "[Insomnio] {:<22} RAM: {:>8.3} MiB | Peak: {:>8.3} MiB | Faults: {}",
                stage,
                stats.WorkingSetSize as f64 / mib,
                stats.PeakWorkingSetSize as f64 / mib,
                stats.PageFaultCount
            );
        }
        Err(e) => eprintln!("[Insomnio] {e}"),
    }
}

#[cfg(not(windows))]
fn log_memory(_: &str) {}

fn main() {
    log_memory("Startup");
    let start_url = std::env::args().nth(1).unwrap_or_else(nav::rendering_example_url);
    let text = Text::new();
    log_memory("Text init");
    let init_width = 1024.0;
    let mut page = Page::new();
    log_memory("empty page");
    let bytes = nav::fetch(&start_url).expect("initial navigation failed"); // later should be the main page
    log_memory("HTML Fetched");
    page.navigate_with_url(&bytes, &start_url, init_width, &text);
    log_memory("Page processed");
    println!("Parsed {} nodes", page.dom.len());
    if !page.diags.is_empty() {
        println!("\n── Parse diagnostics ──────────────────");
        for d in &page.diags {
            println!("  * {}", d.message);
            println!("    hint: {}", d.hint);
        }
    }
    let mut app = App::new(start_url, page, init_width as usize);
    log_memory("App initialized");
    // --- window setup ----------------------------------------------------
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    log_memory("Event Loop");
    let window = Rc::new(
        WindowBuilder::new()
            .with_title("macondo")
            .with_inner_size(winit::dpi::LogicalSize::new(1024u32, 768u32))
            .build(&event_loop)
            .expect("Failed to create window"),
    );
    log_memory("window created");

    let context = softbuffer::Context::new(window.clone())
        .expect("Failed to create softbuffer context");
    log_memory("softbuffer context");
    let mut surface = softbuffer::Surface::new(&context, window.clone())
        .expect("Failed to create softbuffer surface");
    log_memory("softbuffer context");
    let mut mouse_x: i32 = 0;
    let mut mouse_y: i32 = 0;
    let mut modifiers = ModifiersState::empty();
    // Clipboard access is optional: a compositor may temporarily deny it, but
    // that should not prevent the browser window from starting.
    let mut clipboard = Clipboard::new().map_err(|err| {
        eprintln!("clipboard unavailable: {err}");
        err
    }).ok();
    log_memory("clipboard");
    let mut first_frame = true;
    event_loop.run(move |event, elwt| {
        elwt.set_control_flow(ControlFlow::Wait);

        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                elwt.exit();
            }

            Event::WindowEvent {
                event: WindowEvent::KeyboardInput {
                    event: KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state: winit::event::ElementState::Pressed,
                        text: typed_char,
                        ..
                    }, ..
                }, ..
            } => {
                // Debug: dump the current page's resolved layout as JSON
                // Lines, diffable against Chrome DevTools' equivalent
                // querySelectorAll('*') dump. Works regardless of focus.
                if modifiers.control_key() && key == KeyCode::KeyD {
                    let dump = app.page.dump();
                    let line_count = dump.lines().count();
                    match std::fs::write("macondo_dump.ndjson", &dump) {
                        Ok(())   => println!("dumped {line_count} elements to macondo_dump.ndjson"),
                        Err(err) => eprintln!("failed to write macondo_dump.ndjson: {err}"),
                    }
                    return;
                }
                if modifiers.control_key() && key == KeyCode::KeyM {
                    log_memory("Manual snapshot");
                    return;
                }

                if matches!(app.focus, Focus::UrlBar) {
                    // Treat Ctrl as the command modifier on Linux/Windows and
                    // Command (Super) as it on macOS. Copying the entire bar
                    // is intentional for now: the URL bar has no selection
                    // range yet.
                    let command = modifiers.control_key() || modifiers.super_key();
                    let shift = modifiers.shift_key();
                    //check if there's any text selected???
                
                    if command && key == KeyCode::KeyC {
                        if let Some(clipboard) = &mut clipboard {
                            let bar = &mut app.url_bar;
                            if bar.selection.is_some() {
                                let (a, c) = bar.selection.unwrap();
                                if let Err(err) = clipboard.set_text(&bar.text[(min(a,c) as usize)..(max(a, c) as usize)]) {
                                    eprintln!("could not copy selected URL bar text: {err}");
                                }
                            } else {
                                if let Err(err) = clipboard.set_text(&bar.text.clone()) {
                                    eprintln!("could not copy URL bar text: {err}");
                                }
                            }
                        }
                        return;
                    }

                    if command && key == KeyCode::KeyV {
                        if let Some(clipboard) = &mut clipboard {
                            match clipboard.get_text() {
                                Ok(pasted) => {
                                    // The URL bar is a single-line field. This
                                    // matches normal typing by dropping control
                                    // characters such as a trailing newline.
                                    for c in pasted.chars().filter(|c| !c.is_control()) {
                                        app.url_bar.text.insert(app.url_bar.cursor, c);
                                        app.url_bar.cursor += c.len_utf8();
                                    }
                                }
                                Err(err) => eprintln!("could not paste into URL bar: {err}"),
                            }
                        }
                        window.request_redraw();
                        return;
                    }

                    match key {
                        KeyCode::Escape => { app.blur(); }
                        KeyCode::Enter  => {
                            println!("I'm feeling lucky!");
                            let url = app.url_bar.text.clone();
                            println!("url: {}", url);
                            app.blur(); //resolved just formats relative links, bad name
                            // let resolved = nav::resolve_url(&app.url, &url);
                            let resolved = nav::url_fixup(&url);//make a flag here or something
                            println!("res: {}", &resolved);
                            if !resolved.is_empty() {//i dont like this
                                let w = window.inner_size().width as f32;
                                log_memory("before nav enter");
                                app.navigate_to(resolved, w, &text);
                                log_memory("after nav enter");
                                first_frame = true
                            }
                        }
                        KeyCode::Backspace => {
                            let bar = &mut app.url_bar;
                                if let Some((a, b)) = bar.selection.take().filter(|(a, b)| a != b) {
                                    let start = min(a, b);
                                    let end = max(a, b);
                                    bar.text.replace_range(start..end, "");
                                    bar.cursor = start;
                                } else if let Some(prev) = app.url_bar.text[..app.url_bar.cursor].chars().next_back() {
                                    app.url_bar.cursor -= prev.len_utf8();
                                    app.url_bar.text.remove(app.url_bar.cursor);
                            }
                        }
                        KeyCode::ArrowLeft => {
                            let bar = &mut app.url_bar;
                            let o_cursor = bar.cursor;
                            if let Some(prev) = bar.text[..o_cursor].chars().next_back() {
                                bar.cursor -= prev.len_utf8();
                                if shift {
                                    let anchor = match bar.selection {
                                                Some((anchor, _)) => anchor,
                                                None => o_cursor,
                                            };
                                    bar.select(anchor, bar.cursor);
                                } else if !shift {
                                    bar.selection = None;
                                }
                            }
                        }
                        KeyCode::ArrowRight => {
                            let bar = &mut app.url_bar;
                            let o_cursor = bar.cursor;
                            if let Some(next) = bar.text[o_cursor..].chars().next() {
                                bar.cursor += next.len_utf8();
                                if shift {
                                    let anchor = match bar.selection {
                                                Some((anchor, _)) => anchor,
                                                None => o_cursor,
                                            };
                                    bar.select(anchor, bar.cursor);
                                } else if !shift {
                                    bar.selection = None;
                                }
                            }
                        }
                        _ => {
                            if let Some(t) = typed_char {
                                for c in t.chars().filter(|c| !c.is_control()) {
                                    app.url_bar.text.insert(app.url_bar.cursor, c);
                                    app.url_bar.cursor += c.len_utf8();
                                    println!("{}", app.url_bar.text);

                                }
                            }
                        }   // printable chars — see note below
                    }
                    window.request_redraw();
                    return;   // swallow — don't fall through to page keys
                }

                // page focus
                match input::handle_key(key) {
                    Some(Action::Exit)        => elwt.exit(),
                    Some(Action::ScrollBy(dy)) => {
                        let y = app.page.scroll_y.saturating_add(dy);
                        let viewport_height = (window.inner_size().height as usize).saturating_sub(app.chrome_mode.page_top());
                        app.page.set_scroll(y, viewport_height);
                        window.request_redraw();
                    }
                    _ => {}
                }
            }

            Event::WindowEvent {
                event: WindowEvent::MouseWheel { delta, .. }, ..
            } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -(y * 40.0) as i32,
                    MouseScrollDelta::PixelDelta(pos) => -pos.y as i32,
                };
                let y = app.page.scroll_y.saturating_add(dy);
                let viewport_height = (window.inner_size().height as usize).saturating_sub(app.chrome_mode.page_top());
                app.page.set_scroll(y, viewport_height);
                window.request_redraw();
            }

            Event::WindowEvent {
                event: WindowEvent::MouseInput {
                    state: winit::event::ElementState::Pressed,
                    button: winit::event::MouseButton::Left,
                    ..
                }, ..
            } => {
                if mouse_y < app.chrome_mode.page_top() as i32 {
                    // check which chrome element was clicked

                    let (fx, fy, fw, fh) = chrome::url_field_rect(window.inner_size().width as usize);
                    if mouse_x >= fx && mouse_x < fx + fw && mouse_y >= fy && mouse_y < fy + fh {
                        app.focus = Focus::UrlBar;
                    } else {
                        // clicked chrome but not the field — blur the bar
                        app.focus = Focus::Page;
                    }
                    window.request_redraw();
                    return;
                }

                let doc_y = mouse_y - app.chrome_mode.page_top() as i32 + app.page.scroll_y; //the top of the doc
                match input::hit_test(&app.page.display, mouse_x, doc_y) {
                    Some(Action::Navigate(href)) => {
                        println!("clicked: {}", href);
                        let resolved = nav::resolve_relative_url(&app.url, &href);
                        if !resolved.is_empty() {
                            let w = window.inner_size().width as f32;
                            log_memory("before nav click");
                            app.navigate_to(resolved, w, &text);
                            log_memory("after nav click");
                            first_frame = true;
                            window.request_redraw();
                        }
                    }
                    Some(Action::TextboxClick) => {
                        println!("clicked: TextboxClick");
                    }
                    None => {}
                    _ => {}
                }
            }

            // Event::WindowEvent { event: WindowEvent::KeyboardInput {  event{Control, KeyC}, is_synthetic } }

            Event::WindowEvent { event: WindowEvent::CursorMoved { position, .. }, .. } => {
                mouse_x = position.x as i32;
                mouse_y = position.y as i32;
            }

            Event::WindowEvent { event: WindowEvent::ModifiersChanged(m), .. } => {
                modifiers = m.state();
            }

            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                window.request_redraw();
            }

            Event::WindowEvent { event: WindowEvent::RedrawRequested, .. } => {
                let size   = window.inner_size();
                let width  = size.width  as usize;
                let height = size.height as usize;
                if width == 0 || height == 0 { return; }

                surface.resize(
                    NonZeroU32::new(size.width).unwrap(),
                    NonZeroU32::new(size.height).unwrap(),
                ).unwrap();
                if first_frame {log_memory("surface resized");}
                // Phases 3-4 only re-run when the viewport width actually
                // changed — a pure scroll redraw never reaches build_layout_tree.
                app.resize_if_needed(width, &text);
                app.page.set_scroll(app.page.scroll_y, height.saturating_sub(app.chrome_mode.page_top()));
                if first_frame {log_memory("layout updated");}
                let mut buffer = surface.buffer_mut().unwrap();
                if first_frame {log_memory("buffer acquired");}
                let buf: &mut [u32] = &mut buffer;
                let mut canvas = Canvas { buf, width, height };

                paint::rasterize(&app.page.display, &mut canvas, &text, app.page.scroll_y, app.chrome_mode.page_top());
                if first_frame {log_memory("rasterize");}
                chrome::paint_chrome(&mut canvas, &app.chrome_mode, &app.focus, &app.url_bar, &text);
                if first_frame {log_memory("chrome painted");}
                if !app.page.diags.is_empty() {
                    paint::paint_diagnostics(&app.page.diags, height / 2, &mut canvas, &text);
                }
                paint::paint_debug_overlay(&app.page.dom, &mut canvas, &text);
                if first_frame{log_memory(("debug overlay"));}
                buffer.present().unwrap();
                if first_frame {
                    log_memory("Frame presented");
                    first_frame = false;
                }
            }

            _ => {}
        }
    }).expect("Event loop error");
}


