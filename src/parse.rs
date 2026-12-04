use crate::{Error, Feature, Geometry, Id, Object, Polygon, Position, Value};
use Error::Invalid;
use rs_json::{Document, ErrorKind, ValueKind};
use std::{borrow::Cow, collections::HashSet};
type Result<T> = std::result::Result<T, Error>;

pub(super) fn json(bytes: &[u8]) -> Result<Document<'_>> {
    let limits = rs_json::Limits {
        max_depth: 64,
        ..Default::default()
    };
    rs_json::parse_bytes_with_limits(bytes, limits).map_err(|e| match e.kind {
        ErrorKind::SizeLimit | ErrorKind::DepthLimit => Error::Limit,
        _ => Error::Json,
    })
}
fn unique(value: Value<'_, '_>) -> Result<()> {
    if let Some(entries) = value.entries() {
        let mut keys = HashSet::new();
        for (key, child) in entries {
            if !keys.insert(key.as_str()) {
                return Err(Invalid("duplicate JSON member"));
            }
            unique(child)?;
        }
    } else if let Some(values) = value.elements() {
        for child in values {
            unique(child)?;
        }
    }
    Ok(())
}
fn field<'d, 'a>(v: Value<'d, 'a>, key: &str) -> Result<Value<'d, 'a>> {
    v.get(key).ok_or(Invalid("missing required GeoJSON member"))
}
fn number(v: Value<'_, '_>) -> Result<f64> {
    v.as_f64()
        .filter(|n| n.is_finite())
        .ok_or(Invalid("expected a finite ordinate"))
}
fn tuple(v: Value<'_, '_>, max: usize) -> Result<Vec<f64>> {
    let values = v
        .elements()
        .ok_or(Invalid("expected an array of ordinates"))?;
    values.take(max + 1).map(number).collect()
}
fn position(v: Value<'_, '_>, dimensions: &mut usize) -> Result<Position> {
    let p = tuple(v, 3)?;
    if !(2..=3).contains(&p.len())
        || !(-180.0..=180.0).contains(&p[0])
        || !(-90.0..=90.0).contains(&p[1])
    {
        return Err(Invalid(
            "expected longitude, latitude and optional altitude",
        ));
    }
    *dimensions = (*dimensions).max(p.len());
    Ok(Position {
        longitude: p[0],
        latitude: p[1],
        altitude: p.get(2).copied(),
    })
}
// Zero means the object contains no positions. Collections propagate the
// largest observed dimension, including through children without a bbox.
fn bbox(v: Value<'_, '_>, dimensions: usize) -> Result<()> {
    let Some(bounds) = v.get("bbox") else {
        return Ok(());
    };
    let b = tuple(bounds, 6)?;
    if !matches!(b.len(), 4 | 6) {
        return Err(Invalid("expected a four or six ordinate bbox"));
    }
    let n = b.len() / 2;
    if dimensions != 0 && dimensions != n {
        return Err(Invalid("bbox dimensions must match positions"));
    }
    // West may exceed east when the box crosses the antimeridian.
    if ![b[0], b[n]].iter().all(|x| (-180.0..=180.0).contains(x))
        || !(-90.0..=b[n + 1]).contains(&b[1])
        || b[n + 1] > 90.
        || (n == 3 && b[2] > b[5])
    {
        return Err(Invalid("invalid bbox bounds"));
    }
    Ok(())
}
fn kind<'a>(v: Value<'_, 'a>, allowed: &[&str]) -> Result<Cow<'a, str>> {
    for key in [
        "coordinates",
        "geometries",
        "features",
        "geometry",
        "properties",
    ] {
        if !allowed.contains(&key) && v.get(key).is_some() {
            return Err(Invalid("unexpected GeoJSON member"));
        }
    }
    field(v, "type")?
        .as_str()
        .ok_or(Invalid("expected a GeoJSON type string"))
}
fn array<'d, 'a, T>(
    v: Value<'d, 'a>,
    min: usize,
    parse: impl FnMut(Value<'d, 'a>) -> Result<T>,
) -> Result<Vec<T>> {
    let items = v
        .elements()
        .ok_or(Invalid("expected an array"))?
        .map(parse)
        .collect::<Result<Vec<_>>>()?;
    if items.len() < min {
        return Err(Invalid("too few geometry elements"));
    }
    Ok(items)
}
fn line(v: Value<'_, '_>, dimensions: &mut usize) -> Result<Vec<Position>> {
    array(v, 2, |p| position(p, dimensions))
}
fn ring(v: Value<'_, '_>, dimensions: &mut usize) -> Result<Vec<Position>> {
    let points = array(v, 4, |p| position(p, dimensions))?;
    if points.first() != points.last() {
        return Err(Invalid("polygon ring must be closed"));
    }
    Ok(points)
}
fn polygon(v: Value<'_, '_>, dimensions: &mut usize) -> Result<Polygon> {
    array(v, 1, |r| ring(r, dimensions))
}
fn geometry(v: Value<'_, '_>, parent: &mut usize) -> Result<Geometry> {
    let mut dimensions = 0;
    let g = if field(v, "type")?.as_str().as_deref() == Some("GeometryCollection") {
        kind(v, &["geometries"])?;
        Geometry::GeometryCollection(array(field(v, "geometries")?, 0, |child| {
            geometry(child, &mut dimensions)
        })?)
    } else {
        let name = kind(v, &["coordinates"])?;
        let c = field(v, "coordinates")?;
        match name.as_ref() {
            "Point" => Geometry::Point(position(c, &mut dimensions)?),
            "MultiPoint" => Geometry::MultiPoint(array(c, 1, |p| position(p, &mut dimensions))?),
            "LineString" => Geometry::LineString(line(c, &mut dimensions)?),
            "MultiLineString" => {
                Geometry::MultiLineString(array(c, 1, |p| line(p, &mut dimensions))?)
            }
            "Polygon" => Geometry::Polygon(polygon(c, &mut dimensions)?),
            "MultiPolygon" => Geometry::MultiPolygon(array(c, 1, |p| polygon(p, &mut dimensions))?),
            _ => return Err(Invalid("unsupported geometry type")),
        }
    };
    bbox(v, dimensions)?;
    *parent = (*parent).max(dimensions);
    Ok(g)
}
fn feature(v: Value<'_, '_>, parent: &mut usize) -> Result<Feature> {
    if kind(v, &["geometry", "properties"])? != "Feature" {
        return Err(Invalid("expected a Feature"));
    }
    let id = match v.get("id") {
        None => None,
        Some(x) if x.kind() == ValueKind::Number => Some(Id::Number(x.raw().to_owned())),
        Some(x) => Some(Id::String(
            x.as_str()
                .ok_or(Invalid("invalid feature ID"))?
                .into_owned(),
        )),
    };
    let properties = field(v, "properties")?;
    let properties = match properties.kind() {
        ValueKind::Null => None,
        ValueKind::Object => Some(properties.raw().to_owned()),
        _ => return Err(Invalid("expected properties object or null")),
    };
    let g = field(v, "geometry")?;
    let mut dimensions = 0;
    let geometry = if g.is_null() {
        None
    } else {
        Some(geometry(g, &mut dimensions)?)
    };
    bbox(v, dimensions)?;
    *parent = (*parent).max(dimensions);
    Ok(Feature {
        id,
        geometry,
        properties,
    })
}
pub(super) fn object(v: Value<'_, '_>) -> Result<Object> {
    unique(v)?;
    let mut dimensions = 0;
    match field(v, "type")?.as_str().as_deref() {
        Some("FeatureCollection") => {
            kind(v, &["features"])?;
            let features = array(field(v, "features")?, 0, |child| {
                feature(child, &mut dimensions)
            })?;
            bbox(v, dimensions)?;
            Ok(Object::FeatureCollection(features))
        }
        Some("Feature") => Ok(Object::Feature(feature(v, &mut dimensions)?)),
        _ => Ok(Object::Geometry(geometry(v, &mut dimensions)?)),
    }
}
