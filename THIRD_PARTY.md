# Third-party components and notices

Project GPL-3.0-or-later licensing does not relicense the original
game, external dependencies or redistributable runtimes. No original
game files are supplied. See [CREDITS](CREDITS) for this project's art,
effects and music.

## Included source / assets

- The fallback `unscii-8-subset.hex` is an unchanged subset of Viznut's
  public-domain unscii-8, not the Unifont-derived GPL variants. See
  [the font provenance](crates/u2-assets/fonts/README.md).
- The original-mode 8×8 fallback [`FONT8X8`](crates/u2-assets/src/font8x8.rs)
  is the public-domain `font8x8_basic.h` set (Daniel Hepper, after
  Marcel Sondaar). The IBM BIOS / VGA ROM font is not in this
  repository; a user may load their own dump at run time.
- Enhanced tiles, dungeon textures and synthesized sound effects in
  `assets/enhanced` are CC BY-SA 4.0 ("ultima1-engine and ultima2-engine
  enhanced pack contributors"). Some tiles and effects are reused from
  the ultima1-engine pack; others were generated for this engine. See
  [assets/enhanced/LICENSE](assets/enhanced/LICENSE) and
  [assets/enhanced/CREDITS](assets/enhanced/CREDITS).
- Sixteen original music scores in `crates/u2-assets/src/music.rs` are
  CC BY-SA 4.0, "ultima2-engine contributors". The chiptune
  synthesizer ported from ultima1-engine remains GPL-3.0-or-later.
- The AppImage icon (`packaging/ultima2-engine.png`) is original
  project art, CC BY-SA 4.0.

## Desktop build dependencies

Cargo.lock fixes the Rust dependency versions. Their sources and full
licenses are available from their crates.io packages; dependencies are
not all under this project's GPL license.

| Component | Declared license |
| --- | --- |
| rust-sdl2 0.37 / sdl2-sys bindings | MIT; sdl2-sys also includes SDL under zlib |
| SDL2 library | zlib |
| png 0.17, libc, bitflags, cfg-if, crc32fast, fdeflate, flate2, lazy_static | MIT or Apache-2.0 |
| adler2 | 0BSD or MIT or Apache-2.0 |
| miniz_oxide | MIT or zlib or Apache-2.0 |
| simd-adler32, version-compare | MIT |
| zlib-rs | zlib |
| cc, cmake, find-msvc-tools, shlex (build-time) | MIT or Apache-2.0 / MIT / MIT or Apache-2.0 / MIT or Apache-2.0 |

Upstreams: [rust-sdl2](https://github.com/Rust-SDL2/rust-sdl2),
[SDL](https://github.com/libsdl-org/SDL), and the crates.io pages for
the packages above.
