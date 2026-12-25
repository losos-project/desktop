//! The password age a new account gets (docs/sign-in.md): the policy
//! first-boot setup gives the first one, from the file derisk reads too.

/// How long a password lasts, and how long before that the person is told.
#[derive(Default)]
pub struct PasswordAge {
    max_days: u32,
    warn_days: u32,
}

impl PasswordAge {
    /// Where nixos/modules/sign-in.nix writes the policy.
    const POLICY: &'static str = "/etc/derisk/sign-in.conf";

    pub fn system() -> Self {
        Self::parse(&std::fs::read_to_string(Self::POLICY).unwrap_or_default())
    }

    pub fn parse(text: &str) -> Self {
        let days = |key: &str| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(name, _)| name.trim() == key)
                .and_then(|(_, value)| value.trim().parse().ok())
                .unwrap_or_default()
        };
        Self {
            max_days: days("password.max_age_days"),
            warn_days: days("password.warn_days"),
        }
    }

    /// `homectl create`'s options for it: none when passwords last for ever.
    pub fn homectl_args(&self) -> Vec<String> {
        if self.max_days == 0 {
            return Vec::new();
        }
        vec![
            format!("--password-change-max={}d", self.max_days),
            format!("--password-change-warn={}d", self.warn_days),
        ]
    }
}
