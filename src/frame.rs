use crate::{Error, MAX_BYTES, bounded};
use lz4_flex::frame::{FrameDecoder, FrameEncoder, FrameInfo};
use std::io::Write;

// FrameDecoder may treat EOF between blocks as a clean read. Require exactly
// one complete frame, including its end marker and any declared checksum.
fn take<'a>(s: &mut &'a [u8], n: usize) -> Result<&'a [u8], Error> {
    let (head, tail) = s.split_at_checked(n).ok_or(Error::Compression)?;
    *s = tail;
    Ok(head)
}
fn layout(mut s: &[u8]) -> Result<(), Error> {
    let flags = take(&mut s, 6)?[4];
    if flags & 8 != 0 {
        let len = u64::from_le_bytes(
            take(&mut s, 8)?
                .try_into()
                .map_err(|_| Error::Compression)?,
        );
        if len > MAX_BYTES as u64 {
            return Err(Error::Limit);
        }
    }
    if flags & 1 != 0 {
        return Err(Error::Compression);
    }
    take(&mut s, 1)?;
    loop {
        let n = u32::from_le_bytes(
            take(&mut s, 4)?
                .try_into()
                .map_err(|_| Error::Compression)?,
        );
        if n == 0 {
            break;
        }
        take(&mut s, (n & 0x7fff_ffff) as usize)?;
        if flags & 16 != 0 {
            take(&mut s, 4)?;
        }
    }
    if flags & 4 != 0 {
        take(&mut s, 4)?;
    }
    if !s.is_empty() {
        return Err(Error::Compression);
    }
    Ok(())
}
pub(super) fn decode(input: &[u8]) -> Result<Vec<u8>, Error> {
    layout(input)?;
    bounded(FrameDecoder::new(input), MAX_BYTES).map_err(|e| match e {
        Error::Io(_) => Error::Compression,
        other => other,
    })
}
pub(super) fn encode(bytes: &[u8], out: impl Write) -> Result<(), Error> {
    let info = FrameInfo::new()
        .content_size(Some(bytes.len() as u64))
        .content_checksum(true);
    let mut writer = FrameEncoder::with_frame_info(info, out);
    writer.write_all(bytes)?;
    writer.finish().map_err(|e| Error::Io(e.into()))?;
    Ok(())
}
