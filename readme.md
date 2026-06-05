# pilgrim

A handmade web browser written in Rust. No JavaScript. No committees. No bloat.

Every parser, every layout algorithm, every pixel routine is written by hand.
No HTML parser crates. No HTTP client crates. No JS engine.
You know every line. You wrote every line.

---

## Philosophy

Modern browsers are built by committees to run the broken web.
Chrome uses a gigabyte of RAM to show you a blog post.
JavaScript was written in 10 days in 1995. We've been paying for it since.

pilgrim is built on opposite principles.

**Article I**
This browser does not patch your mistakes.
If your markup is wrong, it says so — with source location, underlines, and hints.
There is no silent recovery.

**Article II**
This browser does not run JavaScript.
Not because it can't. Because it won't.
Interactivity is handled by Rust compiled to WebAssembly, via a DOM ABI we define.

**Article III**
A site that does not run here is a broken site.
Not an incompatible browser.

---

## Goals

- **Single-digit MB RAM baseline.** No multi-process architecture. One process, one framebuffer.
- **Strict markup enforcement.** Errors are rendered inline with Rust-compiler-quality diagnostics.
- **Flat DOM.** Structure of Arrays instead of a pointer-chasing tree. Pre-order traversal is a loop over a Vec.
- **Fixed content model.** Every element can contain rich inline text. No tag arbitrarily forbids underlines or spans inside it.
- **Rust as the scripting language.** Compile to WASM, run in pilgrim. We define the DOM ABI.
- **Every line understood.** No magic crates for the core pipeline. Hand-rolled HTTP, parser, layout, renderer.

---

## Architecture

```
Window (winit + softbuffer)
    └── Renderer          — software rasterizer, writes u32 pixels directly
        └── Layout Engine — flat loop over DOM, produces layout boxes
            └── Flat DOM  — Structure of Arrays, pre-allocated, reused across page loads
                └── Parser        — hand-rolled state machine tokenizer
                    └── SIMD Scanner  — AVX2 on x86, NEON on ARM for < > scanning
                        └── TCP Fetcher   — raw std::net, no reqwest
```

---

## Current Status

- [x] Window opens, pixels render
- [x] HTML parsed into flat SoA DOM
- [x] Text renders with word wrap and scrolling
- [x] RAM counter visible from day one
- [x] SIMD-accelerated tag scanning (AVX2)
- [ ] Raw TCP fetch
- [ ] CSS subset (color, font-size, margin)
- [ ] Inline error diagnostics rendered in page
- [ ] WASM runtime (wasmi)
- [ ] DOM ABI + pilgrim-std crate
- [ ] TLS
- [ ] NEON path for Apple Silicon

---

## Platform targets

| Target | Status |
|---|---|
| `aarch64-apple-darwin` (M-series Mac) | working |
| `x86_64-apple-darwin` (Intel Mac) | working |
| `x86_64-unknown-linux-gnu` | planned |
| `x86_64-pc-windows-msvc` | planned |

---

## Building

```bash
cargo build --release
cargo run
```

No system dependencies. Font is embedded at compile time.

---

## Crates used (and why each one is allowed)

| Crate | Reason |
|---|---|
| `winit` | OS window and input events — infrastructure below our layer |
| `softbuffer` | Raw pixel framebuffer access |
| `fontdue` | Glyph rasterization — pure Rust, no system font renderer |

Everything above the window is ours.

---

## Influences

- TempleOS — one person, raw vision, every line owned
- Ladybird — built in the open, from scratch
- Servo — proof Rust can drive a browser engine