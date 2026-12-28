//! Managed copies are versioned and separate from user-installed CLIs.
//! Only archives whose SHA-512 is pinned in this build are ever extracted.
use anyhow::{anyhow, ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha512};
use std::{
    env, fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub const VERSION: &str = "1.19.6";
const MAX_ARCHIVE: usize = 160 * 1024 * 1024;
const MAX_BINARY: u64 = 350 * 1024 * 1024;
static INSTALL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn package() -> Result<String> {
    let os = match env::consts::OS {
        "macos" => "darwin",
        "linux" if !cfg!(target_env = "musl") => "linux",
        "windows" => "windows",
        _ => anyhow::bail!("Install OpenCode manually on this OS"),
    };
    let arch = match env::consts::ARCH {
        "x86_64" => "x64-baseline",
        "aarch64" => "arm64",
        _ => anyhow::bail!("Unsupported processor"),
    };
    Ok(format!("opencode-{os}-{arch}"))
}

pub fn path() -> Result<PathBuf> {
    let home = env::var_os(if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "HOME"
    })
    .ok_or_else(|| anyhow!("User home unavailable"))?;
    Ok(PathBuf::from(home)
        .join(".openbud-runtime")
        .join(VERSION)
        .join(package()?)
        .join(if cfg!(windows) {
            "opencode.exe"
        } else {
            "opencode"
        }))
}

fn verify(pkg: &str, archive: &[u8]) -> Result<()> {
    let pins: std::collections::HashMap<String, String> =
        serde_json::from_str(include_str!("runtime-pins.json"))?;
    let expected = pins
        .get(pkg)
        .ok_or_else(|| anyhow!("Missing release pin"))?;
    ensure!(
        expected == &format!("sha512-{}", STANDARD.encode(Sha512::digest(archive))),
        "OpenCode archive failed integrity verification"
    );
    Ok(())
}

pub async fn install() -> Result<()> {
    let _lock = INSTALL
        .try_lock()
        .map_err(|_| anyhow!("Installation already in progress"))?;
    ensure!(
        env::var_os("OPENCODE_BIN").is_none(),
        "OPENCODE_BIN overrides managed installation"
    );
    let pkg = package()?;
    let dest = path()?;
    let url = format!("https://registry.npmjs.org/{pkg}/-/{pkg}-{VERSION}.tgz");
    let mut response = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .get(url)
        .send()
        .await?
        .error_for_status()?;
    ensure!(
        response.status().is_success(),
        "Unexpected registry redirect"
    );
    let mut data = Vec::new();
    while let Some(bytes) = response.chunk().await? {
        ensure!(data.len() + bytes.len() <= MAX_ARCHIVE, "Archive too large");
        data.extend_from_slice(&bytes);
    }
    tokio::task::spawn_blocking(move || {
        verify(&pkg, &data)?;
        publish(&data, &dest)
    })
    .await?
}

fn publish(data: &[u8], dest: &Path) -> Result<()> {
    let dir = dest
        .parent()
        .ok_or_else(|| anyhow!("Missing install directory"))?;
    fs::create_dir_all(dir)?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(Cursor::new(data)));
    for entry in archive.entries()? {
        let mut entry = entry?;
        if entry.path()?.as_ref()
            != Path::new(if cfg!(windows) {
                "package/bin/opencode.exe"
            } else {
                "package/bin/opencode"
            })
        {
            continue;
        }
        ensure!(
            entry.header().entry_type().is_file() && (1..=MAX_BINARY).contains(&entry.size()),
            "Invalid runtime binary"
        );
        let tmp = dir.join(format!("{}.part", uuid::Uuid::new_v4()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| -> Result<()> {
            let n = std::io::copy(&mut entry, &mut file)?;
            ensure!(n == entry.size(), "Truncated binary");
            file.flush()?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o700))?;
            }
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, dest)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        return result;
    }
    anyhow::bail!("Missing runtime binary")
}

#[test]
fn corrupt_download_is_rejected() {
    assert!(verify("opencode-linux-x64-baseline", b"corrupt").is_err());
}
