//! The blocked addresses of the setting `blacklisted`, and the page that they get.
//!
//! PHP Organizr checks the address of each request against the list and answers a listed
//! one with a page of its own, which shows the HTML of `blacklistedMessage`. Here the list
//! holds addresses and networks, the address is the one that [`resolve`] works out (so a
//! forwarding header counts only from a trusted proxy), and the message keeps only a safe
//! part of HTML (D-239).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};

use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use ipnet::IpNet;

use crate::client::{AddressSource, resolve};
use crate::state::AppState;

/// The addresses and networks of the setting `blacklisted`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockedAddresses(Vec<IpNet>);

/// An entry of the list that is neither an address nor a network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAnAddress(pub String);

impl BlockedAddresses {
    /// Reads a list of addresses and networks separated by commas, for example
    /// `203.0.113.7, 198.51.100.0/24`. Every entry must be one of them.
    ///
    /// # Errors
    ///
    /// The first entry that is neither an address nor a network.
    pub fn parse(list: &str) -> Result<Self, NotAnAddress> {
        entries(list)
            .map(|entry| network(entry).ok_or_else(|| NotAnAddress(entry.to_owned())))
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Reads the stored setting. An entry that is neither an address nor a network, such
    /// as a host name from PHP, is left out.
    pub fn from_setting(list: &str) -> Self {
        Self(entries(list).filter_map(network).collect())
    }

    /// Whether the list blocks nobody.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the list blocks the address.
    pub fn contains(&self, address: IpAddr) -> bool {
        let address = address.to_canonical();
        self.0.iter().any(|network| network.contains(&address))
    }
}

fn entries(list: &str) -> impl Iterator<Item = &str> {
    list.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
}

fn network(entry: &str) -> Option<IpNet> {
    entry
        .parse::<IpNet>()
        .or_else(|_| {
            entry
                .parse::<IpAddr>()
                .map(|address| IpNet::from(address.to_canonical()))
        })
        .ok()
}

/// Turns a blocked address away before anything else answers, the files of the web
/// interface included. Use it as a middleware around the whole application.
pub async fn refuse_blocked(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let settings = state.settings();
    let blocked = BlockedAddresses::from_setting(&settings.blacklisted);
    if blocked.is_empty() {
        return next.run(request).await;
    }
    // A request that did not arrive over a connection (a test, for example) has no peer.
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |info| info.0.ip());
    let client = resolve(peer, request.headers(), &state.trusted_proxies());
    if client.source == AddressSource::UnverifiedForwarding {
        warn_once_about_the_proxy(client.address);
    }
    if !blocked.contains(client.address) {
        return next.run(request).await;
    }
    tracing::debug!(
        address = %client.address,
        path = request.uri().path(),
        "a blocked address was turned away"
    );
    page(&settings.blacklisted_message)
}

/// Tells the administrator, once, that the block sees the address of a proxy.
fn warn_once_about_the_proxy(proxy: IpAddr) {
    static WARNED: AtomicBool = AtomicBool::new(false);
    if !WARNED.swap(true, Ordering::Relaxed) {
        tracing::warn!(
            %proxy,
            "Blacklisted IP's is set, but a request came through a proxy that is not trusted, \
             so the block sees the address of the proxy, not of the browser. Add the proxy to \
             ORGANIZR_TRUSTED_PROXIES."
        );
    }
}

/// The style of the page: plain, in the colors of the system.
const STYLE: &str = "body{margin:0;font:16px/1.5 system-ui,sans-serif;background:#f4f5f7;\
color:#1f2328}main{max-width:40rem;margin:15vh auto;padding:0 1.25rem}h1{font-size:1.5rem;\
margin:0 0 1rem}a{color:#0b57d0}@media (prefers-color-scheme:dark){body{background:#16181d;\
color:#e6e8eb}a{color:#8ab4f8}}";

/// The answer for a blocked address: `403` with a page that shows the message.
fn page(message: &str) -> Response {
    let html = format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Blacklisted</title><style>{STYLE}</style></head>\
         <body><main><h1>Blacklisted</h1><div>{}</div></main></body></html>",
        safe_message(message)
    );
    let mut response = Response::new(Body::from(html));
    *response.status_mut() = StatusCode::FORBIDDEN;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The elements that are kept, without attributes, except the address of a link.
const KEPT: [&str; 7] = ["a", "b", "strong", "i", "em", "p", "br"];

/// The elements that are dropped with everything in them.
const DROPPED: [&str; 14] = [
    "script", "style", "iframe", "frame", "frameset", "object", "embed", "template", "noscript",
    "noembed", "noframes", "textarea", "title", "xmp",
];

/// The safe part of the HTML of the message, as the page for a new password keeps it
/// (D-237): links to `https`, `http` and `mailto` addresses, bold, italic, paragraphs and
/// line breaks. The elements of [`DROPPED`] go with their content; any other element goes,
/// and its text stays. Text is escaped, so nothing else becomes markup.
pub fn safe_message(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    // The kept elements that are open; an empty name stands for a link that was left out.
    let mut open: Vec<&'static str> = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        push_text(&mut out, &rest[..start]);
        rest = &rest[start..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |end| &after[end + 3..]);
            continue;
        }
        let Some(end) = tag_end(rest) else {
            // A `<` that starts no tag is text.
            push_text(&mut out, rest);
            rest = "";
            break;
        };
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        let (closing, name, attributes) = read_tag(tag);
        if !closing && let Some(dropped) = DROPPED.iter().find(|dropped| **dropped == name) {
            rest = skip_to_closing(rest, dropped);
            continue;
        }
        let Some(kept) = KEPT.iter().find(|kept| **kept == name) else {
            continue;
        };
        match (closing, *kept) {
            (_, "br") => out.push_str("<br>"),
            (false, "a") => match link_address(attributes) {
                Some(address) => {
                    out.push_str("<a href=\"");
                    push_text(&mut out, &address);
                    out.push_str("\" rel=\"noopener noreferrer\">");
                    open.push("a");
                }
                None => open.push(""),
            },
            (false, kept) => {
                out.push('<');
                out.push_str(kept);
                out.push('>');
                open.push(kept);
            }
            (true, kept) => {
                let wanted = if kept == "a" { ["a", ""] } else { [kept, kept] };
                if let Some(place) = open.iter().rposition(|name| wanted.contains(name)) {
                    for name in open.drain(place..).rev() {
                        close(&mut out, name);
                    }
                }
            }
        }
    }
    push_text(&mut out, rest);
    for name in open.into_iter().rev() {
        close(&mut out, name);
    }
    out
}

fn close(out: &mut String, name: &str) {
    if !name.is_empty() {
        out.push_str("</");
        out.push_str(name);
        out.push('>');
    }
}

/// Where the tag that starts the text ends: the first `>` outside quotes. `None` when the
/// `<` starts no tag.
fn tag_end(text: &str) -> Option<usize> {
    let next = text[1..].chars().next()?;
    if !(next.is_ascii_alphabetic() || next == '/' || next == '!' || next == '?') {
        return None;
    }
    let mut quote = None;
    for (at, character) in text.char_indices().skip(1) {
        match (quote, character) {
            (None, '"' | '\'') => quote = Some(character),
            (Some(open), _) if open == character => quote = None,
            (None, '>') => return Some(at),
            _ => {}
        }
    }
    None
}

/// Whether a tag closes an element, its name in lower case, and its attributes.
fn read_tag(tag: &str) -> (bool, String, &str) {
    let (closing, tag) = tag
        .strip_prefix('/')
        .map_or((false, tag), |rest| (true, rest));
    let length = tag
        .find(|character: char| !character.is_ascii_alphanumeric())
        .unwrap_or(tag.len());
    (closing, tag[..length].to_ascii_lowercase(), &tag[length..])
}

/// The text after the closing tag of a dropped element, or nothing when it is not closed.
fn skip_to_closing<'a>(text: &'a str, name: &str) -> &'a str {
    let lower = text.to_ascii_lowercase();
    let closing = format!("</{name}");
    lower
        .find(&closing)
        .and_then(|at| text[at..].find('>').map(|end| &text[at + end + 1..]))
        .unwrap_or("")
}

/// The address of a link, when it is an `https`, `http` or `mailto` address.
fn link_address(attributes: &str) -> Option<String> {
    let mut rest = attributes;
    loop {
        rest = rest
            .trim_start_matches(|character: char| character.is_whitespace() || character == '/');
        if rest.is_empty() {
            return None;
        }
        let length = rest
            .find(|character: char| {
                character.is_whitespace() || character == '=' || character == '/'
            })
            .unwrap_or(rest.len());
        let name = rest[..length].to_ascii_lowercase();
        rest = rest[length..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let (found, remainder) = if let Some(quote @ ('"' | '\'')) = after.chars().next() {
                let inner = &after[1..];
                let end = inner.find(quote).unwrap_or(inner.len());
                (&inner[..end], inner.get(end + 1..).unwrap_or(""))
            } else {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                (&after[..end], &after[end..])
            };
            value = found;
            rest = remainder;
        }
        if name == "href" {
            let address = value.trim().replace("&amp;", "&");
            let lower = address.to_ascii_lowercase();
            let allowed = ["https://", "http://", "mailto:"]
                .iter()
                .any(|scheme| lower.starts_with(scheme));
            return allowed.then_some(address);
        }
    }
}

/// Writes text with the characters of markup escaped. An entity such as `&amp;` stays.
fn push_text(out: &mut String, text: &str) {
    for (at, character) in text.char_indices() {
        match character {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '&' if !starts_entity(&text[at + 1..]) => out.push_str("&amp;"),
            _ => out.push(character),
        }
    }
}

/// Whether the text after a `&` is the rest of an entity, such as `amp;` or `#39;`.
fn starts_entity(text: &str) -> bool {
    let length = text
        .find(|character: char| !(character.is_ascii_alphanumeric() || character == '#'))
        .unwrap_or(text.len());
    length > 0 && text[length..].starts_with(';')
}

#[cfg(test)]
mod tests {
    use super::{BlockedAddresses, NotAnAddress, safe_message};

    #[test]
    fn list_holds_addresses_and_networks_only() {
        let list = BlockedAddresses::parse(" 203.0.113.7, 198.51.100.0/24 ,2001:db8::/32,")
            .expect("the list is valid");
        for address in [
            "203.0.113.7",
            "198.51.100.255",
            "2001:db8::5",
            "::ffff:203.0.113.7",
        ] {
            assert!(
                list.contains(address.parse().expect("an address")),
                "{address}"
            );
        }
        for address in ["203.0.113.8", "198.51.101.0", "2001:db9::1"] {
            assert!(
                !list.contains(address.parse().expect("an address")),
                "{address}"
            );
        }
        assert_eq!(
            BlockedAddresses::parse("203.0.113.7, blocked.example.com"),
            Err(NotAnAddress("blocked.example.com".to_owned()))
        );
        assert!(BlockedAddresses::from_setting("blocked.example.com, ").is_empty());
        assert!(
            BlockedAddresses::parse("")
                .expect("empty is valid")
                .is_empty()
        );
    }

    #[test]
    fn message_keeps_the_safe_part_of_html() {
        for (html, safe) in [
            (
                "You have been blacklisted from this site.",
                "You have been blacklisted from this site.",
            ),
            ("<p>Go <B>away</B></p><br/>", "<p>Go <b>away</b></p><br>"),
            (
                "<em>a</em> <strong>b</strong> <i>c</i>",
                "<em>a</em> <strong>b</strong> <i>c</i>",
            ),
            (
                "<a href='https://example.com/?a=1&amp;b=2' onclick=x>why</a>",
                "<a href=\"https://example.com/?a=1&amp;b=2\" rel=\"noopener noreferrer\">why</a>",
            ),
            (
                "<a href=\"mailto:admin@example.com\">mail</a>",
                "<a href=\"mailto:admin@example.com\" rel=\"noopener noreferrer\">mail</a>",
            ),
            ("<a href=\"javascript:alert(1)\">x</a>", "x"),
            ("<a href=\"java&#115;cript:alert(1)\">x</a>", "x"),
            ("<a>no address</a>", "no address"),
            ("a<script>alert('<b>')</script>b", "ab"),
            ("a<STYLE>p{}</STYLE>b<iframe src=x></iframe>c", "abc"),
            ("<div class=x><span>kept text</span></div>", "kept text"),
            ("<img src=x onerror=alert(1)>", ""),
            ("<!-- note -->seen", "seen"),
            (
                "1 < 2 & 3 > 2 &amp; \"q\"",
                "1 &lt; 2 &amp; 3 &gt; 2 &amp; &quot;q&quot;",
            ),
            ("<b>open", "<b>open</b>"),
            ("</p>stray", "stray"),
            (
                "<a href=\"https://e.com\">x <b>y</a> z",
                "<a href=\"https://e.com\" rel=\"noopener noreferrer\">x <b>y</b></a> z",
            ),
            ("<p title=\"a>b\">t</p>", "<p>t</p>"),
            ("<script>never closed", ""),
        ] {
            assert_eq!(safe_message(html), safe, "{html}");
        }
    }
}
