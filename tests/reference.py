"""Regenerate frames with python-lz4 4.4.5 (liblz4), independently of Rust."""
import itertools
import struct
from pathlib import Path
import lz4.frame as lz

# Four blocks with repeated content to exercise linked dictionaries.
source = b'{"type":"Point","coordinates":[55,25],"note":"' + b"polygon " * 25000 + b'"}\n'
out = bytearray()
for linked, size, block, content in itertools.product([False, True], repeat=4):
    frame = lz.compress(source, block_size=lz.BLOCKSIZE_MAX64KB, block_linked=linked,
                        store_size=size, block_checksum=block, content_checksum=content)
    offset = 7 + 8 * size
    length, = struct.unpack_from("<I", frame, offset)
    mid = offset + 4 + (length & 0x7fffffff) + 4 * block
    end = len(frame) - 4 - 4 * content
    empty = struct.pack("<I", 0x80000000)
    if block:
        empty += struct.pack("<I", 0x02cc5d05)  # XXH32(empty)
    for data in (frame, frame[:offset] + empty * 2 + frame[offset:mid] + empty
                 + frame[mid:end] + empty + frame[end:]):
        assert lz.decompress(data) == source
        out.extend(struct.pack("<I", len(data)))
        out.extend(data)
Path(__file__).with_name("reference.frames").write_bytes(out)
