# Maurer (Rust)

A small BIM (building information modelling) program, being rewritten in Rust. The working program is the Python one, [Maurer](https://github.com/volpison/maurer).

**Not ready for daily use.** A trial viewer opens a `.maurer` project and shows it as a floor plan and in 3D.

## For developers

You need [Rust](https://rustup.rs/) 1.95 or newer.

```
cargo test --workspace
cargo run --release -p maurer -- samples/house.maurer
```

- [Documentation](docs/index.md)
- [Roadmap](ROADMAP.md)
- [Conventions](CONVENTIONS.md)

MIT licence: see [LICENSE](LICENSE).
