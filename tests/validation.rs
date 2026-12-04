#![forbid(unsafe_code)]
use rs_geojson::GeoJson;

#[test]
fn bounding_boxes_follow_positions_through_every_container() {
    let flat = r#"{"type":"Point","coordinates":[179,1]}"#;
    let high = r#"{"type":"Point","coordinates":[179,1,5]}"#;
    let empty = r#"{"type":"Feature","properties":null,"geometry":null}"#;
    for (point, valid, invalid) in [
        (flat, "[170,0,-170,2]", "[170,0,0,-170,2,6]"),
        (high, "[170,0,0,-170,2,6]", "[170,0,-170,2]"),
    ] {
        let collection =
            format!(r#"{{"type":"GeometryCollection","geometries":[{flat},{point}]}}"#);
        let feature = format!(r#"{{"type":"Feature","geometry":{collection},"properties":null}}"#);
        let features = format!(r#"{{"type":"FeatureCollection","features":[{empty},{feature}]}}"#);
        for obj in [point, &collection, &feature, &features] {
            for (bbox, ok) in [(valid, true), (invalid, false)] {
                let doc = format!(r#"{{"bbox":{bbox},{}"#, &obj[1..]);
                assert_eq!(GeoJson::from_slice(doc.as_bytes()).is_ok(), ok, "{doc}");
            }
        }
        let doc = format!(r#"{{"bbox":{valid},{}"#, &empty[1..]);
        GeoJson::from_slice(doc.as_bytes()).unwrap();
    }
    // A correct parent cannot hide a mismatched child.
    let nested=br#"{"type":"GeometryCollection","bbox":[0,0,0,2,2,9],"geometries":[{"type":"MultiPoint","coordinates":[[0,0],[2,2,9]],"bbox":[0,0,2,2]}]}"#;
    assert!(GeoJson::from_slice(nested).is_err());
}

#[cfg(feature = "lz4")]
#[test]
fn liblz4_reference_frames_are_byte_exact() {
    let expected = format!(
        "{{\"type\":\"Point\",\"coordinates\":[55,25],\"note\":\"{}\"}}\n",
        "polygon ".repeat(25000)
    );
    let mut cases = &include_bytes!("reference.frames")[..];
    for _ in 0..32 {
        let n = u32::from_le_bytes(cases[..4].try_into().unwrap()) as usize;
        let (frame, rest) = cases[4..].split_at(n);
        cases = rest;
        assert_eq!(
            GeoJson::from_slice(frame).unwrap().as_bytes(),
            expected.as_bytes()
        );
    }
    assert!(cases.is_empty());
}

#[cfg(feature = "lz4")]
#[test]
fn empty_blocks_do_not_hide_a_suffix_or_a_bad_checksum() {
    let point = br#"{"type":"Point","coordinates":[55,25]}"#;
    let mut frame = vec![4, 34, 77, 24, 0x60, 0x40, 0x82];
    for block in [&point[..], b"", b"\n"] {
        frame.extend((0x80000000u32 | block.len() as u32).to_le_bytes());
        frame.extend(block);
    }
    frame.extend([0; 4]);
    assert_eq!(
        GeoJson::from_slice(&frame).unwrap().as_bytes(),
        [&point[..], b"\n"].concat()
    );
    let last = frame.len() - 5;
    frame[last] = b'x';
    assert!(GeoJson::from_slice(&frame).is_err());
    let mut checked = vec![];
    GeoJson::from_slice(point)
        .unwrap()
        .write_lz4(&mut checked)
        .unwrap();
    let end = checked.len() - 8;
    checked.splice(end..end, [0, 0, 0, 128]);
    let last = checked.len() - 1;
    checked[last] ^= 1;
    assert!(GeoJson::from_slice(&checked).is_err());
}
