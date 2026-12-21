# Path Tracer

A basic path tracer written in Rust.

![Rendered output](output/out.png)

## Description

This is a little path tracer. It generates an image pixel by pixel and writes it out as a PNG.

## Build instructions

With [Rust](https://www.rust-lang.org/tools/install) installed:

```sh
cargo build
cargo run
```

The rendered image is written to `output/out.png`.

On NixOS, `nix develop` provides a developer shell.

## License

MIT. See [LICENSE.md](LICENSE.md).
