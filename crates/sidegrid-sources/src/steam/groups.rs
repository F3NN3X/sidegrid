//! What is asked of Steam together, how often, and for which values.
use crate::host::Context;
use std::time::Duration;

const SECOND: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);

/// What is asked together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    Player,
    Level,
    Friends,
    Library,
    Owned,
    Reached,
    News,
}

pub(super) const GROUPS: [Group; 7] = [
    Group::Player,
    Group::Level,
    Group::Friends,
    Group::Library,
    Group::Owned,
    Group::Reached,
    Group::News,
];

impl Group {
    /// How often, as 1.x has it.
    pub fn every(self) -> Duration {
        match self {
            Self::Player => 3 * SECOND,
            Self::Friends => 15 * SECOND,
            Self::Library => 45 * SECOND,
            Self::Reached => MINUTE,
            Self::Owned => 10 * MINUTE,
            Self::Level => 15 * MINUTE,
            Self::News => 30 * MINUTE,
        }
    }

    /// The values that need it.
    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Player => &["steam.*"],
            Self::Level => &["steam.level"],
            Self::Friends => &[
                "steam.friends",
                "steam.faces",
                "steam.online",
                "steam.total",
                "steam.playing",
                "steam.friend",
                "steam.friend.game",
            ],
            // Also what says whether the profile shows what is played, and with that whether the sessions are all there is. And the last
            // game, which the achievements are of while none is played.
            Self::Library => &[
                "steam.recent.*",
                "steam.recent",
                "steam.most",
                "steam.session",
                "steam.average",
                "steam.today",
                "steam.game",
                "steam.status",
                "steam.banner",
                "steam.logo",
                "steam.poster",
                "steam.icon",
                "steam.played",
                "steam.news",
                "steam.unlocked",
                "steam.all",
                "steam.achievements",
                "steam.latest",
                "steam.latest.picture",
            ],
            Self::Owned => &[
                "steam.games",
                "steam.lifetime",
                "steam.played",
                "steam.icon",
            ],
            Self::Reached => &[
                "steam.unlocked",
                "steam.all",
                "steam.achievements",
                "steam.latest",
                "steam.latest.picture",
            ],
            Self::News => &["steam.news"],
        }
    }

    pub fn is_shown(self, context: &Context) -> bool {
        self.names().iter().any(|name| context.wanted(name))
    }
}
