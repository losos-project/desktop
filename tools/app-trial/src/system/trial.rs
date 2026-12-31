//! Which ways a package's app is opened, and in what order.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

use super::{machine::Machine, package::Package};
use crate::{
    Failure,
    program::Program,
    result::{Trial, Verdict},
    seen::{Opening, Seen},
    way::{Part, Way},
};

pub struct Stage {
    machine: Machine,
    out: PathBuf,
}

impl Stage {
    pub fn set(machine: Machine, out: &Path) -> Result<Self, Failure> {
        fs::create_dir_all(out)?;
        let out = out.canonicalize()?;
        Ok(Self { machine, out })
    }

    /// One after another, as they share a machine. First its terminal, which
    /// every machine has: when that doesn't open, no app is to be blamed.
    pub fn open_all(&self, packages: &[&str]) -> Result<(), Failure> {
        let packages = packages.iter().map(|text| Package::read(text));
        let packages: Vec<Package> = packages.collect::<Result<_, _>>()?;
        let known = self.open("foot", &self.out.join("known"))?;
        if !known.seen().opened() {
            let came = known.seen().outcome().words();
            return Err(format!("the machine's own terminal {came}").into());
        }
        for package in &packages {
            let trial = self.judge(package)?;
            let id = trial.app().id();
            println!("{id}: {:?}", trial.verdict());
            let result = self.out.join(format!("{id}.json"));
            fs::write(result, serde_json::to_vec_pretty(&trial)?)?;
        }
        Ok(())
    }

    fn judge(&self, package: &Package) -> Result<Trial, Failure> {
        let app = package.app(self.machine.system());
        let started = Instant::now();
        let entry = self.install(package);
        let seconds = started.elapsed().as_secs();
        let entry = match entry {
            Ok(entry) => entry,
            Err(why) => {
                let verdict = Verdict::NotInstalled(why.to_string());
                return Ok(Trial::of(app, verdict, seconds, Vec::new()));
            }
        };
        let out = self.out.join(app.id());
        let first = self.open(&entry, &out.join("0-ours"))?;
        if first.seen().opened() {
            return Ok(Trial::of(app, Verdict::Works, seconds, vec![first]));
        }
        let (first, plain) = self.open_plainly(&entry, first, &out.join("1-stock"));
        if !plain.seen().opened() {
            return Ok(Trial::of(
                app,
                Verdict::Untested,
                seconds,
                vec![first, plain],
            ));
        }
        let again = self.open(&entry, &out.join("2-ours"))?;
        let verdict = if again.seen().opened() {
            Verdict::Works
        } else {
            Verdict::Ours(vec![Part::Systems])
        };
        Ok(Trial::of(app, verdict, seconds, vec![first, plain, again]))
    }

    /// Installs it as a person does who downloaded it, and says which app the
    /// desktop has now.
    fn install(&self, package: &Package) -> Result<String, Failure> {
        let before = self.machine.apps()?;
        let file = std::env::temp_dir().join(package.file(self.machine.system()));
        let fetch = ["-sSfL", "--retry", "3", "--max-time", "600", "-o"];
        Program::output(
            Command::new("curl")
                .args(fetch)
                .arg(&file)
                .arg(package.url()),
        )?;
        let installed = self.machine.install(&file);
        fs::remove_file(&file)?;
        installed?;
        let mut apps = self.machine.apps()?;
        if let Some(entry) = package.entry()
            && apps.iter().any(|app| app == entry)
        {
            return Ok(entry.to_owned());
        }
        apps.retain(|app| !before.contains(app));
        let new = apps.into_iter().next();
        new.ok_or_else(|| "it brings no app into the app grid".into())
    }

    /// As the app grid opens it.
    fn open(&self, entry: &str, out: &Path) -> Result<Opening, Failure> {
        let started = Instant::now();
        fs::create_dir_all(out)?;
        let log = fs::File::create(out.join("session.log"))?;
        Command::new(std::env::current_exe()?)
            .arg("session")
            .arg(out)
            .args([&self.machine.command(), "open", entry])
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .status()?;
        let seen = fs::read(out.join("seen.json"))
            .map_err(Failure::from)
            .and_then(|json| Ok(serde_json::from_slice(&json)?))
            .unwrap_or_else(|failure| Seen::broken(format!("no result: {failure}")));
        Ok(Opening::of(Way::Ours, started.elapsed().as_secs(), seen))
    }

    /// Without LosOS, and the first opening with what the app printed then,
    /// which only the machine knows.
    fn open_plainly(&self, entry: &str, first: Opening, out: &Path) -> (Opening, Opening) {
        let started = Instant::now();
        let plain = self.machine.open_plainly(entry, out);
        let (plain, printed) = plain.unwrap_or_else(|failure| {
            let why = failure.to_string();
            (Seen::broken(why), first.seen().said().to_vec())
        });
        let plain = Opening::of(Way::Stock, started.elapsed().as_secs(), plain);
        (first.saying(printed), plain)
    }
}
