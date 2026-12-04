# rs-geojson

Read GeoJSON with [rs-json](https://crates.io/crates/rs-json), inspect typed geometry, and write the original JSON unchanged. Enable `lz4` for standard compressed frames. The crate requires Rust 1.100 and forbids unsafe code in first-party targets.

[Crate](https://crates.io/crates/rs-geojson) · [API](https://docs.rs/rs-geojson) · [Benchmarks](https://github.com/codixor/rs-geojson/blob/main/docs/BENCH.md)

```toml
[dependencies]
rs-geojson = "0.1.1"
# For .geojson.lz4 input and output, use the following instead.
# rs-geojson = { version = "0.1.1", features = ["lz4"] }
```

## Read a feature

```rust
use rs_geojson::{GeoJson, Geometry, Object};

let data = br#"{"type":"Feature","properties":{"code":"AE"},
                "geometry":{"type":"Point","coordinates":[55.27,25.20]}}"#;
let doc = GeoJson::from_slice(data)?;
if let Object::Feature(feature) = doc.root() {
    if let Some(Geometry::Point(p)) = &feature.geometry {
        assert_eq!((p.longitude, p.latitude), (55.27, 25.20));
    }
    let props = feature.properties()?.unwrap();
    assert_eq!(props.root().get("code").unwrap().as_str().unwrap(), "AE");
}
assert_eq!(doc.as_bytes(), data);
# Ok::<(), rs_geojson::Error>(())
```

Use `GeoJson::open(path)` or `GeoJson::from_reader(reader)` for files and streams. Access foreign members and bounding boxes through `doc.document()?`. This reparses the preserved bytes into an rs-json document. Numeric feature IDs keep their original spelling.

## Compression

```rust
# #[cfg(feature = "lz4")]
# {
use rs_geojson::GeoJson;
let input = br#"{"type":"FeatureCollection","features":[]}"#;
let doc = GeoJson::from_slice(input)?;
let mut frame = Vec::new();
doc.write_lz4(&mut frame)?;
let restored = GeoJson::from_slice(&frame)?;
let mut plain = Vec::new();
restored.write_to(&mut plain)?;
assert_eq!(plain, input);
# }
# Ok::<(), rs_geojson::Error>(())
```

The reader detects a single standard LZ4 frame by its magic bytes. The writer includes content length and checksum. Raw blocks, dictionaries, concatenated frames and trailing bytes are unsupported. Empty data blocks are allowed anywhere before the end marker. A compressed GeoJSON document retains attributes and whitespace. An application needing indexed country lookup can convert polygons separately to a [rs-boundaries](https://github.com/codixor/rs-boundaries) pack.

## Validation and limits

The reader implements a strict subset of [RFC 7946](https://www.rfc-editor.org/rfc/rfc7946). It accepts all seven geometry types, nested geometry collections, features and feature collections. Features require geometry and properties, either of which may be null. Empty collections are valid. Other coordinate arrays must contain positions. Positions use WGS84 longitude then latitude, with optional altitude. Both ring orientations are accepted.

A bounding box uses four ordinates for 2D positions and six if any descendant position has altitude. Null geometries and empty collections contribute no dimensions. Either box length is accepted when there are no positions. Coordinates are compared as binary64 values.

Validation checks finite coordinate ranges, line and ring lengths, ring closure, bounding box shape, object structure and duplicate keys. Callers remain responsible for topology, winding, bounding box containment, antimeridian splitting and coordinate provenance. No reprojection is performed. The typed view is read-only. Output reproduces the original document.

Input is buffered. Limits are 17 MiB on the wire, 16 MiB decoded, 1 MiB per JSON token and 64 nested JSON containers. Allow extra memory for the parse tree, typed geometry and original bytes. Split larger datasets before loading.

## Development

```sh
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo deny check
cargo bench --locked --all-features --bench read
```

CI checks Windows, Linux and macOS, cross-compiles the library for Android, iOS and WebAssembly, checks both dependency graphs and exercises the reader and round trips with AddressSanitizer on nightly. Main runs checks. Matching version tags publish after checks pass.

Dual licensed under MIT or Apache-2.0.
