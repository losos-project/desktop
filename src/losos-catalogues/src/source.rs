//! Where apps come from, and which guest runs them.

use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    FDroid,
    Izzy,
    Play,
    AppGallery,
    Winget,
    Homebrew,
    MacStore,
    IphoneStore,
    IpadStore,
    WatchStore,
    TvStore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    Android,
    Windows,
    Macos,
    Ios,
    Ipados,
    Watchos,
    Tvos,
}

impl Source {
    /// The sources with a list that can be downloaded whole.
    pub fn listed() -> [Self; 4] {
        [Self::FDroid, Self::Izzy, Self::Winget, Self::Homebrew]
    }

    /// The sources that are only asked, one search at a time.
    pub fn asked() -> [Self; 7] {
        [
            Self::Play,
            Self::AppGallery,
            Self::MacStore,
            Self::IphoneStore,
            Self::IpadStore,
            Self::WatchStore,
            Self::TvStore,
        ]
    }

    /// The name it has on the command line, in the catalogue and as the
    /// folder its list is in.
    pub fn key(self) -> &'static str {
        match self {
            Self::FDroid => "fdroid",
            Self::Izzy => "izzy",
            Self::Play => "play",
            Self::AppGallery => "appgallery",
            Self::Winget => "winget",
            Self::Homebrew => "homebrew",
            Self::MacStore => "mac-app-store",
            Self::IphoneStore => "iphone-app-store",
            Self::IpadStore => "ipad-app-store",
            Self::WatchStore => "watch-app-store",
            Self::TvStore => "tv-app-store",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::FDroid => "F-Droid",
            Self::Izzy => "IzzyOnDroid",
            Self::Play => "Google Play",
            Self::AppGallery => "AppGallery",
            Self::Winget => "winget",
            Self::Homebrew => "Homebrew",
            Self::MacStore => "Mac App Store",
            Self::IphoneStore => "iPhone App Store",
            Self::IpadStore => "iPad App Store",
            Self::WatchStore => "Apple Watch App Store",
            Self::TvStore => "Apple TV App Store",
        }
    }

    pub fn named(key: &str) -> Option<Self> {
        Self::asked()
            .into_iter()
            .chain(Self::listed())
            .find(|source| source.key() == key)
    }

    /// Whether this can be an app's name there. It goes into addresses and
    /// into the guests' commands.
    pub fn names(self, id: &str) -> bool {
        let safe = |c: char| match self {
            Self::FDroid | Self::Izzy | Self::Play => {
                c.is_ascii_alphanumeric() || matches!(c, '.' | '_')
            }
            Self::Winget => c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'),
            Self::Homebrew => c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '@' | '+'),
            // Huawei's own number for an app: C101459073.
            Self::AppGallery => c == 'C' || c.is_ascii_digit(),
            _ => c.is_ascii_digit(),
        };
        id.starts_with(char::is_alphanumeric) && id.chars().all(safe)
    }

    pub fn platform(self) -> Platform {
        match self {
            Self::FDroid | Self::Izzy | Self::Play | Self::AppGallery => Platform::Android,
            Self::Winget => Platform::Windows,
            Self::Homebrew | Self::MacStore => Platform::Macos,
            Self::IphoneStore => Platform::Ios,
            Self::IpadStore => Platform::Ipados,
            Self::WatchStore => Platform::Watchos,
            Self::TvStore => Platform::Tvos,
        }
    }
}

impl Platform {
    /// Its name in the catalogue.
    pub fn key(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Windows => "windows",
            Self::Macos => "macos",
            Self::Ios => "ios",
            Self::Ipados => "ipados",
            Self::Watchos => "watchos",
            Self::Tvos => "tvos",
        }
    }

    /// The command its app support has.
    pub fn command(self) -> &'static str {
        match self {
            Self::Android => "android-app-support",
            Self::Windows => "windows-app-support",
            Self::Macos => "macos-app-support",
            Self::Ios => "ios-app-support",
            Self::Ipados => "ipados-app-support",
            Self::Watchos => "watchos-app-support",
            Self::Tvos => "tvos-app-support",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Android => "Android",
            Self::Windows => "Windows",
            Self::Macos => "macOS",
            Self::Ios => "iOS",
            Self::Ipados => "iPadOS",
            Self::Watchos => "watchOS",
            Self::Tvos => "tvOS",
        })
    }
}
