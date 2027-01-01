//! Contain utilities for locales

use crate::{
    Locale,
    context::{ENABLE_COOKIE, I18nContextOptions},
    cookie::read_locale_cookie,
    fetch_locale,
};

/// Same as `resolve_locale` but with some cookies options.
pub fn resolve_locale_with_options<L: Locale>(options: I18nContextOptions) -> L {
    let I18nContextOptions {
        enable_cookie,
        cookie_name,
        cookie_options,
        ssr_lang_header_getter,
    } = options;
    let lang_cookie = if ENABLE_COOKIE && enable_cookie {
        read_locale_cookie(&cookie_name, &cookie_options)
    } else {
        None
    };
    fetch_locale::resolve_locale(lang_cookie, ssr_lang_header_getter)
}

/// Resolve the locale.
///
/// This as the same behavior as calling `init_i18n_context().get_locale_untracked()`.
///
/// This function primary usage is to access a user locale in a server function, but is not constrained to it.
///
/// Here is the list of detection methods, sorted in priorities:
/// 1. The "lang" attribute is set on the `<html>` element in hydrate
/// 1. A cookie is present that contains a previously detected locale
/// 1. A locale can be matched based on the [`Accept-Language` header](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Accept-Language) in SSR
/// 1. A locale can be matched based on the [`navigator.languages` API](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/languages) in CSR
/// 1. As a last resort, the default locale is used.
///
/// *note*: this function does not take into account URL locale prefix when using `I18nRoute` (e.g. `/en/about`)
pub fn resolve_locale<L: Locale>() -> L {
    resolve_locale_with_options(Default::default())
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    leptos_i18n_macro::declare_locales! {
        path: crate,
        default: "en",
        locales: ["en", "fr"],
        en: {},
        fr: {},
    }

    use super::*;
    use crate::context::{CookieOptions, UseLocalesOptions};
    use std::sync::{Arc, Mutex};

    #[test]
    fn resolve_locale_reads_cookie_without_sending_set_cookie_or_requiring_owner() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let options = I18nContextOptions::default()
            .cookie_name("locale")
            .cookie_options(
                CookieOptions::default()
                    .ssr_cookies_header_getter(|| Some("locale=fr".to_owned()))
                    .ssr_set_cookie({
                        let sent = Arc::clone(&sent);
                        move |header: &str| sent.lock().unwrap().push(header.to_owned())
                    }),
            )
            .ssr_lang_header_getter(
                UseLocalesOptions::default().ssr_lang_header_getter(|| Some("en".to_owned())),
            );

        let expected = if cfg!(feature = "cookie") {
            i18n::Locale::fr
        } else {
            i18n::Locale::en
        };
        assert_eq!(
            resolve_locale_with_options::<i18n::Locale>(options),
            expected
        );
        assert!(sent.lock().unwrap().is_empty());
    }

    #[test]
    fn resolve_locale_falls_back_to_accept_language_when_cookie_disabled_or_absent() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let options = I18nContextOptions::default()
            .enable_cookie(false)
            .cookie_name("locale")
            .cookie_options(
                CookieOptions::default()
                    .ssr_cookies_header_getter(|| Some("locale=en".to_owned()))
                    .ssr_set_cookie({
                        let sent = Arc::clone(&sent);
                        move |header: &str| sent.lock().unwrap().push(header.to_owned())
                    }),
            )
            .ssr_lang_header_getter(
                UseLocalesOptions::default()
                    .ssr_lang_header_getter(|| Some("fr, en;q=0.8".to_owned())),
            );

        assert_eq!(
            resolve_locale_with_options::<i18n::Locale>(options),
            i18n::Locale::fr
        );
        assert!(sent.lock().unwrap().is_empty());
    }
}
