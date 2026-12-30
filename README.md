# Maurer (Rust)

A small BIM (building information modelling) program, being rewritten in Rust. The working program is the Python one, [Maurer](https://github.com/volpison/maurer).

**Not ready for daily use.** Two trial viewers open a `.maurer` project and show it in 3D. They belong to a short [spike](docs/technical/spike-plan.md) that chooses how the interface is built.

## For developers

You need [Rust](https://rustup.rs/) 1.95 or newer.

```
cargo test --workspace
cargo run --release -p eframe-spike -- samples/house.maurer
cargo run --release -p winit-spike -- samples/house.maurer
```

- [Documentation](docs/index.md)
- [Roadmap](ROADMAP.md)
- [Conventions](CONVENTIONS.md)

MIT licence: see [LICENSE](LICENSE).
