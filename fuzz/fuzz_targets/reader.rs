#![no_main]
#![forbid(unsafe_code)]
use libfuzzer_sys::fuzz_target;
use rs_geojson::GeoJson;
fuzz_target!(|data: &[u8]| {
    if let Ok(doc) = GeoJson::from_slice(data) {
        let again = GeoJson::from_reader(doc.as_bytes()).unwrap();
        assert_eq!(doc.root(), again.root());
        doc.document().unwrap();
    }
});
