use turbojpeg::{Decompressor, Image, PixelFormat};

use super::DecodeError;

const BYTES_PER_PIXEL: usize = 4;
/// What libjpeg-turbo says about filler between the last pixel and the end marker, which some
/// UVC cameras send in every frame. The picture before it is whole.
const FILLER_WARNING: &str = "extraneous bytes before marker 0xd9";

/// A decompressor that reports damaged data as warnings, which [`decode`] sorts out.
pub(super) fn decompressor() -> Result<Decompressor, DecodeError> {
    let mut decompressor = Decompressor::new()?;
    decompressor.set_accept_warnings(true);
    Ok(decompressor)
}

/// libjpeg-turbo's SIMD decoder, straight to RGBA (alpha 255); returns `(width, height, rgba)`.
pub(super) fn decode(
    decompressor: &mut Decompressor,
    jpeg: &[u8],
) -> Result<(u32, u32, Vec<u8>), DecodeError> {
    let header = decompressor.read_header(jpeg)?;
    let pitch = header.width * BYTES_PER_PIXEL;
    let mut rgba = vec![0; pitch * header.height];
    decompressor.decompress(
        jpeg,
        Image {
            pixels: rgba.as_mut_slice(),
            width: header.width,
            pitch,
            height: header.height,
            format: PixelFormat::RGBA,
        },
    )?;
    if let Some(damage) = decompressor
        .warning()
        .filter(|warning| !warning.ends_with(FILLER_WARNING))
    {
        return Err(turbojpeg::Error::TurboJpegError(damage.to_owned()).into());
    }
    Ok((header.width as u32, header.height as u32, rgba))
}

#[cfg(test)]
mod tests {
    use turbojpeg::Compressor;

    use super::*;

    const SIDE: usize = 64;
    const END_MARKER_BYTES: usize = 2;

    fn camera_frame() -> Vec<u8> {
        let pixels: Vec<u8> = (0..SIDE * SIDE * BYTES_PER_PIXEL)
            .map(|index| (index * 7 % 251) as u8)
            .collect();
        let image = Image {
            pixels: pixels.as_slice(),
            width: SIDE,
            pitch: SIDE * BYTES_PER_PIXEL,
            height: SIDE,
            format: PixelFormat::RGBA,
        };
        Compressor::new()
            .and_then(|mut compressor| compressor.compress_to_vec(image))
            .expect("a JPEG frame")
    }

    fn decoded(jpeg: &[u8]) -> Result<(u32, u32, Vec<u8>), DecodeError> {
        decode(&mut decompressor()?, jpeg)
    }

    #[test]
    fn filler_before_the_end_marker_does_not_change_the_picture() {
        let clean = camera_frame();
        let (data, end_marker) = clean.split_at(clean.len() - END_MARKER_BYTES);
        let padded = [data, &[0; 6], end_marker].concat();
        assert_eq!(
            decoded(&padded).expect("a padded frame decodes"),
            decoded(&clean).expect("a clean frame decodes")
        );
    }

    #[test]
    fn a_cut_off_frame_is_rejected() {
        let clean = camera_frame();
        assert!(matches!(
            decoded(&clean[..clean.len() / 2]),
            Err(DecodeError::Jpeg(_))
        ));
    }

    #[test]
    fn garbage_is_rejected() {
        assert!(decoded(&[0xAB; 512]).is_err());
        assert!(decoded(&[]).is_err());
    }
}
