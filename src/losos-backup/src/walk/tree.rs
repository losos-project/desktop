//! What a walk finds, and which of it is a config.

use std::path::PathBuf;

/// A file for LosOS cloud.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Its path relative to the home, `/`-separated.
    pub rel: String,
    /// Its size in bytes.
    pub size: u64,
    /// When it last changed, in nanoseconds since the epoch.
    pub mtime: i64,
}

/// A symbolic link, kept as the list LosOS cloud gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Its path relative to the home, `/`-separated.
    pub rel: String,
    /// What it points to, as written in it.
    pub target: String,
}

/// A repository for LosOS Repos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    /// Where it is.
    pub path: PathBuf,
    /// Its path relative to the home.
    pub rel: String,
    /// Whether it has no working tree.
    pub bare: bool,
}

/// What a walk found.
#[derive(Debug, Default)]
pub struct Tree {
    /// Files for LosOS cloud, in walk order.
    pub files: Vec<File>,
    /// Directories holding them, relative to the home, parents first.
    pub dirs: Vec<String>,
    /// Repositories for LosOS Repos.
    pub repos: Vec<Repo>,
    /// Symbolic links, in walk order.
    pub links: Vec<Link>,
    /// Paths that were left out because they could not be read, or their
    /// names are not UTF-8, which WebDAV paths must be.
    pub unreadable: Vec<String>,
}

impl Tree {
    /// Takes the configs ([`is_config`]) out of the files and links for
    /// LosOS cloud, with the folders under `~/.config`, and returns how
    /// many there were.
    pub fn take_configs(&mut self) -> usize {
        let before = self.files.len() + self.links.len();
        self.files.retain(|f| !is_config(&f.rel));
        self.links.retain(|l| !is_config(&l.rel));
        self.dirs.retain(|d| !in_config(d));
        before - self.files.len() - self.links.len()
    }

    /// The links as LosOS cloud keeps them: a line each, the path and its
    /// target split by a tab, after a header saying how to make them again.
    #[must_use]
    pub fn links_list(&self) -> String {
        let mut list = String::from(
            "# The symbolic links in this home, which LosOS cloud cannot hold:\n\
             # each line is a path, a tab and the link's target. From the home,\n\
             #   tail -n +5 .losos-backup-links.tsv | while IFS=\"$(printf '\\t')\" read -r p t; do ln -sfn -- \"$t\" \"$p\"; done && rm -- .losos-backup-links.tsv\n\
             # makes them again, then removes this list, which the next backup writes anew.\n",
        );
        for link in &self.links {
            list.push_str(&link.rel);
            list.push('\t');
            list.push_str(&link.target);
            list.push('\n');
        }
        list
    }
}

/// Whether `rel` is a config, which goes to its own repository in LosOS
/// Git when there is an account there: anything under `~/.config`, and
/// the home's own dotfiles (`.bashrc`, `.gitconfig`), files whose names
/// start with a dot directly in the home. A dot directory such as `~/.ssh`
/// or `~/.local` is not one, and stays with the rest.
#[must_use]
pub fn is_config(rel: &str) -> bool {
    in_config(rel) || (rel.starts_with('.') && !rel.contains('/'))
}

/// Whether `rel` is `~/.config` or under it.
fn in_config(rel: &str) -> bool {
    rel == ".config" || rel.starts_with(".config/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_out_the_configs() {
        let file = |rel: &str| File {
            rel: rel.into(),
            size: 0,
            mtime: 0,
        };
        let mut tree = Tree {
            files: vec![
                file(".bashrc"),
                file(".config/git/config"),
                file(".configure-notes"),
                file(".ssh/config"),
                file("Documents/.hidden"),
                file("Documents/notes.txt"),
            ],
            dirs: vec![
                ".config".into(),
                ".config/git".into(),
                ".ssh".into(),
                "Documents".into(),
            ],
            links: vec![
                Link {
                    rel: ".config/home-manager".into(),
                    target: "/nix/store/x-home-manager-files/.config/home-manager".into(),
                },
                Link {
                    rel: "Downloads".into(),
                    target: "/mnt/data/Downloads".into(),
                },
            ],
            ..Tree::default()
        };
        // Three files and a link.
        assert_eq!(tree.take_configs(), 4);
        assert_eq!(tree.links.len(), 1);
        assert_eq!(tree.links[0].rel, "Downloads");
        let files: Vec<&str> = tree.files.iter().map(|f| f.rel.as_str()).collect();
        assert_eq!(
            files,
            [".ssh/config", "Documents/.hidden", "Documents/notes.txt"]
        );
        assert_eq!(tree.dirs, [".ssh", "Documents"]);
    }
}
