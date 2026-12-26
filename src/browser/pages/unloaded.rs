//! The placeholder a tab shows in place of a page unloaded to free memory,
//! served at `retsurf:unloaded`: a blank page under the unloaded page's title,
//! over which [`crate::ui::unloaded`] draws the card. Its query names the page
//! and why it went, so a saved session restores the placeholder, not the page.
//! A hidden unloaded tab holds no page at all; its address is still the link.

use super::escape;
use ::url::Url;

/// The internal URL the placeholder lives at, before its query.
pub const UNLOADED_URL: &str = "retsurf:unloaded";

const URL_KEY: &str = "url";
const TITLE_KEY: &str = "title";
const REASON_KEY: &str = "reason";

/// Why a page was unloaded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    /// Unloaded out of view, not for want of memory; shown, it loads the page again.
    Idle,
    /// Free memory ran short.
    LowMemory,
    /// The system stalled while swapping.
    Pressure,
}

impl Reason {
    fn as_str(self) -> &'static str {
        match self {
            Reason::Idle => "idle",
            Reason::LowMemory => "low-memory",
            Reason::Pressure => "pressure",
        }
    }

    fn from_str(value: &str) -> Option<Self> {
        [Reason::Idle, Reason::LowMemory, Reason::Pressure]
            .into_iter()
            .find(|reason| reason.as_str() == value)
    }
}

/// The page a placeholder stands for.
#[derive(Clone, PartialEq, Debug)]
pub struct Unloaded {
    pub url: String,
    pub title: String,
    pub reason: Reason,
}

impl Unloaded {
    /// The placeholder's address.
    pub fn link(&self) -> String {
        let mut link = Url::parse(UNLOADED_URL).expect("UNLOADED_URL is a valid URL");
        link.query_pairs_mut()
            .append_pair(URL_KEY, &self.url)
            .append_pair(TITLE_KEY, &self.title)
            .append_pair(REASON_KEY, self.reason.as_str());
        link.into()
    }

    /// The page the placeholder at `link` stands for; `None` for any other
    /// address.
    pub fn parse(link: &str) -> Option<Self> {
        Self::from_url(&Url::parse(link).ok()?)
    }

    /// [`Self::parse`] for a parsed address.
    pub fn from_url(link: &Url) -> Option<Self> {
        if !is_unloaded(link) {
            return None;
        }
        let (mut url, mut title, mut reason) = (None, String::new(), None);
        for (key, value) in link.query_pairs() {
            match key.as_ref() {
                URL_KEY => url = Some(value.into_owned()),
                TITLE_KEY => title = value.into_owned(),
                REASON_KEY => reason = Reason::from_str(&value),
                _ => {}
            }
        }
        Some(Self {
            url: url?,
            title,
            reason: reason?,
        })
    }
}

pub fn is_unloaded(url: &Url) -> bool {
    url.scheme() == "retsurf" && url.path() == "unloaded"
}

/// The blank page behind the card, titled as the unloaded page was, else by
/// its address.
pub fn render(url: &Url) -> String {
    let title =
        Unloaded::from_url(url).map_or_else(String::new, |page| match page.title.is_empty() {
            true => page.url,
            false => page.title,
        });
    include_str!("assets/unloaded.html").replace("${title}", &escape(&title))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Unloaded {
        Unloaded {
            url: "https://www.reddit.com/r/a?b=c&d=e#f".to_string(),
            title: "Reddit & <friends>".to_string(),
            reason: Reason::Pressure,
        }
    }

    #[test]
    fn the_link_carries_the_page() {
        for reason in [Reason::Idle, Reason::LowMemory, Reason::Pressure] {
            let page = Unloaded { reason, ..page() };
            assert!(page.link().starts_with(UNLOADED_URL));
            assert_eq!(Unloaded::parse(&page.link()), Some(page));
        }
    }

    #[test]
    fn other_addresses_stand_for_nothing() {
        assert_eq!(Unloaded::parse("retsurf:home"), None);
        assert_eq!(
            Unloaded::parse("https://example.com/?url=x&reason=pressure"),
            None
        );
        assert_eq!(Unloaded::parse("retsurf:unloaded?reason=pressure"), None);
        assert_eq!(Unloaded::parse("retsurf:unloaded?url=x&reason=other"), None);
    }

    #[test]
    fn renders_the_title_escaped() {
        let link = Url::parse(&page().link()).expect("a link is a URL");
        assert!(render(&link).contains("<title>Reddit &amp; &lt;friends&gt;</title>"));
        let untitled = Unloaded {
            title: String::new(),
            ..page()
        };
        let link = Url::parse(&untitled.link()).expect("a link is a URL");
        assert!(render(&link).contains("<title>https://www.reddit.com/r/a?b=c&amp;d=e#f</title>"));
    }
}
