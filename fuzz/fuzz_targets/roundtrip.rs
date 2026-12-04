#![no_main]
#![forbid(unsafe_code)]
use libfuzzer_sys::fuzz_target;
use rs_geojson::GeoJson;
fuzz_target!(|data: &[u8]| {
    if let Ok(doc) = GeoJson::from_slice(data) {
        // Independent stored blocks with an empty block at a varying split.
        // Compare to the original bytes, including all trailing whitespace.
        let bytes = doc.as_bytes();
        let split = data.len().wrapping_mul(31).wrapping_add(data[0] as usize) % (bytes.len() + 1);
        let mut stored = vec![4, 34, 77, 24, 0x60, 0x40, 0x82];
        for part in [&bytes[..split], &[][..], &bytes[split..]] {
            stored.extend((0x8000_0000u32 | part.len() as u32).to_le_bytes());
            stored.extend(part);
        }
        stored.extend([0; 4]);
        if bytes.len() <= 65536 {
            assert_eq!(GeoJson::from_slice(&stored).unwrap().as_bytes(), bytes);
        }
        let mut frame = Vec::new();
        doc.write_lz4(&mut frame).unwrap();
        let again = GeoJson::from_slice(&frame).unwrap();
        assert_eq!(doc.as_bytes(), again.as_bytes());
        assert_eq!(doc.root(), again.root());
    }
});
