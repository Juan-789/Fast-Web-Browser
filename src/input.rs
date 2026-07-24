// ============================================================
//  macondo — input
//  hit_test resolves a click against a DisplayList; handle_key
//  routes physical keys to actions. Both feed the same Action enum
//  that main's event loop dispatches on.
// ============================================================
use winit::keyboard::KeyCode;

use crate::layout::DisplayList;

pub enum Action {
    Navigate(String),
    ScrollBy(i32),
    TextboxClick,
    Exit,
}

// `doc_x`/`doc_y` are in document space — the same space DisplayList
// runs live in (no scroll, no viewport offset baked in).
pub fn hit_test(dl: &DisplayList, doc_x: i32, doc_y: i32) -> Option<Action> {
    for run in &dl.runs {
        let Some(href) = &run.link else { continue };
        let top    = run.y - run.font_size as i32;
        let bottom = run.y + (run.font_size * 0.3) as i32; // a little descent

        if doc_x >= run.x && doc_x < run.x + run.width
            && doc_y <= run.y && doc_y > run.y - run.font_size as i32 {
            return Some(Action::Navigate(href.clone()));
        }
    }
    None
}

pub fn handle_key(key: KeyCode) -> Option<Action> {
    match key {
        KeyCode::Escape    => Some(Action::Exit),
        KeyCode::ArrowUp   => Some(Action::ScrollBy(-40)),
        KeyCode::ArrowDown => Some(Action::ScrollBy(40)),
        KeyCode::PageUp    => Some(Action::ScrollBy(-300)),
        KeyCode::PageDown  => Some(Action::ScrollBy(300)),
        _                  => None,
    }
}
