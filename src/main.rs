// ============================================================
//  macondo — main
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

use renderer::{ Renderer, Canvas };

fn resolve_url(current: &str, href: &str) -> String {
    if href.starts_with("https://") || href.starts_with("https://") {
        href.to_string()
    } else if href.starts_with('/') {
        let rest = current.trim_start_matches("https://").trim_start_matches("http://");
        let host = rest.split('/').next().unwrap_or("");
        let scheme = if current.starts_with("https") { "https"} else {"http"};
        format!("{}://{}{}", scheme, host, href)
    } else if href.starts_with('#') {
        String::new()
    } else {
        String::new()
    }
}


fn main() {
    let mut current = "https://seirdy.one/".to_owned();
    let mut html = network::fetch_website_html(&current).unwrap();
    let (mut dom, mut diags) = parser::parse(&html);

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
            .with_title("macondo")
            .with_inner_size(winit::dpi::LogicalSize::new(1024u32, 768u32))
            .build(&event_loop)
            .expect("Failed to create window"),
    );

    let context = softbuffer::Context::new(window.clone())
        .expect("Failed to create softbuffer context");
    let mut surface = softbuffer::Surface::new(&context, window.clone())
        .expect("Failed to create softbuffer surface");

    let mut renderer = Renderer::new();
    let mut scroll_y: i32 = 0;
    let mut link_rects: Vec<renderer::LinkRect> = Vec::new();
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

            Event::WindowEvent { 
                 event: WindowEvent::MouseInput { 
                    state: winit::event::ElementState::Pressed, 
                    button: winit::event::MouseButton::Left,
                    ..
                }, ..
            } => {
                let doc_y = mouse_y + scroll_y;
                for rect in &link_rects {
                    if mouse_x >= rect.x as i32 && mouse_x < (rect.x + rect.width) as i32
                    && doc_y >= rect.y as i32 && doc_y < (rect.y + rect.height) as i32 {
                        let resolved = resolve_url(&current, &rect.href);
                        if !resolved.is_empty() {
                            html = network::fetch_website_html(&resolved).unwrap();
                            (dom, diags) = parser::parse(&html);
                            current = resolved;
                            scroll_y = 0;
                            window.request_redraw();

                        }
                        println!("clicked: {}", rect.href);
                        break;
                    }
                }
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
                let mode = renderer::ChromeMode::Anchored;
                let mut canvas = Canvas {buf, width, height};
                link_rects = renderer.render_dom(&dom, scroll_y, mode.page_top(), &mut canvas);
                renderer.chrome_renderer(&mut canvas, &mode);

                if !diags.is_empty() {
                    renderer.render_diagnostics(&diags, height / 2, &mut canvas);
                }

                renderer.render_debug_overlay(&dom, &mut canvas);
                buffer.present().unwrap();
            }
            Event::WindowEvent {  event: WindowEvent::CursorMoved { position, .. }, ..} => {
                mouse_x = position.x as i32;
                mouse_y = position.y as i32;

            }

            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                window.request_redraw();
            }

            _ => {}
        }
    }).expect("Event loop error");
}
