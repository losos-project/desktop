//! What the commands that choose a box and sign in to it do.

use losos_backup::{
    boxes,
    config::{Paths, Secrets},
    start::Start,
};
use miette::{miette, IntoDiagnostic, Result};

use crate::report;

mod accounts;

pub use accounts::{sign_in, sign_in_box, sign_out};

/// Pins `name`'s certificate and makes it the box, forgetting the
/// accounts of another box.
pub fn choose(paths: &Paths, name: &str) -> Result<()> {
    let name = boxes::normalize(name);
    let route = Start::Asked.route(&name).map_err(report)?;
    let pem = boxes::fetch_certificate(&route).map_err(report)?;
    let der = boxes::pem_to_der(&pem).ok_or_else(|| miette!("no certificate"))?;
    let mut config = paths.load_config().into_diagnostic()?;
    if config.box_name != name {
        config.cloud = None;
        config.git = None;
        paths.save_secrets(&Secrets::default()).into_diagnostic()?;
    }
    config.box_name = name;
    config.fingerprint = boxes::fingerprint(&der);
    std::fs::create_dir_all(&paths.config).into_diagnostic()?;
    std::fs::write(paths.cert_file(), pem).into_diagnostic()?;
    paths.save_config(&config).into_diagnostic()?;
    println!("{}", config.fingerprint);
    Ok(())
}

/// The pinned agent for the chosen box.
fn agent(paths: &Paths, name: &str) -> Result<(ureq::Agent, boxes::Route)> {
    let route = Start::Asked.route(name).map_err(report)?;
    let pem =
        std::fs::read_to_string(paths.cert_file()).map_err(|_| miette!("choose the box first"))?;
    let der = boxes::pem_to_der(&pem).ok_or_else(|| miette!("the box's certificate is damaged"))?;
    Ok((boxes::pinned(&route, &der).map_err(report)?, route))
}
