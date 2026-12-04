#![no_main]
#![forbid(unsafe_code)]
use libfuzzer_sys::fuzz_target;
use rs_geojson::GeoJson;
fuzz_target!(|data: &[u8]| {
    if let Ok(doc) = GeoJson::from_slice(data) {
        let mut frame = Vec::new();
        doc.write_lz4(&mut frame).unwrap();
        let again = GeoJson::from_slice(&frame).unwrap();
        assert_eq!(doc.as_bytes(), again.as_bytes());
        assert_eq!(doc.root(), again.root());
    }
});
