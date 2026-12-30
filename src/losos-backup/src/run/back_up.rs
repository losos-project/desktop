//! One backup of the home, once there is a way to the box.

use std::fs;

use super::{upload::Upload, Report};
use crate::{
    boxes::{self, Route},
    config::{self, Config, Paths},
    forge::{Forge, Names},
    host_name, walk, Error,
};

pub(super) fn back_up(
    paths: &Paths,
    config: &Config,
    route: &Route,
    report: &mut Report,
) -> Result<(), Error> {
    let pem = fs::read_to_string(paths.cert_file())
        .map_err(|_| Error::new("The box's certificate is missing: choose the box again."))?;
    let cert = boxes::pem_to_der(&pem)
        .ok_or_else(|| Error::new("The box's certificate is damaged: choose the box again."))?;
    let agent = boxes::pinned(route, &cert)?;
    let secrets = paths.load_secrets()?;
    let host = host_name();
    let git = config.git.as_ref().zip(secrets.git.as_deref());
    let cloud = config.cloud.as_ref().zip(secrets.cloud.as_deref());
    let tree = walk::walk(
        &paths.home,
        &walk::Options {
            excluded: walk::read_excluded(&paths.exclude_file()),
            repos_as_files: git.is_none(),
        },
    );
    for path in &tree.unreadable {
        report.fail_file(format!(
            "~/{path}: cannot be read, or its name is not UTF-8"
        ));
    }
    let mut tree = tree;
    let cert_file = paths.cert_file();
    let mut forge = None;
    let mut stopped = None;
    // The configs first, to their repository in LosOS Repos: only once they
    // are there do they leave LosOS cloud's share, so a failed push leaves
    // them with the rest rather than nowhere.
    if let Some((account, token)) = git {
        let f = Forge::new(&agent, route, &account.user, token, &cert_file);
        let owner = format!("{}/{}", route.name, account.user);
        let mut names: Names = config::load(&paths.repos_file())?;
        if names.owner != owner {
            names = Names {
                owner,
                ..Names::default()
            };
        }
        // Links among them go as links, which git keeps as they are.
        let configs: Vec<&str> = tree
            .files
            .iter()
            .map(|f| f.rel.as_str())
            .chain(tree.links.iter().map(|l| l.rel.as_str()))
            .filter(|rel| walk::is_config(rel))
            .collect();
        let name = names.config(&host);
        match f.push_files(
            &paths.home,
            &configs,
            &name,
            &host,
            &paths.state.join("config.git"),
        ) {
            Ok(changed) => {
                report.configs = tree.take_configs() as u64;
                report.configs_changed = changed;
            }
            Err(e) => {
                report.repo_failures.push(format!("the configs: {e}"));
                if e.unreachable {
                    stopped = Some(e);
                }
            }
        }
        forge = Some((f, names));
    }
    // Files next, then repositories, each going as far as it can: a
    // refused sign-in to one says nothing about the other.
    if let Some((account, password)) = cloud {
        if stopped.is_none() {
            let upload = Upload {
                paths,
                agent: &agent,
                route,
                account,
                password,
                host: &host,
                tree: &tree,
            };
            if let Err(e) = upload.run(report) {
                stopped = Some(e);
            }
        }
    }
    if let Some((forge, mut names)) = forge {
        if stopped.as_ref().is_none_or(|e| !e.unreachable) {
            for repo in &tree.repos {
                let name = names.name(&repo.rel);
                match forge.push(repo, &name, &host, &paths.state.join("git")) {
                    Ok(pushed) => report.repos += u64::from(pushed),
                    Err(e) => {
                        report.repo_failures.push(format!("~/{}: {e}", repo.rel));
                        if e.unreachable {
                            stopped.get_or_insert(e);
                            break;
                        }
                    }
                }
            }
        }
        config::save(&paths.repos_file(), &names, false)?;
    }
    stopped.map_or(Ok(()), Err)
}
