//! BT.601 limited-range YUV to RGBA, the colorimetry UVC cameras send.

use super::DecodeError;

const BYTES_PER_PIXEL: usize = 4;
const OPAQUE: u8 = 255;

fn clamp(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// One pixel in fixed point (8 fractional bits).
fn rgba(y: u8, u: u8, v: u8) -> [u8; 4] {
    let luma = 298 * (i32::from(y) - 16) + 128;
    let (u, v) = (i32::from(u) - 128, i32::from(v) - 128);
    [
        clamp((luma + 409 * v) >> 8),
        clamp((luma - 100 * u - 208 * v) >> 8),
        clamp((luma + 516 * u) >> 8),
        OPAQUE,
    ]
}

/// Two neighbours that share one chroma sample. Pairs of a fixed size let the compiler turn the
/// row loops into SIMD code.
fn write_pair(pair: &mut [u8; 2 * BYTES_PER_PIXEL], [y0, y1]: [u8; 2], u: u8, v: u8) {
    pair[..BYTES_PER_PIXEL].copy_from_slice(&rgba(y0, u, v));
    pair[BYTES_PER_PIXEL..].copy_from_slice(&rgba(y1, u, v));
}

fn require(bytes: &[u8], expected: usize) -> Result<(), DecodeError> {
    if bytes.len() < expected {
        return Err(DecodeError::ShortFrame {
            expected,
            actual: bytes.len(),
        });
    }
    Ok(())
}

/// Packed `Y0 U Y1 V` rows of `stride` bytes (0 for tightly packed).
pub(super) fn yuyv_to_rgba(
    bytes: &[u8],
    stride: u32,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, DecodeError> {
    let (width, height) = (width as usize, height as usize);
    let row_bytes = width.next_multiple_of(2) * 2;
    let stride = (stride as usize).max(row_bytes);
    require(bytes, stride * (height - 1) + row_bytes)?;
    let mut out = vec![0; width * height * BYTES_PER_PIXEL];
    for (source, target) in bytes
        .chunks(stride)
        .zip(out.chunks_exact_mut(width * BYTES_PER_PIXEL))
    {
        let quads = source[..row_bytes].as_chunks::<4>().0;
        let (pairs, last_column) = target.as_chunks_mut();
        for (pair, &[y0, u, y1, v]) in pairs.iter_mut().zip(quads) {
            write_pair(pair, [y0, y1], u, v);
        }
        if let Some(&[y, u, _, v]) = quads.get(width / 2) {
            last_column.copy_from_slice(&rgba(y, u, v));
        }
    }
    Ok(out)
}

/// A luma plane of `stride`-byte rows followed by interleaved `U V` rows at half height.
pub(super) fn nv12_to_rgba(
    bytes: &[u8],
    stride: u32,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, DecodeError> {
    let (width, height) = (width as usize, height as usize);
    let row_bytes = width.next_multiple_of(2);
    let stride = (stride as usize).max(row_bytes);
    let chroma_offset = stride * height;
    require(
        bytes,
        chroma_offset + stride * (height.div_ceil(2) - 1) + row_bytes,
    )?;
    let (luma, chroma) = bytes.split_at(chroma_offset);
    let mut out = vec![0; width * height * BYTES_PER_PIXEL];
    for (row, target) in out.chunks_exact_mut(width * BYTES_PER_PIXEL).enumerate() {
        let (luma_pairs, last_luma) = luma[row * stride..][..width].as_chunks::<2>();
        let chroma_pairs = chroma[(row / 2) * stride..][..row_bytes].as_chunks::<2>().0;
        let (pairs, last_column) = target.as_chunks_mut();
        for ((pair, &luma), &[u, v]) in pairs.iter_mut().zip(luma_pairs).zip(chroma_pairs) {
            write_pair(pair, luma, u, v);
        }
        if let (&[y], Some(&[u, v])) = (last_luma, chroma_pairs.get(width / 2)) {
            last_column.copy_from_slice(&rgba(y, u, v));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_range_black_and_white_map_to_full_range() {
        assert_eq!(rgba(16, 128, 128), [0, 0, 0, 255]);
        assert_eq!(rgba(235, 128, 128), [255, 255, 255, 255]);
    }

    #[test]
    fn saturated_red_stays_red() {
        let [red, green, blue, _] = rgba(81, 90, 240);
        assert!(red > 250 && green < 5 && blue < 5);
    }

    #[test]
    fn yuyv_rows_respect_the_stride() {
        let padded_row = [235, 128, 16, 128, 0, 0];
        let bytes = [padded_row, padded_row].concat();
        let rgba = yuyv_to_rgba(&bytes, 6, 2, 2).expect("2x2 frame");
        assert_eq!(&rgba[..8], &[255, 255, 255, 255, 0, 0, 0, 255]);
        assert_eq!(rgba.len(), 16);
    }

    #[test]
    fn nv12_shares_one_chroma_pair_between_four_pixels() {
        let bytes = [235, 235, 16, 16, 128, 128];
        let rgba = nv12_to_rgba(&bytes, 2, 2, 2).expect("2x2 frame");
        assert_eq!(&rgba[..4], &[255, 255, 255, 255]);
        assert_eq!(&rgba[12..], &[0, 0, 0, 255]);
    }

    #[test]
    fn an_odd_width_keeps_its_last_column() {
        let gray = [128, 128, 128, 255].repeat(3 * 2);
        let yuyv = yuyv_to_rgba(&[126, 128].repeat(4 * 2), 0, 3, 2).expect("3x2 YUYV frame");
        assert_eq!(yuyv, gray);
        let planes = [[126; 4 * 2].as_slice(), &[128; 4]].concat();
        let nv12 = nv12_to_rgba(&planes, 4, 3, 2).expect("3x2 NV12 frame");
        assert_eq!(nv12, gray);
    }

    #[test]
    fn an_nv12_frame_without_its_last_chroma_pair_is_rejected() {
        assert!(matches!(
            nv12_to_rgba(&[128; 3 * 2 + 3], 0, 3, 2),
            Err(DecodeError::ShortFrame {
                expected: 12,
                actual: 9
            })
        ));
    }

    #[test]
    fn a_short_buffer_is_rejected() {
        assert!(matches!(
            yuyv_to_rgba(&[0; 3], 0, 2, 1),
            Err(DecodeError::ShortFrame {
                expected: 4,
                actual: 3
            })
        ));
    }
}
