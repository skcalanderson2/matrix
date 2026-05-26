# Matrix

Matrix is a Rust terminal animation that renders layered falling-code rain inspired by the Matrix visual effect. It uses `crossterm` for terminal control and color output, `rand` for stream variation, and single-width glyphs so the animation stays aligned across terminal sizes.

## Features

- Full-screen terminal animation using the alternate screen buffer
- Layered rain streams with different speeds, density, brightness, and depth
- Mixed ASCII and half-width katakana glyphs
- Automatic redraw after terminal resize events
- Terminal state restoration on normal exit or panic

## Requirements

- Rust toolchain with Cargo
- A terminal that supports ANSI color output

Install Rust from <https://rustup.rs/> if Cargo is not already available.

## Compile

Build a debug binary:

```sh
cargo build
```

Build an optimized release binary:

```sh
cargo build --release
```

The release executable is written to:

```sh
target/release/matrix
```

## Run

Run directly through Cargo:

```sh
cargo run
```

Run the optimized binary after compiling:

```sh
./target/release/matrix
```

Press `q`, `Esc`, or `Ctrl-C` to quit.

## Test

Run the test suite:

```sh
cargo test
```

## Install

Install the binary from this checkout into Cargo's binary directory:

```sh
cargo install --path .
```

By default, Cargo installs binaries to `~/.cargo/bin`. Make sure that directory is in your `PATH`, then run:

```sh
matrix
```

To uninstall:

```sh
cargo uninstall matrix
```
