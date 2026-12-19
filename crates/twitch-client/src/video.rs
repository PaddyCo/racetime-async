use chrono::{DateTime, TimeDelta, Utc};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Video {
    id: String,
    pub created_at: DateTime<Utc>,
    /// Like `3h8m33s`.
    duration: String,
}

/// A moment in a past broadcast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VodLink {
    pub url: String,
}

impl Video {
    /// A link to `moment`, if it was broadcast in this video.
    pub fn link_to(&self, moment: DateTime<Utc>) -> Option<VodLink> {
        let offset = moment - self.created_at;
        let length = parse_duration(&self.duration)?;
        let is_id = !self.id.is_empty() && self.id.bytes().all(|b| b.is_ascii_digit());
        if !is_id || offset < TimeDelta::zero() || offset >= length {
            return None;
        }
        let seconds = offset.num_seconds();
        let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        Some(VodLink {
            url: format!("https://www.twitch.tv/videos/{}?t={h}h{m}m{s}s", self.id),
        })
    }
}

fn parse_duration(text: &str) -> Option<TimeDelta> {
    let mut seconds: i64 = 0;
    let mut rest = text;
    while !rest.is_empty() {
        let (number, tail) = rest.split_at(rest.find(|c: char| !c.is_ascii_digit())?);
        let unit = match tail.chars().next()? {
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return None,
        };
        seconds = seconds.checked_add(number.parse::<i64>().ok()?.checked_mul(unit)?)?;
        rest = &tail[1..];
    }
    TimeDelta::try_seconds(seconds)
}

/// The login name in a channel address like `https://www.twitch.tv/Ada`.
pub fn login_from_channel(channel: &str) -> Option<String> {
    let (_, path) = channel.split_once("twitch.tv/")?;
    let login = path.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    // One bad name makes Twitch reject a whole request.
    let valid = (1..=25).contains(&login.len())
        && login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    valid.then_some(login)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn links_to_moments_inside_the_broadcast() {
        let video = Video {
            id: "123".into(),
            created_at: at("2026-12-19T10:00:00Z"),
            duration: "2h0m5s".into(),
        };
        let url = |moment| video.link_to(at(moment)).map(|link| link.url);
        assert_eq!(
            url("2026-12-19T11:02:03.900Z").unwrap(),
            "https://www.twitch.tv/videos/123?t=1h2m3s"
        );
        assert!(url("2026-12-19T10:00:00Z").is_some());
        assert_eq!(url("2026-12-19T09:59:59Z"), None);
        assert!(url("2026-12-19T12:00:04Z").is_some());
        assert_eq!(url("2026-12-19T12:00:05Z"), None);
    }

    #[test]
    fn parses_durations() {
        let seconds = |text| parse_duration(text).map(|d| d.num_seconds());
        assert_eq!(seconds("3m21s"), Some(201));
        assert_eq!(seconds("30h0m1s"), Some(108_001));
        for bad in ["12", "h", "1x", "1é", "99999999999999999h"] {
            assert_eq!(seconds(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_channel_addresses() {
        let login = |channel| login_from_channel(channel);
        assert_eq!(
            login("https://www.twitch.tv/Ada_1").as_deref(),
            Some("ada_1")
        );
        assert_eq!(
            login("https://twitch.tv/ada/videos").as_deref(),
            Some("ada")
        );
        for bad in [
            "",
            "ada",
            "https://www.twitch.tv/",
            "https://www.twitch.tv/a-b",
        ] {
            assert_eq!(login(bad), None, "{bad}");
        }
    }
}
