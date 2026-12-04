#![forbid(unsafe_code)]
use rs_geojson::{Error, GeoJson, Geometry, Id, MAX_BYTES, Object};
use std::io::{self, Read};
const SAMPLE: &[u8] = br#" {
 "type":"FeatureCollection","bbox":[170,-10,0,-170,20,30],"foreign":true,
 "features":[{"type":"Feature","id":900719925474099312345,
 "properties":{"name":"A\u0020B","extra":{"a":[1,2]}},
 "geometry":{"type":"Point","coordinates":[179,-1,20]}},
 {"type":"Feature","id":"\u0041E","geometry":null,"properties":null}]
} "#;

struct Chunks<'a>(&'a [u8], usize);
impl Read for Chunks<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(self.1);
        self.0.read(&mut buf[..n])
    }
}
#[test]
fn features_preserve_numbers_properties_and_bytes() {
    for n in [1, 7, 64, 8192] {
        let doc = GeoJson::from_reader(Chunks(SAMPLE, n)).unwrap();
        let Object::FeatureCollection(features) = doc.root() else {
            panic!()
        };
        assert_eq!(
            features[0].id,
            Some(Id::Number("900719925474099312345".into()))
        );
        assert_eq!(features[1].id, Some(Id::String("AE".into())));
        assert!(features[1].geometry.is_none() && features[1].properties_json().is_none());
        let props = features[0].properties().unwrap().unwrap();
        assert_eq!(props.root().get("name").unwrap().as_str().unwrap(), "A B");
        let Some(Geometry::Point(p)) = features[0].geometry else {
            panic!()
        };
        assert_eq!(
            (p.longitude, p.latitude, p.altitude),
            (179., -1., Some(20.))
        );
        assert_eq!(
            doc.document()
                .unwrap()
                .root()
                .get("foreign")
                .unwrap()
                .as_bool(),
            Some(true)
        );
        let mut out = vec![];
        doc.write_to(&mut out).unwrap();
        assert_eq!(out, SAMPLE);
    }
}
#[test]
fn all_geometry_kinds_and_holes() {
    let input = br#"{"type":"GeometryCollection","geometries":[
 {"type":"Point","coordinates":[180,-90]},
 {"type":"MultiPoint","coordinates":[[0,1],[2,3]]},
 {"type":"LineString","coordinates":[[0,1],[2,3]]},
 {"type":"MultiLineString","coordinates":[[[0,1],[2,3]]]},
 {"type":"Polygon","coordinates":[[[0,0],[4,0],[4,4],[0,4],[0,0]],[[1,1],[1,2],[2,1],[1,1]]]},
 {"type":"MultiPolygon","coordinates":[[[[0,0],[1,0],[1,1],[0,0]]]]},
 {"type":"GeometryCollection","geometries":[]}
 ]}"#;
    let doc = GeoJson::from_slice(input).unwrap();
    let Object::Geometry(Geometry::GeometryCollection(g)) = doc.root() else {
        panic!()
    };
    assert_eq!(g.len(), 7);
    assert!(matches!(&g[4],Geometry::Polygon(r) if r.len()==2));
    assert!(matches!(&g[5],Geometry::MultiPolygon(p) if p.len()==1));
}
#[test]
fn reject_bad_shapes_without_echoing_input() {
    for bad in [
        r#"{"type":"Point","coordinates":[181,1]}"#,
        r#"{"type":"Point","coordinates":[1,91]}"#,
        r#"{"type":"Point","coordinates":[0,0,1e999]}"#,
        r#"{"type":"Point","coordinates":[1,2,3,4]}"#,
        r#"{"type":"LineString","coordinates":[[0,0]]}"#,
        r#"{"type":"Polygon","coordinates":[[[0,0],[1,0],[0,1],[2,2]]]}"#,
        r#"{"type":"Polygon","coordinates":[[[0,0],[1,0],[0,0]]]}"#,
        r#"{"type":"Feature","properties":null}"#,
        r#"{"type":"Feature","geometry":null,"properties":[]}"#,
        r#"{"type":"FeatureCollection","features":[{"type":"Point","coordinates":[1,2]}]}"#,
        r#"{"type":"Feature","geometry":null,"properties":{"private-value":1,"private-\u0076alue":2}}"#,
        r#"{"type":"Point","coordinates":[1,2],"bbox":[0,9,10,1]}"#,
        r#"{"type":"Point","coordinates":[1,2],"features":[]}"#,
        r#"{"type":"private-value"}"#,
        r#"{"type":"Point","coordinates":[1,2]} {}"#,
        "",
    ] {
        let err = GeoJson::from_slice(bad.as_bytes()).err().expect(bad);
        assert!(!format!("{err} {err:?}").contains("private-value"));
    }
}
#[test]
fn limits_and_io() {
    let deep = format!("{}0{}", "[".repeat(65), "]".repeat(65));
    assert!(matches!(
        GeoJson::from_slice(deep.as_bytes()),
        Err(Error::Limit)
    ));
    assert!(matches!(
        GeoJson::from_reader(io::repeat(0).take(MAX_BYTES as u64 + 1)),
        Err(Error::Limit)
    ));
    assert!(matches!(GeoJson::from_slice(&[255]), Err(Error::Json)));
}
#[cfg(not(feature = "lz4"))]
#[test]
fn explicit_disabled_error() {
    assert!(matches!(
        GeoJson::from_slice(&[4, 34, 77, 24]),
        Err(Error::Lz4Disabled)
    ))
}
#[cfg(feature = "lz4")]
#[test]
fn standard_frame_round_trip_and_integrity() {
    use lz4_flex::frame::{FrameDecoder, FrameEncoder};
    use std::io::Write;
    let doc = GeoJson::from_slice(SAMPLE).unwrap();
    let mut frame = vec![];
    doc.write_lz4(&mut frame).unwrap();
    let mut plain = vec![];
    FrameDecoder::new(&frame[..])
        .read_to_end(&mut plain)
        .unwrap();
    assert_eq!(plain, SAMPLE);
    assert_eq!(
        GeoJson::from_reader(Chunks(&frame, 1)).unwrap().as_bytes(),
        SAMPLE
    );
    for end in 0..frame.len() {
        assert!(GeoJson::from_slice(&frame[..end]).is_err())
    }
    let mut trailing = frame.clone();
    trailing.extend(&frame);
    assert!(matches!(
        GeoJson::from_slice(&trailing),
        Err(Error::Compression)
    ));
    *frame.last_mut().unwrap() ^= 1;
    assert!(matches!(
        GeoJson::from_slice(&frame),
        Err(Error::Compression)
    ));
    let mut enc = FrameEncoder::new(vec![]);
    enc.write_all(SAMPLE).unwrap();
    let encoded = enc.finish().unwrap();
    assert_eq!(GeoJson::from_slice(&encoded).unwrap().as_bytes(), SAMPLE);
    assert!(GeoJson::from_slice(&encoded[..encoded.len() - 4]).is_err());
}
