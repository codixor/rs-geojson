#![forbid(unsafe_code)]
use std::fs;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    for target in ["reader", "roundtrip"] {
        let dir = format!("corpus/{target}");
        fs::create_dir_all(&dir)?;
        for (i,json) in [
 r#"{"type":"Point","coordinates":[55,25]}"#,
 r#"{"type":"Feature","properties":{"name":"example"},"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]]]}}"#,
 r#"{"type":"FeatureCollection","features":[]}"#,
 r#"{"type":"GeometryCollection","geometries":[]}"#
 ].iter().enumerate(){
 fs::write(format!("{dir}/plain{i}"),json)?;
 let doc=rs_geojson::GeoJson::from_slice(json.as_bytes())?;
 doc.write_lz4(fs::File::create(format!("{dir}/frame{i}"))?)?;
 }
    }
    Ok(())
}
