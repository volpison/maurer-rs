# Maurer (Rust)

A small BIM (building information modelling) program, being rewritten in Rust. The working program is the Python one, [Maurer](https://github.com/volpison/maurer).

**Not ready for daily use.** A trial viewer opens a `.maurer` project and shows it in 3D. It belongs to a short [spike](docs/technical/spike-plan.md) that chooses how the interface is built.

## For developers

You need [Rust](https://rustup.rs/) 1.95 or newer.

```
cargo test --workspace
cargo run --release -p eframe-spike -- samples/house.maurer
```

- [Documentation](docs/index.md)
- [Roadmap](ROADMAP.md)
- [Conventions](CONVENTIONS.md)

MIT licence: see [LICENSE](LICENSE).
