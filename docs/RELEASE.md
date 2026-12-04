## rs-geojson 0.1.0

Read all seven GeoJSON geometry types, features and feature collections using rs-json 0.6. Inspect typed coordinates and feature properties while preserving the original document for lossless output.

Enable `lz4` to read and write standard LZ4 frames. Plain JSON is the default. The reader buffers up to 16 MiB of decoded JSON and validates structure. Polygon topology and geographic lookup belong to downstream tools.

Rust 1.100 is required. The crate forbids first-party unsafe code.
