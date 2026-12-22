// ============================================================
//  macondo — palette
//  Three background depths, one accent, one desaturated status color.
// ============================================================

// backgrounds, darkest to lightest
pub const FIELD_BG:  u32 = 0xFF11110F; // url field — inset relative to chrome
pub const CHROME_BG: u32 = 0xFF242420; // chrome bar
pub const FIELD_SELECTION: u32 = 0xB3D7FF;

// Document UA defaults. Keep these separate from the dark browser chrome:
// a page without author CSS should start with Chrome-like white canvas,
// black text, and the standard unvisited link color.
pub const PAGE_BG_COLOR:   u32 = 0xFFFFFFFF;
pub const PAGE_TEXT_COLOR: u32 = 0xFF000000;
pub const PAGE_LINK_COLOR: u32 = 0xFF0000EE;

// text
pub const TEXT_COLOR:  u32 = 0xFFE8E8E0; // off-white text
pub const DIM_COLOR:   u32 = 0xFF888880; // muted / secondary text
pub const ERROR_COLOR: u32 = 0xFFFF5555; // parse diagnostics

// desaturated status (debug overlay, RAM counter, etc.)
pub const STATUS_COLOR: u32 = 0xFF44FF88;
