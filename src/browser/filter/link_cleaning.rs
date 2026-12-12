//! Link cleaning: tracking parameters come off a document's address before
//! its request leaves. Servo cannot rewrite a navigation, so the load is
//! answered with a page that replaces itself with the clean address: the server
//! never sees the tracked one, and the session history keeps only the clean
//! entry. Gated by `[privacy] clean_links`.

use url::Url;

/// Query parameters that carry only tracking data on any site. Matched by exact
/// name.
const TRACKING_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "srsltid",
    "msclkid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "igshid",
    "epik",
    "yclid",
    "ysclid",
    "_openstat",
    "rb_clickid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "__hssc",
    "__hstc",
    "__hsfp",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "vero_id",
    "vero_conv",
    "wickedid",
    "__s",
    "ml_subscriber",
    "ml_subscriber_hash",
    "ss_email_id",
    "bsft_clkid",
    "bsft_uid",
    "bsft_eid",
    "bsft_mid",
    "gad_source",
    "gad_campaignid",
    "igsh",
    "mibextid",
    "fb_action_ids",
    "fb_action_types",
    "fb_ref",
    "fb_source",
    "rdt_cid",
    "ScCid",
    "ndclid",
    "irclickid",
    "_kx",
    "ck_subscriber_id",
    "_branch_match_id",
    "hsCtaTracking",
    "dm_i",
    "guce_referrer",
    "guce_referrer_sig",
    "oft_c",
    "oft_ck",
    "oft_d",
    "oft_id",
    "oft_ids",
    "oft_k",
    "oft_lk",
    "oft_sk",
];

/// Parameters that track on one site only, where elsewhere the same name may
/// carry content. A parameter ending in `*` matches by prefix.
const SITE_PARAMS: &[SiteParams] = &[
    site("youtube.com", &["si"]),
    site("youtu.be", &["si"]),
    site("spotify.com", &["si"]),
    site("x.com", &["s", "t", "ref_src", "ref_url"]),
    site("twitter.com", &["s", "t", "ref_src", "ref_url"]),
    site(
        "tiktok.com",
        &["_r", "_t", "is_from_webapp", "sender_device", "is_copy_url"],
    ),
    site("reddit.com", &["share_id", "rdt"]),
    site("linkedin.com", &["trk", "trackingId", "lipi", "rcm"]),
    site(
        "amazon.*",
        &[
            "ref",
            "ref_",
            "pd_rd_*",
            "pf_rd_*",
            "content-id",
            "crid",
            "qid",
            "sprefix",
            "sr",
            "dib",
            "dib_tag",
        ],
    ),
    site(
        "google.*",
        &[
            "ved", "ei", "sxsrf", "gs_lcrp", "gs_lp", "sca_esv", "sca_upv", "oq", "aqs", "iflsig",
            "uact", "sclient", "sourceid", "rlz",
        ],
    )
    .under("/search"),
];

/// Background of the built-in pages (`pages/assets/*.html`), so the stand-in does
/// not flash white on the way.
const BACKGROUND: &str = "#0d191e";

/// Longest label of the top-level suffix a `name.*` site ends in: country codes
/// and the short generic labels under them.
const MAX_SUFFIX_LABEL: usize = 3;

/// Tracking parameters of one site.
struct SiteParams {
    /// A domain, matched with its subdomains, or `name.*` for `name` under any
    /// top-level suffix.
    site: &'static str,
    /// The path prefix the parameters track under; empty for the whole site.
    path: &'static str,
    params: &'static [&'static str],
}

/// The parameters `params` tracking anywhere on `site`.
const fn site(site: &'static str, params: &'static [&'static str]) -> SiteParams {
    SiteParams {
        site,
        path: "",
        params,
    }
}

impl SiteParams {
    /// The same parameters, tracking under `path` only.
    const fn under(self, path: &'static str) -> Self {
        Self { path, ..self }
    }

    fn applies(&self, url: &Url) -> bool {
        let host = url.host_str().unwrap_or_default();
        url.path().starts_with(self.path) && on_site(host, self.site)
    }
}

/// Whether `host` belongs to `site`, written as in [`SiteParams::site`].
fn on_site(host: &str, site: &str) -> bool {
    let Some(name) = site.strip_suffix(".*") else {
        return host == site
            || host
                .strip_suffix(site)
                .is_some_and(|sub| sub.ends_with('.'));
    };
    let labels: Vec<&str> = host.split('.').collect();
    labels
        .iter()
        .rposition(|label| *label == name)
        .is_some_and(|i| {
            let suffix = &labels[i + 1..];
            matches!(suffix.len(), 1 | 2)
                && suffix.iter().all(|label| label.len() <= MAX_SUFFIX_LABEL)
        })
}

/// The address without its tracking parameters; `None` when it carries none.
/// The parameters kept stay as written, in their order.
pub fn clean(url: &Url) -> Option<Url> {
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let query = url.query()?;
    let site: Vec<&str> = SITE_PARAMS
        .iter()
        .filter(|rule| rule.applies(url))
        .flat_map(|rule| rule.params.iter().copied())
        .collect();
    let is_tracking = |pair: &str| {
        let name = pair.split_once('=').map_or(pair, |(name, _)| name);
        TRACKING_PARAMS.contains(&name) || site.iter().any(|pattern| pattern_matches(pattern, name))
    };
    let pairs = query.split('&');
    let total = pairs.clone().count();
    let kept: Vec<&str> = pairs.filter(|pair| !is_tracking(pair)).collect();
    if kept.len() == total {
        return None;
    }
    let mut clean = url.clone();
    let kept = kept.join("&");
    clean.set_query((!kept.is_empty()).then_some(kept.as_str()));
    Some(clean)
}

/// Whether the parameter `name` is the one `pattern` names.
fn pattern_matches(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => name == pattern,
    }
}

/// The response that stands in for a tracked document `url`: a page that
/// replaces itself with `clean` without sending the tracked address as referrer.
pub fn replacement(url: Url, clean: &Url) -> (servo::WebResourceResponse, Vec<u8>) {
    let target = serde_json::to_string(clean.as_str()).expect("a str always serializes to JSON");
    let html = format!(
        "<!DOCTYPE html><meta charset=\"utf-8\"><meta name=\"referrer\" content=\"no-referrer\">\
         <style>html{{background:{BACKGROUND}}}</style><script>location.replace({target})</script>"
    );
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("text/html; charset=utf-8"),
    );
    let response = servo::WebResourceResponse::new(url).headers(headers);
    (response, html.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(url: &str) -> Option<String> {
        clean(&Url::parse(url).unwrap()).map(String::from)
    }

    #[test]
    fn strips_trackers_and_keeps_the_rest_in_order() {
        assert_eq!(
            cleaned("https://a.example/p?id=7&fbclid=XYZ&page=2&gclid=1#top").as_deref(),
            Some("https://a.example/p?id=7&page=2#top")
        );
    }

    #[test]
    fn drops_the_query_when_only_trackers_were_in_it() {
        assert_eq!(
            cleaned("https://a.example/?fbclid=XYZ").as_deref(),
            Some("https://a.example/")
        );
    }

    #[test]
    fn leaves_clean_and_non_web_addresses_alone() {
        assert_eq!(cleaned("https://a.example/?utm_source=x&q=fbclid"), None);
        assert_eq!(cleaned("https://a.example/"), None);
        assert_eq!(cleaned("file:///tmp/a.html?fbclid=1"), None);
    }

    #[test]
    fn keeps_the_spelling_of_kept_parameters() {
        assert_eq!(
            cleaned("https://a.example/?q=a+b%2Fc&sig=%7E&msclkid=1").as_deref(),
            Some("https://a.example/?q=a+b%2Fc&sig=%7E")
        );
    }

    #[test]
    fn strips_site_parameters_on_their_site_only() {
        assert_eq!(
            cleaned("https://www.youtube.com/watch?v=abc&si=XYZ").as_deref(),
            Some("https://www.youtube.com/watch?v=abc")
        );
        assert_eq!(
            cleaned("https://youtu.be/abc?si=XYZ&t=42").as_deref(),
            Some("https://youtu.be/abc?t=42")
        );
        assert_eq!(cleaned("https://example.com/?si=1&s=2&t=3"), None);
        assert_eq!(cleaned("https://notyoutube.com/?si=1"), None);
        assert_eq!(
            cleaned("https://x.com/a/status/1?s=20&t=abc").as_deref(),
            Some("https://x.com/a/status/1")
        );
    }

    #[test]
    fn matches_country_domains_and_prefixes() {
        assert_eq!(
            cleaned("https://www.amazon.co.uk/dp/B0?th=1&pd_rd_w=a&pf_rd_r=b&ref_=c").as_deref(),
            Some("https://www.amazon.co.uk/dp/B0?th=1")
        );
        assert_eq!(cleaned("https://amazon.example.com/?ref=1"), None);
    }

    #[test]
    fn keeps_site_parameters_off_their_path() {
        assert_eq!(
            cleaned("https://www.google.de/search?q=servo&ved=1&ei=2").as_deref(),
            Some("https://www.google.de/search?q=servo")
        );
        assert_eq!(cleaned("https://www.google.com/maps?ei=2"), None);
    }

    #[test]
    fn matches_names_exactly() {
        assert_eq!(cleaned("https://a.example/?FBCLID=1&xfbclid=2"), None);
        assert_eq!(
            cleaned("https://a.example/?fbclid&a=1").as_deref(),
            Some("https://a.example/?a=1")
        );
    }
}
