#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(feature = "lz4")]
mod frame;
mod parse;

pub use rs_json::{Document, Value};
use std::{
    fmt,
    fs::File,
    io::{self, Read, Write},
    path::Path,
};

/// Maximum plain or decompressed document size. Parsing is buffered in memory.
pub const MAX_BYTES: usize = 16 << 20;
const MAX_WIRE: usize = MAX_BYTES + (1 << 20);
const MAGIC: [u8; 4] = [4, 34, 77, 24];

/// Geographic position in longitude, latitude order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    /// Decimal degrees in [-180, 180].
    pub longitude: f64,
    /// Decimal degrees in [-90, 90].
    pub latitude: f64,
    /// Optional third ordinate.
    pub altitude: Option<f64>,
}
/// Exterior ring followed by zero or more interior rings.
pub type Polygon = Vec<Vec<Position>>;
/// Supported GeoJSON geometry types.
#[derive(Debug, Clone, PartialEq)]
pub enum Geometry {
    /// One position.
    Point(Position),
    /// A set of positions.
    MultiPoint(Vec<Position>),
    /// A connected line.
    LineString(Vec<Position>),
    /// Several connected lines.
    MultiLineString(Vec<Vec<Position>>),
    /// A surface with optional holes.
    Polygon(Polygon),
    /// Several surfaces.
    MultiPolygon(Vec<Polygon>),
    /// Nested geometry, including the empty collection.
    GeometryCollection(Vec<Geometry>),
}
/// Feature identifiers preserve number spelling, including large integers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Id {
    /// Decoded JSON string.
    String(String),
    /// Original JSON number token.
    Number(String),
}
impl Id {
    /// Text suitable for application-specific identifier validation.
    pub fn as_str(&self) -> &str {
        match self {
            Self::String(s) | Self::Number(s) => s,
        }
    }
}
/// A feature may have a null geometry and null properties.
#[derive(Debug, Clone, PartialEq)]
pub struct Feature {
    /// Optional string or numeric feature identifier.
    pub id: Option<Id>,
    /// Geometry, or None for explicit null.
    pub geometry: Option<Geometry>,
    properties: Option<String>,
}
impl Feature {
    /// Original properties object, or None for explicit null.
    pub fn properties_json(&self) -> Option<&str> {
        self.properties.as_deref()
    }
    /// Inspect arbitrary properties through rs-json's borrowed document.
    pub fn properties(&self) -> Result<Option<Document<'_>>, Error> {
        self.properties_json()
            .map(|s| parse::json(s.as_bytes()))
            .transpose()
    }
}
/// Top-level GeoJSON value.
#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    /// A standalone geometry.
    Geometry(Geometry),
    /// One feature.
    Feature(Feature),
    /// Features in input order.
    FeatureCollection(Vec<Feature>),
}
/// Errors describe the failed check without copying document values.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// An input or output operation failed.
    Io(io::Error),
    /// Invalid JSON syntax or UTF-8.
    Json,
    /// A member, geometry or coordinate failed structural validation.
    Invalid(&'static str),
    /// The document, token or nesting budget was exceeded.
    Limit,
    /// Incomplete, unsupported or corrupt LZ4 frame.
    Compression,
    /// Rebuild with the lz4 feature to read a compressed source.
    Lz4Disabled,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Io(_) => "GeoJSON I/O failed",
            Self::Json => "invalid JSON",
            Self::Invalid(reason) => reason,
            Self::Limit => "GeoJSON size or depth limit exceeded",
            Self::Compression => "invalid or incomplete LZ4 frame",
            Self::Lz4Disabled => "enable the lz4 feature for compressed GeoJSON",
        })
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Self::Io(e) = self {
            Some(e)
        } else {
            None
        }
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

fn bounded(reader: impl Read, limit: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(Error::Limit);
    }
    Ok(bytes)
}

/// Immutable, validated document. Its original JSON preserves whitespace,
/// foreign members, numeric spellings, bounding boxes and property order.
pub struct GeoJson {
    bytes: Vec<u8>,
    root: Object,
}
impl GeoJson {
    /// Read a local file. Compression is identified by the standard frame magic.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        Self::from_reader(File::open(path)?)
    }
    /// Read one bounded document, including readers that return short chunks.
    pub fn from_reader(reader: impl Read) -> Result<Self, Error> {
        Self::decode(bounded(reader, MAX_WIRE)?)
    }
    /// Parse a plain JSON document or, with the lz4 feature, one standard frame.
    pub fn from_slice(input: &[u8]) -> Result<Self, Error> {
        if input.len() > MAX_WIRE {
            return Err(Error::Limit);
        }
        Self::decode(input.to_vec())
    }
    fn decode(input: Vec<u8>) -> Result<Self, Error> {
        let bytes = if input.starts_with(&MAGIC) {
            #[cfg(feature = "lz4")]
            {
                frame::decode(&input)?
            }
            #[cfg(not(feature = "lz4"))]
            {
                return Err(Error::Lz4Disabled);
            }
        } else {
            input
        };
        if bytes.len() > MAX_BYTES {
            return Err(Error::Limit);
        }
        let root = parse::object(parse::json(&bytes)?.root())?;
        Ok(Self { bytes, root })
    }
    /// Typed root of the document.
    pub fn root(&self) -> &Object {
        &self.root
    }
    /// Original uncompressed JSON bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
    /// Reparse the original bytes for arbitrary JSON access, including foreign members.
    pub fn document(&self) -> Result<Document<'_>, Error> {
        parse::json(&self.bytes)
    }
    /// Write the original JSON without reformatting or numeric conversion.
    pub fn write_to(&self, mut out: impl Write) -> Result<(), Error> {
        Ok(out.write_all(&self.bytes)?)
    }
    /// Write one standard LZ4 frame with content length and checksum.
    #[cfg(feature = "lz4")]
    pub fn write_lz4(&self, out: impl Write) -> Result<(), Error> {
        frame::encode(&self.bytes, out)
    }
}
