// ============================================================
//  pilgrim — main
//  One window. One framebuffer. One process.
//  No JS. No bloat. Every line yours.
// ============================================================

#![allow(unused)]

mod dom;
mod parser;
mod renderer;
mod network;

use std::num::NonZeroU32;
use std::rc::Rc;

use winit::{
    event::{Event, WindowEvent, KeyEvent, MouseScrollDelta},
    event_loop::{EventLoop, ControlFlow},
    keyboard::{KeyCode, PhysicalKey},
    window::WindowBuilder,
};

use renderer::Renderer;

fn main() {
    let html = network::fetch_website_html("https://docs.rs/rustls/latest/rustls/").unwrap();
    // println!("{:?}", my.unwrap());
    // --- parse a test page -----------------------------------------------
//     let html = br#"
// <!DOCTYPE html>
// <html>
// <head><title>Pilgrim</title></head>
// <body>
//   <h1>pilgrim browser</h1>
//   <p>No JavaScript. No committees. No bloat.</p>
//   <p>Every tag you see was parsed by a hand-rolled state machine.
//      Every pixel was written by a software renderer.
//      This text is underlined inside a p tag, something HTML breaks.</p>
//   <div>
//     <p>RAM usage is in the bottom-right corner. Watch it stay small.</p>
//     <p>Scroll with your mouse wheel or arrow keys.</p>
//   </div>
//   <h2>The constitution</h2>
//   <p>This browser does not patch your mistakes.</p>
//   <p>This browser does not run JavaScript.</p>
//   <p>A site that does not load here is a broken site. Not an incompatible browser.</p>
// </body>
// </html>
// "#; 

    let (dom, diags) = parser::parse(&html);

    println!("Parsed {} nodes", dom.len());
    if !diags.is_empty() {
        println!("\n── Parse diagnostics ──────────────────");
        for d in &diags {
            println!("  * {}", d.message);
            println!("    hint: {}", d.hint);
        }
    }

    // --- window setup ----------------------------------------------------
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    let window = Rc::new(
        WindowBuilder::new()
            .with_title("pilgrim")
            .with_inner_size(winit::dpi::LogicalSize::new(1024u32, 768u32))
            .build(&event_loop)
            .expect("Failed to create window"),
    );

    let context = softbuffer::Context::new(window.clone())
        .expect("Failed to create softbuffer context");
    let mut surface = softbuffer::Surface::new(&context, window.clone())
        .expect("Failed to create softbuffer surface");

    let renderer = Renderer::new();
    let mut scroll_y: i32 = 0;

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
                match key {
                    KeyCode::Escape    => elwt.exit(),
                    KeyCode::ArrowUp   => { scroll_y -= 40; window.request_redraw(); }
                    KeyCode::ArrowDown => { scroll_y += 40; window.request_redraw(); }
                    KeyCode::PageUp    => { scroll_y -= 300; window.request_redraw(); }
                    KeyCode::PageDown  => { scroll_y += 300; window.request_redraw(); }
                    _                  => {}
                }
                scroll_y = scroll_y.max(0);
            }

            Event::WindowEvent {
                event: WindowEvent::MouseWheel { delta, .. }, ..
            } => {
                match delta {
                    MouseScrollDelta::LineDelta(_, y) => { scroll_y -= (y * 40.0) as i32; }
                    MouseScrollDelta::PixelDelta(pos) => { scroll_y -= pos.y as i32; }
                }
                scroll_y = scroll_y.max(0);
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

                renderer.render_dom(&dom, scroll_y, buf, width, height);

                if !diags.is_empty() {
                    renderer.render_diagnostics(&diags, height / 2, buf, width, height);
                }

                renderer.render_debug_overlay(&dom, buf, width, height);
                buffer.present().unwrap();
            }

            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                window.request_redraw();
            }

            _ => {}
        }
    }).expect("Event loop error");
}
