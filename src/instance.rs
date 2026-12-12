//! Desktop instance settings are immutable for the life of the process.
use anyhow::{Result, ensure};
use std::{path::PathBuf, sync::OnceLock};
use url::Url;

const DMU: &str = "https://learningzone.dmu.ac.uk";
static INSTANCE: OnceLock<Instance> = OnceLock::new();
struct Instance {
    origin: String,
    login: String,
    region: String,
}

fn parse(origin: &str, login: &str, region: &str) -> Result<Instance> {
    let base = Url::parse(origin)?;
    ensure!(
        base.scheme() == "https"
            && base.domain().is_some()
            && base.port().is_none()
            && base.username().is_empty()
            && base.password().is_none()
            && base.path() == "/"
            && base.query().is_none()
            && base.fragment().is_none(),
        "RUSTZONE_BASE must be an HTTPS origin"
    );
    let login = base.join(login)?;
    ensure!(
        login.origin() == base.origin()
            && login.username().is_empty()
            && login.password().is_none(),
        "SSO must start on the Brightspace origin"
    );
    ensure!(
        !region.is_empty()
            && region
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
        "Invalid Activity Feed region"
    );
    Ok(Instance {
        origin: base.origin().ascii_serialization(),
        login: login.to_string(),
        region: region.into(),
    })
}
pub fn configure() -> Result<()> {
    let get = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    let settings = parse(
        &get("RUSTZONE_BASE", DMU),
        &get("RUSTZONE_SSO_PATH", "/d2l/home"),
        &get("RUSTZONE_ACTIVITY_REGION", "eu-west-1"),
    )?;
    ensure!(
        INSTANCE.set(settings).is_ok(),
        "Instance already configured"
    );
    Ok(())
}
fn settings() -> &'static Instance {
    INSTANCE.get_or_init(|| parse(DMU, "/d2l/home", "eu-west-1").unwrap())
}
pub fn region() -> &'static str {
    &settings().region
}
pub fn login() -> &'static str {
    &settings().login
}
pub fn origin() -> &'static str {
    &settings().origin
}
pub fn host() -> &'static str {
    &origin()["https://".len()..]
}
pub fn dmu() -> bool {
    origin() == DMU
}
pub fn scoped(path: PathBuf) -> PathBuf {
    if dmu() {
        path
    } else {
        path.join("institutions").join(
            host()
                .as_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
        )
    }
}

#[test]
fn instance_validation() {
    assert!(parse("https://school.example", "/sso", "ca-central-1").is_ok());
    assert!(parse("https://school.example", "//other.example", "ca-central-1").is_err());
    assert!(parse("http://school.example", "/", "eu-west-1").is_err());
    assert!(parse(DMU, "/", "abc.example/path").is_err());
}
