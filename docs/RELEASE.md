## rs-geojson 0.1.1

- Read complete LZ4 frames even when an empty data block precedes more JSON, trailing whitespace or the checksum. Preserve the original bytes and validate the entire document.
- Check bounding-box dimensions against positions in geometries, features and nested collections. A box needs six ordinates when any position includes altitude. Empty collections and null geometries contribute no dimensions.
- Test byte preservation against 32 independent liblz4 fixtures and exercise empty blocks in the round-trip fuzz target.

Documents with mismatched bounding-box dimensions now return an error. The public API and default features are unchanged. Rust 1.100 is required.

[Crate](https://crates.io/crates/rs-geojson/0.1.1) · [API](https://docs.rs/rs-geojson/0.1.1/rs_geojson/) · [Changes](https://github.com/codixor/rs-geojson/compare/v0.1.0...v0.1.1)
