use super::RenderTarget;
use crate::error::InitError;

/// EGL can select a software rasterizer even when it offers GLES 3 and MSAA.
/// Hardware jobs must also check the reported device against their expected adapter.
pub(crate) fn required_device(target: &RenderTarget) -> Result<Option<String>, InitError> {
    if std::env::var_os("CROWNUI_REQUIRE_GPU").is_none_or(|value| value != "1") {
        return Ok(None);
    }
    let name = target.device_name()?;
    if !is_hardware_candidate(&name) {
        return Err(InitError::UnqualifiedDevice(name));
    }
    Ok(Some(name))
}

fn is_hardware_candidate(name: &str) -> bool {
    const SOFTWARE: [&str; 10] = [
        "llvmpipe",
        "softpipe",
        "swrast",
        "swiftshader",
        "lavapipe",
        "software",
        "basic render",
        "basic display",
        "warp",
        "gdi generic",
    ];
    let name = name.trim().to_ascii_lowercase();
    !name.is_empty() && !SOFTWARE.iter().any(|marker| name.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_and_missing_device_names_cannot_pass_hardware_jobs() {
        for name in [
            "llvmpipe (LLVM 18.1.8, 256 bits)",
            "softpipe",
            "Mesa SWRAST",
            "ANGLE (Microsoft, Microsoft Basic Render Driver Direct3D11 vs_5_0 ps_5_0, D3D11)",
            "ANGLE (Google, Vulkan 1.3 SwiftShader Device (Subzero), SwiftShader driver)",
            "WARP",
            "Software Rasterizer",
            " ",
            "",
        ] {
            assert!(!is_hardware_candidate(name), "{name}");
        }
        for name in [
            "Apple M3",
            "ANGLE (Qualcomm, Adreno X1-85, D3D11)",
            "AMD Radeon RX 7900 XT",
            "Intel Iris Xe Graphics",
            "Adreno (TM) 740",
        ] {
            assert!(is_hardware_candidate(name), "{name}");
        }
    }
}
