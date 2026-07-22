// ============================================================
//  macondo — palette
//  Three background depths, one accent, one desaturated status color.
// ============================================================

// backgrounds, darkest to lightest
pub const FIELD_BG:  u32 = 0xFF11110F; // url field — inset relative to chrome
pub const CHROME_BG: u32 = 0xFF242420; // chrome bar
pub const BG_COLOR:  u32 = 0xFF1A1A1A; // page background

// text
pub const TEXT_COLOR:  u32 = 0xFFE8E8E0; // off-white text
pub const DIM_COLOR:   u32 = 0xFF888880; // muted / secondary text
pub const ERROR_COLOR: u32 = 0xFFFF5555; // parse diagnostics

// accent
pub const LINK_COLOR: u32 = 0xFF3366CC;

// desaturated status (debug overlay, RAM counter, etc.)
pub const STATUS_COLOR: u32 = 0xFF44FF88;
