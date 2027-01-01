//! Access to the current request and response on the server.
//!
//! The server integrations expose both through the reactive context; the
//! `axum` and `actix` features select which one is read.

#[cfg(all(feature = "axum", feature = "actix"))]
compile_error!("only one of the features \"axum\" and \"actix\" can be enabled at a time");

#[cfg(any(feature = "axum", feature = "actix", test))]
fn join_header_values<'a>(
    values: impl Iterator<Item = &'a [u8]>,
    separator: &str,
) -> Option<String> {
    let mut joined = String::new();
    let mut any = false;
    for bytes in values {
        if any {
            joined.push_str(separator);
        }
        // Decode lossily so an unrelated cookie holding non-ASCII bytes does not
        // hide the ASCII locale cookie or language tag.
        joined.push_str(&String::from_utf8_lossy(bytes));
        any = true;
    }
    any.then_some(joined)
}

/// The combined value of all request headers named `name`, joined with `separator`
/// (RFC 9113 §8.2.3 uses `"; "` for `Cookie`, RFC 9110 §5.3 uses `", "` for list headers),
/// when the enabled integration provides the current request in the reactive context.
pub(crate) fn request_header(name: &str, separator: &str) -> Option<String> {
    #[cfg(feature = "axum")]
    {
        leptos::prelude::use_context::<http::request::Parts>().and_then(|parts| {
            join_header_values(
                parts.headers.get_all(name).iter().map(|v| v.as_bytes()),
                separator,
            )
        })
    }
    #[cfg(feature = "actix")]
    {
        leptos::prelude::use_context::<leptos_actix::Request>().and_then(|request| {
            join_header_values(
                request.headers().get_all(name).map(|v| v.as_bytes()),
                separator,
            )
        })
    }
    #[cfg(not(any(feature = "axum", feature = "actix")))]
    {
        let _ = separator;
        leptos::logging::warn!(
            "leptos_i18n cannot read the `{name}` request header: enable the `axum` or `actix` \
             feature, or provide the value through the context options"
        );
        None
    }
}

/// Appends a `Set-Cookie` header with the given value to the current response,
/// when the enabled integration provides the response options in the reactive context.
pub(crate) fn append_set_cookie(header: &str) {
    #[cfg(feature = "axum")]
    {
        let value = match http::HeaderValue::from_str(header) {
            Ok(value) => value,
            Err(err) => {
                leptos::logging::warn!(
                    "leptos_i18n could not set locale cookie: invalid header value ({err})"
                );
                return;
            }
        };
        if let Some(response) = leptos::prelude::use_context::<leptos_axum::ResponseOptions>() {
            response.append_header(http::header::SET_COOKIE, value);
        }
    }
    #[cfg(feature = "actix")]
    {
        use actix_web::http::header::{HeaderValue, SET_COOKIE};
        let value = match HeaderValue::from_str(header) {
            Ok(value) => value,
            Err(err) => {
                leptos::logging::warn!(
                    "leptos_i18n could not set locale cookie: invalid header value ({err})"
                );
                return;
            }
        };
        if let Some(response) = leptos::prelude::use_context::<leptos_actix::ResponseOptions>() {
            response.append_header(SET_COOKIE, value);
        }
    }
    #[cfg(not(any(feature = "axum", feature = "actix")))]
    {
        leptos::logging::warn!(
            "leptos_i18n cannot set the locale cookie `{header}`: enable the `axum` or `actix` \
             feature, or provide `ssr_set_cookie` through the cookie options"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_header_values_combines_multiple_headers_and_preserves_ascii_beside_non_ascii() {
        assert_eq!(join_header_values(std::iter::empty(), "; "), None);
        assert_eq!(
            join_header_values(
                [b"session=abc".as_slice(), b"i18n_pref_locale=fr"].into_iter(),
                "; "
            ),
            Some("session=abc; i18n_pref_locale=fr".to_owned())
        );
        assert_eq!(
            join_header_values([b"name=caf\xe9".as_slice(), b"locale=fr"].into_iter(), "; "),
            Some("name=caf\u{fffd}; locale=fr".to_owned())
        );
        assert_eq!(
            join_header_values([b"fr-CH".as_slice(), b"en;q=0.8"].into_iter(), ", "),
            Some("fr-CH, en;q=0.8".to_owned())
        );
    }

    #[cfg(feature = "axum")]
    #[test]
    fn axum_request_header_reads_all_cookie_and_accept_language_headers() {
        use leptos::prelude::*;

        Owner::new().with(|| {
            let mut req = http::Request::builder()
                .header("cookie", "session=abc")
                .header("cookie", "i18n_pref_locale=fr")
                .header("accept-language", "fr-CH")
                .header("accept-language", "en;q=0.8")
                .body(())
                .unwrap();
            req.headers_mut().append(
                "cookie",
                http::HeaderValue::from_bytes(b"note=caf\xe9").unwrap(),
            );
            let (parts, ()) = req.into_parts();
            provide_context(parts);

            assert_eq!(
                request_header("cookie", "; ").as_deref(),
                Some("session=abc; i18n_pref_locale=fr; note=caf\u{fffd}")
            );
            assert_eq!(
                request_header("accept-language", ", ").as_deref(),
                Some("fr-CH, en;q=0.8")
            );
            assert_eq!(request_header("x-missing", ", "), None);
        });
    }

    #[cfg(feature = "actix")]
    #[test]
    fn actix_request_header_reads_all_cookie_and_accept_language_headers() {
        use leptos::prelude::*;

        Owner::new().with(|| {
            let req = actix_web::test::TestRequest::default()
                .append_header(("cookie", "session=abc"))
                .append_header(("cookie", "i18n_pref_locale=fr"))
                .append_header(("accept-language", "fr-CH"))
                .append_header(("accept-language", "en;q=0.8"))
                .to_http_request();
            provide_context(leptos_actix::Request::new(&req));

            assert_eq!(
                request_header("cookie", "; ").as_deref(),
                Some("session=abc; i18n_pref_locale=fr")
            );
            assert_eq!(
                request_header("accept-language", ", ").as_deref(),
                Some("fr-CH, en;q=0.8")
            );
            assert_eq!(request_header("x-missing", ", "), None);
        });
    }
}
