#![forbid(unsafe_code)]
use rs_geojson::GeoJson;
use std::{hint::black_box, time::Instant};
fn measure(label: &str, bytes: usize, mut f: impl FnMut()) {
    f();
    let mut times = [0.; 9];
    for t in &mut times {
        let start = Instant::now();
        for _ in 0..12 {
            f()
        }
        *t = start.elapsed().as_secs_f64() / 12.;
    }
    times.sort_by(f64::total_cmp);
    println!(
        "{label}: {:.1} us, {:.1} MiB/s decoded",
        times[4] * 1e6,
        bytes as f64 / times[4] / 1048576.
    );
}
fn main() {
    for n in [1, 1024] {
        let features=(0..n).map(|i|{
            let x=i%32;
            let y=i/32;
            let (east,north)=(x+1,y+1);
            format!(r#"{{"type":"Feature","id":"A{i}","properties":{{"name":"cell {i}"}},"geometry":{{"type":"Polygon","coordinates":[[[{x},{y}],[{east},{y}],[{east},{north}],[{x},{north}],[{x},{y}]]]}}}}"#)
        }).collect::<Vec<_>>();
        let text = format!(
            r#"{{"type":"FeatureCollection","features":[{}]}}"#,
            features.join(",")
        );
        let input = text.as_bytes();
        let size = input.len();
        println!("{n} features, {size} bytes");
        measure("rs-json syntax only", size, || {
            black_box(rs_json::parse_bytes(black_box(input)).unwrap());
        });
        measure("typed GeoJSON", size, || {
            black_box(GeoJson::from_reader(black_box(input)).unwrap());
        });
        #[cfg(feature = "lz4")]
        {
            let doc = GeoJson::from_slice(input).unwrap();
            let mut frame = vec![];
            doc.write_lz4(&mut frame).unwrap();
            assert_eq!(GeoJson::from_slice(&frame).unwrap().as_bytes(), input);
            println!("LZ4 frame {} bytes", frame.len());
            measure("LZ4 read and validate", size, || {
                black_box(GeoJson::from_slice(black_box(&frame)).unwrap());
            });
            measure("LZ4 write", size, || {
                let mut out = vec![];
                doc.write_lz4(&mut out).unwrap();
                black_box(out);
            });
        }
    }
}
