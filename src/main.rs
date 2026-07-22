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

use app::App;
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
                        ..
                    }, ..
                }, ..
            } => {
                match input::handle_key(key) {
                    Some(Action::Exit) => elwt.exit(),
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
                let doc_y = mouse_y - app.chrome_mode.page_top() as i32 + app.scroll_y;
                if let Some(Action::Navigate(href)) = input::hit_test(&display_list, mouse_x, doc_y) {
                    println!("clicked: {}", href);
                    let resolved = nav::resolve_url(&app.url, &href);
                    if !resolved.is_empty() {
                        app.navigate_to(resolved);
                        window.request_redraw();
                    }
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
                chrome::paint_chrome(&mut canvas, &app.chrome_mode);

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
