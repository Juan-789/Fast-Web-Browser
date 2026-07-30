#![allow(unused)]

mod app;
mod chrome;
mod input;
mod layout;
mod nav;
mod net;
mod paint;
mod parse;
mod style;
mod text;
mod theme;

use std::num::NonZeroU32;
use std::rc::Rc;

use winit::{
    event::{Event, WindowEvent, KeyEvent, MouseScrollDelta},
    event_loop::{EventLoop, ControlFlow},
    keyboard::{KeyCode, PhysicalKey},
    window::WindowBuilder,
};

use crate::app::{App, Focus};
use input::Action;
use paint::Canvas;
use text::Text;

fn main() {
    let start_url = "https://seirdy.one/".to_owned();
    let (dom, diags) = nav::navigate(&start_url).expect("initial navigation failed");

    println!("Parsed {} nodes", dom.len());
    if !diags.is_empty() {
        println!("\n── Parse diagnostics ──────────────────");
        for d in &diags {
            println!("  * {}", d.message);
            println!("    hint: {}", d.hint);
        }
    }

    let mut app = App::new(start_url, dom, diags);

    // --- window setup ----------------------------------------------------
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    let window = Rc::new(
        WindowBuilder::new()
            .with_title("macondo")
            .with_inner_size(winit::dpi::LogicalSize::new(1024u32, 768u32))
            .build(&event_loop)
            .expect("Failed to create window"),
    );

    let context = softbuffer::Context::new(window.clone())
        .expect("Failed to create softbuffer context");
    let mut surface = softbuffer::Surface::new(&context, window.clone())
        .expect("Failed to create softbuffer surface");

    let text = Text::new();
    let mut display_list = layout::layout(&app.dom, 1024, &text);
    let mut mouse_x: i32 = 0;
    let mut mouse_y: i32 = 0;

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
                if matches!(app.focus, Focus::UrlBar) {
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
                                // (resolved)
                                app.navigate_to(resolved);
                                let w = window.inner_size().width as usize;
                                display_list = layout::layout(&app.dom, w, &text);
                            }
                        }
                        KeyCode::Backspace => {
                            if let Some(prev) = app.url_bar.text[..app.url_bar.cursor].chars().next_back() {
                                app.url_bar.cursor -= prev.len_utf8();
                                app.url_bar.text.remove(app.url_bar.cursor);
                            }
                        }
                        KeyCode::ArrowLeft => {
                            if let Some(prev) = app.url_bar.text[..app.url_bar.cursor].chars().next_back() {
                                app.url_bar.cursor -= prev.len_utf8();
                            }
                        }
                        KeyCode::ArrowRight => {
                            if let Some(next) = app.url_bar.text[app.url_bar.cursor..].chars().next() {
                                app.url_bar.cursor += next.len_utf8();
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
                        app.scroll_y = (app.scroll_y + dy).max(0);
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
                app.scroll_y = (app.scroll_y + dy).max(0);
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

                let doc_y = mouse_y - app.chrome_mode.page_top() as i32 + app.scroll_y; //the top of the doc
                match input::hit_test(&display_list, mouse_x, doc_y) {
                    Some(Action::Navigate(href)) => {
                        println!("clicked: {}", href);
                        let resolved = nav::resolve_relative_url(&app.url, &href);
                        if !resolved.is_empty() {
                            app.navigate_to(resolved);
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

            Event::WindowEvent { event: WindowEvent::CursorMoved { position, .. }, .. } => {
                mouse_x = position.x as i32;
                mouse_y = position.y as i32;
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

                let mut buffer = surface.buffer_mut().unwrap();
                let buf: &mut [u32] = &mut buffer;
                let mut canvas = Canvas { buf, width, height };

                display_list = layout::layout(&app.dom, width, &text);
                paint::paint(&display_list, &mut canvas, &text, app.scroll_y, app.chrome_mode.page_top());
                chrome::paint_chrome(&mut canvas, &app.chrome_mode, &app.focus, &app.url_bar, &text);

                if !app.diags.is_empty() {
                    paint::paint_diagnostics(&app.diags, height / 2, &mut canvas, &text);
                }
                paint::paint_debug_overlay(&app.dom, &mut canvas, &text);

                buffer.present().unwrap();
            }

            _ => {}
        }
    }).expect("Event loop error");
}
