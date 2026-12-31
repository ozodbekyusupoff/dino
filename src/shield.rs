//! Hosts that only serve ads and trackers. A short list on purpose: it holds the ones most sites use.
use std::{collections::HashSet, sync::OnceLock};

const HOSTS: &str = include_str!("hosts.txt");
pub fn hosts() -> impl Iterator<Item = &'static str> { HOSTS.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) }
/// `host` itself or any host above it is on the list.
pub fn listed(host: &str) -> bool {
    static SET: OnceLock<HashSet<&str>> = OnceLock::new();
    let set = SET.get_or_init(|| hosts().collect());
    let host = host.to_ascii_lowercase();
    let mut h = host.as_str();
    loop { if set.contains(h) { return true } match h.split_once('.') { Some((_, r)) => h = r, None => return false } }
}
pub fn host(url: &str) -> String { url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default() }
/// Ads are what one site loads from another; the listed host's own pages stay open.
pub fn blocks(url: &str, page: &str) -> bool { let h = host(url); listed(&h) && !{ let p = host(page); p == h || p.ends_with(&format!(".{h}")) || h.ends_with(&format!(".{p}")) && !p.is_empty() } }
/// The same list as WebKit's content rules.
pub fn rules() -> String {
    let l: Vec<_> = hosts().map(|h| serde_json::json!({ "trigger": { "url-filter": format!("^https?://([^/:]+\\.)?{}[/:]", h.replace('.', "\\.")), "load-type": ["third-party"] }, "action": { "type": "block" } })).collect();
    serde_json::json!(l).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_other_sites_ads_are_blocked() {
        assert!(blocks("https://stats.g.doubleclick.net/dc.js", "https://news.uz/"));
        assert!(!blocks("https://notdoubleclick.net/x.js", "https://news.uz/"));
        assert!(!blocks("https://cdn.news.uz/app.js", "https://news.uz/"));
        assert!(!blocks("https://www.hotjar.com/a.js", "https://hotjar.com/"));
        assert!(!blocks("https://a.uz/?u=https://doubleclick.net/", "https://news.uz/"));
    }
    #[test]
    fn the_list_is_clean() { for h in hosts() { assert!(h.contains('.') && h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-'), "{h}"); } }
}
