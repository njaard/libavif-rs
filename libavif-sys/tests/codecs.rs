//! Checks that every codec enabled through a Cargo feature was really compiled
//! into libavif. libavif silently disables a codec when its CMake option has an
//! unrecognised value, so a successful build alone proves nothing.

use std::ffi::CStr;

use libavif_sys::*;

fn codec_name(choice: avifCodecChoice, flags: avifCodecFlags) -> Option<String> {
    let name = unsafe { avifCodecName(choice, flags) };
    (!name.is_null()).then(|| unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned())
}

#[test]
fn print_codec_versions() {
    let mut buf = [0 as std::os::raw::c_char; 256];
    unsafe { avifCodecVersions(buf.as_mut_ptr()) };
    let versions = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
    println!("libavif codecs: {versions}");
}

#[test]
#[cfg(feature = "codec-dav1d")]
fn dav1d_decoder_is_available() {
    assert_eq!(
        codec_name(AVIF_CODEC_CHOICE_DAV1D, AVIF_CODEC_FLAG_CAN_DECODE).as_deref(),
        Some("dav1d")
    );
}

#[test]
#[cfg(feature = "codec-aom")]
fn aom_encoder_is_available() {
    assert_eq!(
        codec_name(AVIF_CODEC_CHOICE_AOM, AVIF_CODEC_FLAG_CAN_ENCODE).as_deref(),
        Some("aom")
    );
}

#[test]
#[cfg(feature = "codec-svt")]
fn svt_encoder_is_available() {
    assert_eq!(
        codec_name(AVIF_CODEC_CHOICE_SVT, AVIF_CODEC_FLAG_CAN_ENCODE).as_deref(),
        Some("svt")
    );
}

#[test]
#[cfg(feature = "codec-rav1e")]
fn rav1e_encoder_is_available() {
    assert_eq!(
        codec_name(AVIF_CODEC_CHOICE_RAV1E, AVIF_CODEC_FLAG_CAN_ENCODE).as_deref(),
        Some("rav1e")
    );
}

#[test]
#[cfg(feature = "yuv")]
fn libyuv_is_enabled() {
    assert!(
        unsafe { avifLibYUVVersion() } > 0,
        "libavif was built without libyuv"
    );
}

/// Encodes a gradient with `encoder_choice`, decodes it with dav1d and checks
/// the pixels survive within lossy tolerance.
#[cfg(feature = "codec-dav1d")]
fn round_trip(encoder_choice: avifCodecChoice) {
    const W: u32 = 640;
    const H: u32 = 480;
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    for y in 0..H {
        for x in 0..W {
            let i = ((y * W + x) * 4) as usize;
            pixels[i] = (x * 255 / W) as u8;
            pixels[i + 1] = (y * 255 / H) as u8;
            pixels[i + 2] = 128;
            pixels[i + 3] = 255;
        }
    }

    unsafe {
        let image = avifImageCreate(W, H, 8, AVIF_PIXEL_FORMAT_YUV420);
        assert!(!image.is_null());
        let mut rgb: avifRGBImage = std::mem::zeroed();
        avifRGBImageSetDefaults(&mut rgb, image);
        rgb.format = AVIF_RGB_FORMAT_RGBA;
        rgb.pixels = pixels.as_mut_ptr();
        rgb.rowBytes = W * 4;
        assert_eq!(avifImageRGBToYUV(image, &rgb), AVIF_RESULT_OK);

        let encoder = avifEncoderCreate();
        (*encoder).codecChoice = encoder_choice;
        (*encoder).quality = 80;
        (*encoder).speed = 8;
        (*encoder).maxThreads = 4;
        let mut output = avifRWData { data: std::ptr::null_mut(), size: 0 };
        assert_eq!(
            avifEncoderAddImage(encoder, image, 1, AVIF_ADD_IMAGE_FLAG_SINGLE),
            AVIF_RESULT_OK
        );
        assert_eq!(avifEncoderFinish(encoder, &mut output), AVIF_RESULT_OK);
        avifEncoderDestroy(encoder);
        avifImageDestroy(image);
        assert!(output.size > 0);

        let decoder = avifDecoderCreate();
        (*decoder).codecChoice = AVIF_CODEC_CHOICE_DAV1D;
        let decoded = avifImageCreateEmpty();
        assert_eq!(
            avifDecoderReadMemory(decoder, decoded, output.data, output.size),
            AVIF_RESULT_OK
        );
        assert_eq!(((*decoded).width, (*decoded).height), (W, H));

        let mut out: avifRGBImage = std::mem::zeroed();
        avifRGBImageSetDefaults(&mut out, decoded);
        out.format = AVIF_RGB_FORMAT_RGBA;
        out.depth = 8;
        assert_eq!(avifRGBImageAllocatePixels(&mut out), AVIF_RESULT_OK);
        assert_eq!(avifImageYUVToRGB(decoded, &mut out), AVIF_RESULT_OK);
        let decoded_pixels = std::slice::from_raw_parts(out.pixels, (W * H * 4) as usize);
        let max_diff = pixels
            .iter()
            .zip(decoded_pixels)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(max_diff < 24, "max channel difference {max_diff}");

        avifRGBImageFreePixels(&mut out);
        avifImageDestroy(decoded);
        avifDecoderDestroy(decoder);
        avifRWDataFree(&mut output);
    }
}

#[test]
#[cfg(all(feature = "codec-dav1d", feature = "codec-aom"))]
fn aom_round_trip() {
    round_trip(AVIF_CODEC_CHOICE_AOM);
}

#[test]
#[cfg(all(feature = "codec-dav1d", feature = "codec-svt"))]
fn svt_round_trip() {
    round_trip(AVIF_CODEC_CHOICE_SVT);
}
