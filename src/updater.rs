//! Updates. Wispbar reads its latest GitHub release and offers it when it is newer. An update is
//! installed only when its zip carries a valid Ed25519 signature from Wispbar's release key and the
//! app inside is signed by the same certificate as the one running, so Accessibility and Files &
//! Folders stay granted. The download never gets a quarantine flag, so nothing asks again.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where releases are published.
pub const REPO: &str = "nicolasleal570/wispbar";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The release key's public half, base64. Empty until `scripts/make-update-key.sh` has run:
/// then updates can be found but never installed.
const PUBLIC_KEY: &str = include_str!("../assets/update-public-key.txt");
/// How often a running Wispbar looks for a new version.
pub const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub zip_url: String,
    pub sig_url: String,
}

/// Where the update check stands, as Settings and the line show it.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Installing(String),
    Failed(String),
}

/// "v1.2.3" → (1, 2, 3); a missing part counts as 0.
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>());
    let major = parts.next()?.ok()?;
    let minor = parts.next().unwrap_or(Ok(0)).ok()?;
    let patch = parts.next().unwrap_or(Ok(0)).ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse_version(candidate), parse_version(current)), (Some(a), Some(b)) if a > b)
}

/// Reads GitHub's "latest release" answer: its version, notes, and the zip with its signature.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("Unreadable release feed: {e}"))?;
    let tag = v["tag_name"].as_str().ok_or("The release has no version tag")?;
    let version = tag.trim_start_matches('v').to_string();
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    let url_of = |name: &str| {
        assets
            .iter()
            .find(|a| a["name"].as_str() == Some(name))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(str::to_string)
    };
    let zip_name = format!("Wispbar-{version}.zip");
    let zip_url = url_of(&zip_name).ok_or_else(|| format!("The release has no {zip_name}"))?;
    let sig_url = url_of(&format!("{zip_name}.sig")).ok_or_else(|| format!("The release has no signature for {zip_name}"))?;
    Ok(Release { version, notes: v["body"].as_str().unwrap_or("").trim().to_string(), zip_url, sig_url })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(60)).build()
}

fn get(url: &str) -> Result<ureq::Response, String> {
    agent()
        .get(url)
        .set("User-Agent", &format!("Wispbar/{CURRENT}"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => "No release published yet".to_string(),
            ureq::Error::Status(code, _) => format!("GitHub answered {code}"),
            ureq::Error::Transport(t) => format!("Couldn't reach GitHub ({t})"),
        })
}

/// The latest release when it is newer than this Wispbar.
pub fn check() -> Result<Option<Release>, String> {
    let body = get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?
        .into_string()
        .map_err(|e| e.to_string())?;
    let release = parse_release(&body)?;
    Ok(is_newer(&release.version, CURRENT).then_some(release))
}

// ---------- signatures ----------

/// A new release key: (secret, public), both base64.
pub fn keygen() -> (String, String) {
    let key = SigningKey::generate(&mut rand::rngs::OsRng);
    (B64.encode(key.to_bytes()), B64.encode(key.verifying_key().to_bytes()))
}

pub fn sign(data: &[u8], secret_b64: &str) -> Result<String, String> {
    let bytes: [u8; 32] = B64.decode(secret_b64.trim()).map_err(|e| e.to_string())?.try_into().map_err(|_| "The signing key isn't 32 bytes")?;
    Ok(B64.encode(SigningKey::from_bytes(&bytes).sign(data).to_bytes()))
}

pub fn verify(data: &[u8], sig_b64: &str, public_b64: &str) -> Result<(), String> {
    let public: [u8; 32] = B64
        .decode(public_b64.trim())
        .map_err(|_| "This build has no update key")?
        .try_into()
        .map_err(|_| "This build has no update key")?;
    let key = VerifyingKey::from_bytes(&public).map_err(|_| "This build's update key is invalid")?;
    let sig: [u8; 64] = B64.decode(sig_b64.trim()).map_err(|_| "The signature is unreadable")?.try_into().map_err(|_| "The signature is unreadable")?;
    key.verify(data, &Signature::from_bytes(&sig)).map_err(|_| "The download doesn't match its signature".to_string())
}

/// The app bundle a binary runs from: …/Wispbar.app/Contents/MacOS/wispbar → …/Wispbar.app.
pub fn bundle_path(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && app.extension()? == "app").then(|| app.to_path_buf())
}

// ---------- installing (macOS) ----------

/// Downloads, checks and installs `release` over the running app, then reopens it once this
/// process has quit. On success the caller quits.
pub fn install(release: &Release) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bundle = bundle_path(&exe).ok_or("Updates install into Wispbar.app, not a development build")?;
    let work = dirs::cache_dir().ok_or("No cache folder")?.join("Wispbar").join("update");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    let mut zip = Vec::new();
    use std::io::Read;
    get(&release.zip_url)?.into_reader().take(500 * 1024 * 1024).read_to_end(&mut zip).map_err(|e| e.to_string())?;
    let sig = get(&release.sig_url)?.into_string().map_err(|e| e.to_string())?;
    verify(&zip, &sig, PUBLIC_KEY)?;

    let zip_path = work.join("Wispbar.zip");
    std::fs::write(&zip_path, &zip).map_err(|e| e.to_string())?;
    run("/usr/bin/ditto", &["-x", "-k", &s(&zip_path), &s(&work.join("new"))])?;
    let new_app = work.join("new").join("Wispbar.app");
    if !new_app.exists() {
        return Err("The download has no Wispbar.app".into());
    }
    run("/usr/bin/codesign", &["--verify", "--strict", &s(&new_app)])?;
    if designated(&new_app)? != designated(&bundle)? {
        return Err("The new version isn't signed by Wispbar's certificate".into());
    }

    // swap: the old app steps aside in place (same volume), the new one takes its name
    let old = bundle.with_extension("app.old");
    let _ = std::fs::remove_dir_all(&old);
    std::fs::rename(&bundle, &old).map_err(|e| format!("Couldn't move the old version aside: {e}"))?;
    let placed = std::fs::rename(&new_app, &bundle).or_else(|_| run("/usr/bin/ditto", &[&s(&new_app), &s(&bundle)]).map(|_| ()).map_err(std::io::Error::other));
    if let Err(e) = placed {
        let _ = std::fs::remove_dir_all(&bundle);
        let _ = std::fs::rename(&old, &bundle);
        return Err(format!("Couldn't put the new version in place: {e}"));
    }
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_dir_all(&work);

    // Reopen once this process is gone. The pid and the bundle path go in as positional
    // arguments, never inside the script: `{:?}` is Rust's quoting, and `sh` still expands `$` and
    // backticks inside double quotes, so a folder named `$HOME` or one with a backtick would break
    // the reopen (and could run whatever the name says).
    let pid = std::process::id().to_string();
    let bundle_arg = s(&bundle);
    std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; /usr/bin/open \"$2\"",
            "sh",
            pid.as_str(),
            bundle_arg.as_str(),
        ])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new(cmd).args(args).output().map_err(|e| format!("{cmd}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr))
    } else {
        Err(format!("{} failed: {}", cmd.rsplit('/').next().unwrap_or(cmd), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// An app's designated requirement: which certificate macOS expects it to be signed with.
fn designated(app: &Path) -> Result<String, String> {
    let out = run("/usr/bin/codesign", &["-d", "-r-", &s(app)])?;
    out.lines()
        .find_map(|l| l.trim().strip_prefix("designated => ").map(str::to_string))
        .ok_or_else(|| "No designated requirement".to_string())
}

// ---------- the release key, kept in the login keychain ----------

const KEYCHAIN_SERVICE: &str = "Wispbar update signing key";
const KEYCHAIN_ACCOUNT: &str = "wispbar-release";

fn keychain_secret() -> Option<String> {
    run("/usr/bin/security", &["find-generic-password", "-s", KEYCHAIN_SERVICE, "-a", KEYCHAIN_ACCOUNT, "-w"])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// `wispbar --update-keygen <public key file>`: makes the release key once, keeps its secret half in
/// the login keychain and writes the public half where the build embeds it.
pub fn cli_keygen(public_out: &str) -> Result<(), String> {
    let public = match keychain_secret() {
        Some(secret) => {
            let bytes: [u8; 32] = B64.decode(&secret).map_err(|e| e.to_string())?.try_into().map_err(|_| "bad key in keychain")?;
            println!("The release key already exists in the keychain; writing its public half.");
            B64.encode(SigningKey::from_bytes(&bytes).verifying_key().to_bytes())
        }
        None => {
            let (secret, public) = keygen();
            run("/usr/bin/security", &["add-generic-password", "-s", KEYCHAIN_SERVICE, "-a", KEYCHAIN_ACCOUNT, "-w", &secret])?;
            println!("Made the release key and stored it in your login keychain (\"{KEYCHAIN_SERVICE}\").");
            public
        }
    };
    std::fs::write(public_out, format!("{public}\n")).map_err(|e| e.to_string())?;
    println!("Public key written to {public_out}");
    Ok(())
}

/// `wispbar --update-sign <zip>`: writes <zip>.sig with the release key from the keychain.
pub fn cli_sign(zip: &str) -> Result<(), String> {
    let secret = keychain_secret().ok_or("No release key in the keychain; run scripts/make-update-key.sh")?;
    let data = std::fs::read(zip).map_err(|e| format!("{zip}: {e}"))?;
    let sig = sign(&data, &secret)?;
    verify(&data, &sig, PUBLIC_KEY).map_err(|_| "The keychain key doesn't match the public key in this build".to_string())?;
    std::fs::write(format!("{zip}.sig"), format!("{sig}\n")).map_err(|e| e.to_string())?;
    println!("Signed {zip}");
    Ok(())
}
