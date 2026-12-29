use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::{
    report::{Report, Step},
    workspace,
};

const SHADER_DIRECTORY: &str = "impeller/shaders";
const IMPELLER_CACHE_ENV: &str = "IMPELLER_CACHE_DIR";
const DEFAULT_IMPELLER_CACHE: &str = ".impeller_cache";

/// Compiles every `impeller/shaders/*.frag` into the `.iplr` runtime stage committed next to it
/// (or, with `check`, fails when a committed one is stale).
pub(crate) fn run(check: bool) -> Result<Report> {
    let root = workspace::root()?;
    let compiler = impellerc(&root)?;
    let output_directory = root.join("target").join("shaders");
    std::fs::create_dir_all(&output_directory)?;
    let mut sources: Vec<PathBuf> = std::fs::read_dir(root.join(SHADER_DIRECTORY))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "frag")
        })
        .collect();
    sources.sort();
    let steps = sources
        .iter()
        .map(|source| compile(&compiler, source, &output_directory, check))
        .collect::<Result<_>>()?;
    Ok(Report::new("shaders", steps))
}

fn compile(compiler: &Path, source: &Path, output_directory: &Path, check: bool) -> Result<Step> {
    let committed = source.with_extension("iplr");
    let name = committed
        .file_name()
        .context("shader source has no file name")?
        .to_string_lossy()
        .into_owned();
    let compiled = output_directory.join(&name);
    let arguments = [
        "--runtime-stage-gles".to_owned(),
        "--runtime-stage-gles3".to_owned(),
        "--runtime-stage-vulkan".to_owned(),
        "--runtime-stage-metal".to_owned(),
        "--iplr".to_owned(),
        "--input-type=frag".to_owned(),
        format!("--input={}", source.display()),
        format!("--sl={}", compiled.display()),
        format!("--spirv={}", compiled.with_extension("spv").display()),
    ];
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (ok, output) = workspace::run(&compiler.to_string_lossy(), &arguments)?;
    if !ok {
        return Ok(Step {
            name: format!("compile {name}"),
            ok: false,
            detail: output,
        });
    }
    let fresh = std::fs::read(&compiled)?;
    if check {
        let up_to_date = std::fs::read(&committed).is_ok_and(|recorded| recorded == fresh);
        return Ok(Step {
            name: format!("{name} up to date"),
            ok: up_to_date,
            detail: if up_to_date {
                String::new()
            } else {
                "shader source changed; run `cargo xtask shaders`".into()
            },
        });
    }
    std::fs::write(&committed, fresh)?;
    Ok(Step {
        name: format!("wrote {name}"),
        ok: true,
        detail: String::new(),
    })
}

/// The `impellerc` shipped with the Impeller SDK `impellers` downloaded, so compiled shaders
/// match the linked engine.
fn impellerc(root: &Path) -> Result<PathBuf> {
    let cache = std::env::var_os(IMPELLER_CACHE_ENV)
        .map_or_else(|| root.join(DEFAULT_IMPELLER_CACHE), PathBuf::from);
    let compiler = cache.join(compiler_path(std::env::consts::OS, std::env::consts::ARCH)?);
    if !compiler.is_file() {
        bail!(
            "missing {}; build the impeller crate for the host first",
            compiler.display()
        );
    }
    Ok(compiler)
}

fn compiler_path(os: &str, architecture: &str) -> Result<PathBuf> {
    let platform = match os {
        "linux" => "linux",
        "macos" => "darwin",
        "windows" => "windows",
        _ => bail!("unsupported shader compiler host {os}"),
    };
    let suffix = match architecture {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => bail!("unsupported shader compiler architecture {architecture}"),
    };
    let executable = if os == "windows" {
        "impellerc.exe"
    } else {
        "impellerc"
    };
    Ok(PathBuf::from(format!("{platform}_{suffix}"))
        .join("bin")
        .join(executable))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiler_matches_the_build_host_even_for_android_targets() -> Result<()> {
        for (os, platform, executable) in [
            ("linux", "linux", "impellerc"),
            ("windows", "windows", "impellerc.exe"),
            ("macos", "darwin", "impellerc"),
        ] {
            for (arch, suffix) in [("x86_64", "x64"), ("aarch64", "arm64")] {
                assert_eq!(
                    compiler_path(os, arch)?,
                    PathBuf::from(format!("{platform}_{suffix}/bin/{executable}"))
                );
            }
        }
        assert!(compiler_path("android", "aarch64").is_err());
        assert!(compiler_path("linux", "riscv64").is_err());
        Ok(())
    }
}
