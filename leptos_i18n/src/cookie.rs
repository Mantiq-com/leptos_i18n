//! The cookie that remembers the visitor's locale across page loads.

use leptos::prelude::*;
use std::sync::Arc;

use crate::Locale;

/// The [`SameSite`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#samesitesamesite-value)
/// attribute of the locale cookie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSite {
    /// The cookie is only sent with requests from the cookie's own site.
    Strict,
    /// The cookie is also sent when the visitor navigates to the site from elsewhere.
    Lax,
    /// The cookie is sent with every request, which browsers only allow with `Secure`.
    None,
}

impl SameSite {
    const fn as_str(self) -> &'static str {
        match self {
            SameSite::Strict => "Strict",
            SameSite::Lax => "Lax",
            SameSite::None => "None",
        }
    }
}

/// Options for the locale cookie.
///
/// By default the cookie lasts for the browser session and carries no
/// `Domain`, `Path`, `SameSite`, `Secure` or `HttpOnly` attribute.
pub struct CookieOptions {
    /// The [`Max-Age`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#max-agenumber)
    /// attribute in seconds. Default: `None`, the cookie lasts for the browser session.
    max_age: Option<i64>,
    /// Whether to set the [`HttpOnly`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#httponly)
    /// attribute. Default: `false`. A browser cannot read or write such a cookie,
    /// so the locale then only reaches the client through the server-rendered page.
    http_only: bool,
    /// Whether to set the [`Secure`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#secure)
    /// attribute. Default: `false`.
    secure: bool,
    /// The [`Domain`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#domaindomain-value)
    /// attribute. Default: `None`, the cookie applies to the current host only.
    domain: Option<String>,
    /// The [`Path`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#pathpath-value)
    /// attribute. Default: `None`, the browser derives it from the current URL.
    path: Option<String>,
    /// The [`SameSite`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#samesitesamesite-value)
    /// attribute. Default: `None`, the attribute is not set.
    same_site: Option<SameSite>,
    /// Returns the raw value of the `Cookie` request header on the server.
    ///
    /// The `axum` and `actix` features provide a default that reads the current
    /// request; without them the default returns `None`.
    #[cfg_attr(not(feature = "ssr"), allow(dead_code))]
    ssr_cookies_header_getter: Arc<dyn Fn() -> Option<String> + Send + Sync>,
    /// Appends a `Set-Cookie` header with the given value to the response on the server.
    ///
    /// The `axum` and `actix` features provide a default that writes to the
    /// current response; without them the default does nothing.
    #[cfg_attr(not(feature = "ssr"), allow(dead_code))]
    ssr_set_cookie: Arc<dyn Fn(&str) + Send + Sync>,
}

impl CookieOptions {
    /// The [`Max-Age`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#max-agenumber)
    /// attribute in seconds. Default: `None`, the cookie lasts for the browser session.
    pub fn max_age<OptionInnerType: Into<i64>>(
        self,
        value: impl Into<Option<OptionInnerType>>,
    ) -> Self {
        Self {
            max_age: value.into().map(Into::into),
            ..self
        }
    }

    /// Whether to set the [`HttpOnly`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#httponly)
    /// attribute. Default: `false`. A browser cannot read or write such a cookie,
    /// so the locale then only reaches the client through the server-rendered page.
    pub fn http_only(self, value: bool) -> Self {
        Self {
            http_only: value,
            ..self
        }
    }

    /// Whether to set the [`Secure`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#secure)
    /// attribute. Default: `false`.
    pub fn secure(self, value: bool) -> Self {
        Self {
            secure: value,
            ..self
        }
    }

    /// The [`Domain`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#domaindomain-value)
    /// attribute. Default: `None`, the cookie applies to the current host only.
    pub fn domain<OptionInnerType: Into<String>>(
        self,
        value: impl Into<Option<OptionInnerType>>,
    ) -> Self {
        Self {
            domain: value.into().map(Into::into),
            ..self
        }
    }

    /// The [`Path`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#pathpath-value)
    /// attribute. Default: `None`, the browser derives it from the current URL.
    pub fn path<OptionInnerType: Into<String>>(
        self,
        value: impl Into<Option<OptionInnerType>>,
    ) -> Self {
        Self {
            path: value.into().map(Into::into),
            ..self
        }
    }

    /// The [`SameSite`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Set-Cookie#samesitesamesite-value)
    /// attribute. Default: `None`, the attribute is not set.
    pub fn same_site<OptionInnerType: Into<SameSite>>(
        self,
        value: impl Into<Option<OptionInnerType>>,
    ) -> Self {
        Self {
            same_site: value.into().map(Into::into),
            ..self
        }
    }

    /// Returns the raw value of the `Cookie` request header on the server.
    ///
    /// The `axum` and `actix` features provide a default that reads the current
    /// request; without them the default returns `None`.
    pub fn ssr_cookies_header_getter(
        self,
        value: impl Fn() -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            ssr_cookies_header_getter: Arc::new(value),
            ..self
        }
    }

    /// Appends a `Set-Cookie` header with the given value to the response on the server.
    ///
    /// The `axum` and `actix` features provide a default that writes to the
    /// current response; without them the default does nothing.
    pub fn ssr_set_cookie(self, value: impl Fn(&str) + Send + Sync + 'static) -> Self {
        Self {
            ssr_set_cookie: Arc::new(value),
            ..self
        }
    }
}

impl Default for CookieOptions {
    fn default() -> Self {
        Self {
            max_age: None,
            http_only: false,
            secure: false,
            domain: None,
            path: None,
            same_site: None,
            ssr_cookies_header_getter: Arc::new(|| {
                #[cfg(feature = "ssr")]
                {
                    crate::server::request_header("cookie", "; ")
                }
                #[cfg(not(feature = "ssr"))]
                {
                    None
                }
            }),
            ssr_set_cookie: Arc::new(|header| {
                #[cfg(feature = "ssr")]
                {
                    crate::server::append_set_cookie(header);
                }
                #[cfg(not(feature = "ssr"))]
                {
                    let _ = header;
                }
            }),
        }
    }
}

/// Read the locale stored in the cookie `name` once without subscribing to
/// changes or writing a `Set-Cookie` response header.
pub(crate) fn read_locale_cookie<L: Locale>(name: &str, options: &CookieOptions) -> Option<L> {
    read_cookie(name, options).and_then(|value| L::from_str(&value).ok())
}

/// The locale stored in the cookie `name`, and a writer that keeps the cookie
/// in sync with the locale written to it.
///
/// On the server the cookie the request carried is sent back through a
/// `Set-Cookie` response header, so a `max_age` counts from the last render,
/// and every locale written during the render is sent as well. In the browser
/// the cookie is written through `document.cookie` after every change.
pub(crate) fn use_locale_cookie<L: Locale>(
    name: &str,
    options: CookieOptions,
) -> (Signal<Option<L>>, WriteSignal<Option<L>>) {
    let name = name.to_owned();
    let initial: Option<L> = read_locale_cookie(&name, &options);

    let (cookie, set_cookie) = signal(initial);

    // An `Effect` would run on another thread after the response headers may
    // already be sent, so write each change while the page is still rendering.
    #[cfg(feature = "ssr")]
    {
        let sent = std::sync::Mutex::new(None::<Option<&'static str>>);
        let effect = ImmediateEffect::new_isomorphic(move || {
            let value = cookie.get().map(|locale| locale.as_str());
            let mut sent = sent
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let changed = match *sent {
                // A request without the cookie gets no `Set-Cookie` until a locale is written.
                None => value.is_some(),
                Some(previous) => previous != value,
            };
            if changed {
                write_cookie(&name, value, &options);
                *sent = Some(value);
            }
        });
        on_cleanup(move || drop(effect));
    }

    #[cfg(not(feature = "ssr"))]
    Effect::new(move |_| {
        let value = cookie.get().map(|locale| locale.as_str());
        if read_cookie(&name, &options).as_deref() != value {
            write_cookie(&name, value, &options);
        }
    });

    (cookie.into(), set_cookie)
}

/// The raw value of the cookie `name`, from the request on the server and
/// from `document.cookie` in the browser.
fn read_cookie(name: &str, options: &CookieOptions) -> Option<String> {
    #[cfg(feature = "ssr")]
    let header = (options.ssr_cookies_header_getter)();
    #[cfg(not(feature = "ssr"))]
    let header = {
        let _ = options;
        html_document().cookie().ok()
    };
    cookie_value(&header?, name)
}

/// The value of the cookie `name` in a `Cookie` header or `document.cookie` string.
fn cookie_value(header: &str, name: &str) -> Option<String> {
    header
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _value)| *key == name)
        .map(|(_key, value)| value.to_owned())
}

fn is_valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| {
            b.is_ascii_graphic()
                && !matches!(
                    b,
                    b'(' | b')'
                        | b'<'
                        | b'>'
                        | b'@'
                        | b','
                        | b';'
                        | b':'
                        | b'\\'
                        | b'"'
                        | b'/'
                        | b'['
                        | b']'
                        | b'?'
                        | b'='
                        | b'{'
                        | b'}'
                )
        })
}

fn is_valid_cookie_attr_value(value: &str) -> bool {
    value
        .bytes()
        .all(|b| (0x20..0x7f).contains(&b) && b != b';')
}

fn write_cookie(name: &str, value: Option<&str>, options: &CookieOptions) {
    let Some(header) = set_cookie_header(name, value, options) else {
        leptos::logging::warn!(
            "leptos_i18n refused to write locale cookie with invalid name or attribute characters"
        );
        return;
    };
    #[cfg(feature = "ssr")]
    (options.ssr_set_cookie)(&header);
    #[cfg(not(feature = "ssr"))]
    {
        let _ = html_document().set_cookie(&header);
    }
}

/// The `Set-Cookie` value that stores `value` in the cookie `name`, or
/// expires the cookie when `value` is `None`.
fn set_cookie_header(name: &str, value: Option<&str>, options: &CookieOptions) -> Option<String> {
    if !is_valid_cookie_name(name) {
        return None;
    }
    if let Some(domain) = &options.domain
        && !is_valid_cookie_attr_value(domain)
    {
        return None;
    }
    if let Some(path) = &options.path
        && !is_valid_cookie_attr_value(path)
    {
        return None;
    }
    if let Some(val) = value
        && !is_valid_cookie_attr_value(val)
    {
        return None;
    }

    let mut header = format!("{name}={}", value.unwrap_or_default());
    match (value, options.max_age) {
        (None, _) => header.push_str("; Max-Age=0"),
        (Some(_), Some(max_age)) => header.push_str(&format!("; Max-Age={max_age}")),
        (Some(_), None) => {}
    }
    if let Some(domain) = &options.domain {
        header.push_str(&format!("; Domain={domain}"));
    }
    if let Some(path) = &options.path {
        header.push_str(&format!("; Path={path}"));
    }
    if let Some(same_site) = options.same_site {
        header.push_str(&format!("; SameSite={}", same_site.as_str()));
    }
    if options.secure {
        header.push_str("; Secure");
    }
    if options.http_only {
        header.push_str("; HttpOnly");
    }
    Some(header)
}

#[cfg(not(feature = "ssr"))]
fn html_document() -> web_sys::HtmlDocument {
    use wasm_bindgen::JsCast;
    document().unchecked_into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_cookie_header_carries_every_configured_attribute() {
        let options = CookieOptions::default()
            .max_age(3600)
            .domain("example.com")
            .path("/")
            .same_site(SameSite::Lax)
            .secure(true)
            .http_only(true);
        assert_eq!(
            set_cookie_header("locale", Some("fr"), &options).as_deref(),
            Some(
                "locale=fr; Max-Age=3600; Domain=example.com; Path=/; SameSite=Lax; Secure; HttpOnly"
            )
        );
    }

    #[test]
    fn set_cookie_header_expires_a_removed_cookie() {
        let options = CookieOptions::default().max_age(3600).path("/");
        assert_eq!(
            set_cookie_header("locale", None, &options).as_deref(),
            Some("locale=; Max-Age=0; Path=/")
        );
    }

    #[test]
    fn cookie_value_finds_the_named_pair_among_others() {
        let header = " theme=dark; locale=fr ;token=a=b";
        assert_eq!(cookie_value(header, "locale").as_deref(), Some("fr"));
        assert_eq!(cookie_value(header, "token").as_deref(), Some("a=b"));
        assert_eq!(cookie_value(header, "missing"), None);
        assert_eq!(cookie_value("", "locale"), None);
    }

    #[test]
    fn set_cookie_header_rejects_an_attribute_in_the_locale_value() {
        let header = set_cookie_header("locale", Some("fr; Max-Age=0"), &CookieOptions::default());
        assert!(header.is_none());
    }

    #[test]
    fn set_cookie_header_rejects_attribute_injection_and_control_chars() {
        let valid = CookieOptions::default().domain("example.com").path("/app");
        assert_eq!(
            set_cookie_header("locale", Some("fr"), &valid).as_deref(),
            Some("locale=fr; Domain=example.com; Path=/app")
        );
        assert_eq!(
            set_cookie_header("locale; Path=/", Some("fr"), &CookieOptions::default()),
            None
        );
        assert_eq!(
            set_cookie_header("", Some("fr"), &CookieOptions::default()),
            None
        );
        assert_eq!(
            set_cookie_header(
                "locale",
                Some("fr"),
                &CookieOptions::default().path("/app; Domain=other.example")
            ),
            None
        );
        assert_eq!(
            set_cookie_header(
                "locale",
                Some("fr"),
                &CookieOptions::default().domain("example.com\r\nSet-Cookie: evil=1")
            ),
            None
        );
    }

    #[cfg(feature = "ssr")]
    mod server {
        leptos_i18n_macro::declare_locales! {
            path: crate,
            default: "en",
            locales: ["en", "fr"],
            en: {},
            fr: {},
        }

        use super::super::{CookieOptions, use_locale_cookie};
        use i18n::Locale;
        use leptos::prelude::*;
        use std::sync::{Arc, Mutex};

        type SentCookies = Arc<Mutex<Vec<String>>>;

        /// Creates the cookie for a request carrying `request_cookie`, and returns
        /// its writer with the `Set-Cookie` values sent so far.
        fn render_cookie(
            request_cookie: Option<&'static str>,
        ) -> (Owner, WriteSignal<Option<Locale>>, SentCookies) {
            let owner = Owner::new();
            owner.set();
            let sent = Arc::new(Mutex::new(Vec::new()));
            let options = CookieOptions::default()
                .ssr_cookies_header_getter(move || request_cookie.map(str::to_owned))
                .ssr_set_cookie({
                    let sent = Arc::clone(&sent);
                    move |header: &str| sent.lock().unwrap().push(header.to_owned())
                });
            let (_cookie, set_cookie) = use_locale_cookie::<Locale>("locale", options);
            (owner, set_cookie, sent)
        }

        #[test]
        fn a_locale_set_during_the_render_is_sent_to_the_browser() {
            let (_owner, set_cookie, sent) = render_cookie(Some("locale=en"));
            set_cookie.set(Some(Locale::fr));
            assert_eq!(
                sent.lock().unwrap().last().map(String::as_str),
                Some("locale=fr")
            );
        }

        #[test]
        fn a_first_visit_without_a_locale_sends_no_cookie() {
            let (_owner, _set_cookie, sent) = render_cookie(None);
            assert!(sent.lock().unwrap().is_empty());
        }

        #[test]
        fn the_request_cookie_is_sent_back_once() {
            let (_owner, set_cookie, sent) = render_cookie(Some("locale=en"));
            set_cookie.set(Some(Locale::en));
            assert_eq!(*sent.lock().unwrap(), ["locale=en"]);
        }
    }
}
