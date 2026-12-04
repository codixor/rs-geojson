# Reader benchmarks

Run `cargo bench --locked --all-features --bench read`. The harness generates distinct square polygons with a feature ID and a name. It warms up each operation and reports the median of nine samples of twelve iterations. All operations use memory buffers. Typed reads include validation, allocation and retaining the original bytes. Frame writes start with a parsed document.

Windows x64, Rust 1.100, one logical CPU, 4 December 2026.

| Operation | One feature | 1,024 features |
|---|---:|---:|
| Plain JSON size | 179 B | 152,445 B |
| LZ4 frame size | 178 B | 29,468 B |
| rs-json syntax parsing | 1.7 µs | 1,189.8 µs |
| Typed GeoJSON read | 5.5 µs | 4,699.2 µs |
| LZ4 read and GeoJSON validation | 9.8 µs | 6,012.3 µs |
| LZ4 write | 16.3 µs | 250.0 µs |

Repeated field names and regular geometry compress well. Real borders, properties and device speeds vary. These timings exclude disk access and spatial lookup.
