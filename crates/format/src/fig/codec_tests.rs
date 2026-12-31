//! Exercise the wire format independently of the layer mapping.

use std::io::{Read, Write};

use flate2::{
    Compression,
    read::DeflateDecoder,
    write::{DeflateEncoder, ZlibEncoder},
};
use nodalia_fig::{
    chunks, decode_canvas, encode_canvas, inflate,
    kiwi::{Schema, encode},
};

#[test]
fn canvas_writes_two_independently_decodable_raw_streams() {
    let schema = encode::schema(&Schema::parse("message Message byte[] data").unwrap());
    // Exercise empty input and a chunk spanning multiple encoder blocks.
    let large = b"RGB".repeat(720000);
    for body in [b"".as_slice(), large.as_slice()] {
        let bytes = encode_canvas(&schema, body).unwrap();
        let parts = chunks(&bytes).unwrap();
        assert_eq!(parts.len(), 2);
        for (packed, raw) in parts.iter().zip([schema.as_slice(), body]) {
            let mut reader = DeflateDecoder::new(*packed);
            let mut decoded = Vec::new();
            reader.read_to_end(&mut decoded).unwrap();
            assert_eq!(reader.total_in(), packed.len() as u64);
            assert!(decoded == raw);
        }
        let (parsed, message) = decode_canvas(&bytes).unwrap();
        assert_eq!(encode::schema(&parsed), schema);
        assert!(message == body);
    }
}

#[test]
fn canvas_refuses_incomplete_extra_or_oversized_deflate_data() {
    let plain = b"layer data".repeat(200);
    let limit = plain.len() as u64;
    let mut raw = DeflateEncoder::new(Vec::new(), Compression::default());
    raw.write_all(&plain).unwrap();
    let mut wrapped = ZlibEncoder::new(Vec::new(), Compression::default());
    wrapped.write_all(&plain).unwrap();
    let mut wrapped = wrapped.finish().unwrap();
    for mut bytes in [raw.finish().unwrap(), wrapped.clone()] {
        assert_eq!(inflate(&bytes, limit).unwrap(), plain);
        assert!(inflate(&bytes, limit - 1).is_err());
        for cut in 0..bytes.len() {
            assert!(inflate(&bytes[..cut], limit).is_err(), "cut {cut}");
        }
        bytes.push(0);
        assert!(inflate(&bytes, limit).is_err());
    }
    *wrapped.last_mut().unwrap() ^= 1;
    assert!(inflate(&wrapped, limit).is_err());
}

#[test]
fn raw_header_ambiguity_and_zstd_limits() {
    // A non-final stored block of one byte with unused alignment bits.
    // 0x7801 also passes the zlib header check.
    let raw = [0x78, 0x01, 0, 0xfe, 0xff, b'x', 3, 0];
    assert_eq!(inflate(&raw, 1).unwrap(), b"x");
    assert!(inflate(&raw, 0).is_err());
    let plain = b"layers and geometry".repeat(80);
    let zstd = ruzstd::encoding::compress_to_vec(plain.as_slice(), ruzstd::encoding::CompressionLevel::Fastest);
    assert_eq!(inflate(&zstd, plain.len() as u64).unwrap(), plain);
    assert!(inflate(&zstd, plain.len() as u64 - 1).is_err());
}

#[test]
fn writer_refuses_a_schema_its_own_reader_cannot_open() {
    let schema = vec![0; nodalia_fig::MAX_SCHEMA as usize + 1];
    assert!(matches!(encode_canvas(&schema, b""), Err(nodalia_fig::Error::TooLarge)));
}

#[test]
fn canvas_reuses_the_previous_window_across_a_megabyte_write() {
    // A repeat at the longest legal distance is the only compressible run.
    // The writer hands the prefix and the final slice to the encoder separately.
    let mut body = Vec::with_capacity((1 << 20) + 32768);
    let mut seed = 907u32;
    for _ in 0..(1 << 20) {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        body.push(seed as u8);
    }
    let boundary = body.len();
    body.extend_from_within(boundary - 32768..);
    let schema = encode::schema(&Schema::parse("message Message byte[] data").unwrap());
    let bytes = encode_canvas(&schema, &body).unwrap();
    let parts = chunks(&bytes).unwrap();
    let payload = parts[1];
    // Allow ample room for block headers without fixing a particular bitstream.
    assert!(payload.len() < boundary + 4096);
    let mut decoded = Vec::new();
    DeflateDecoder::new(payload).read_to_end(&mut decoded).unwrap();
    assert!(decoded == body);
    assert!(decode_canvas(&bytes).unwrap().1 == body);
}
