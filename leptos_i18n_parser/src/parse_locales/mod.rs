use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap, btree_map::Entry},
    path::PathBuf,
    rc::Rc,
};

use icu_locale::LanguageIdentifier;
use locale::{BuildersKeys, BuildersKeysInner, DefaultTo, Locale, LocalesOrNamespaces};

pub mod cfg_file;
pub mod error;
pub mod files;
pub mod locale;
pub mod options;
pub mod parsed_value;
pub mod plurals;
pub mod ranges;
// pub mod warning;

use error::{Diagnostics, Error, Result};
// use warning::Warnings;

use crate::{
    parse_locales::{
        files::TranslationFiles,
        options::{Config, ParseOptions},
        parsed_value::ParsedValue,
    },
    utils::{Key, KeyPath, Location, UnwrapAt},
};

pub const VAR_COUNT_KEY: &str = "var_count";

fn get_manifest_dir() -> Result<PathBuf> {
    let path = std::env::var("CARGO_MANIFEST_DIR")
        .map(Into::into)
        .map_err(Error::CargoDirEnvNotPresent)?;

    Ok(path)
}

fn unwrap_manifest_dir(cargo_manifest_dir: Option<PathBuf>) -> Result<PathBuf> {
    match cargo_manifest_dir {
        Some(path) => Ok(path),
        None => get_manifest_dir(),
    }
}

pub struct RawParsedLocales {
    pub locales: LocalesOrNamespaces,
    pub foreign_keys_paths: ForeignKeysPaths,
    pub diag: Diagnostics,
    pub tracked_files: Vec<String>,
}

pub fn parse_locales_raw_with_files(
    files: &TranslationFiles,
    cfg: &Config,
) -> Result<RawParsedLocales> {
    let foreign_keys_paths = ForeignKeysPaths::new();

    let diag = Diagnostics::new();

    let locales = LocalesOrNamespaces::new(files, &foreign_keys_paths, &diag, cfg)?;

    let raw_parsed_locales = RawParsedLocales {
        locales,
        foreign_keys_paths,
        diag,
        tracked_files: vec![],
    };

    Ok(raw_parsed_locales)
}

pub fn parse_locales_raw(
    cargo_manifest_dir: Option<PathBuf>,
    cfg: &Config,
) -> Result<RawParsedLocales> {
    let mut cargo_manifest_dir = unwrap_manifest_dir(cargo_manifest_dir)?;

    let diag = Diagnostics::new();

    // let cfg_file = ConfigFile::new(&mut cargo_manifest_dir)?;

    let mut tracked_files = Vec::with_capacity(cfg.locales.len() * cfg.namespaces.len().max(1));

    let files =
        TranslationFiles::load_files(&mut cargo_manifest_dir, &diag, &mut tracked_files, cfg)?;

    let mut raw_parsed_locales = parse_locales_raw_with_files(&files, cfg)?;

    raw_parsed_locales.tracked_files = tracked_files;
    raw_parsed_locales.diag.extend(diag);

    Ok(raw_parsed_locales)
}

pub fn make_builder_keys(
    mut locales: LocalesOrNamespaces,
    cfg: &Config,
    _foreign_keys_paths: ForeignKeysPaths,
    diag: &Diagnostics,
) -> Result<BuildersKeys> {
    locales.merge_plurals(diag)?;

    locales.resolve_foreign_keys(&cfg.default_locale)?;

    check_locales(locales, &cfg.extensions, diag, &cfg.options)
}

pub struct ParsedLocales {
    pub cfg: Config,
    pub builder_keys: BuildersKeys,
    pub diag: Diagnostics,
    pub tracked_files: Option<Vec<String>>,
}

fn parse_locales_inner(raw_parsed_locales: RawParsedLocales, cfg: Config) -> Result<ParsedLocales> {
    let RawParsedLocales {
        locales,
        foreign_keys_paths,
        tracked_files,
        diag,
    } = raw_parsed_locales;

    let builder_keys = make_builder_keys(locales, &cfg, foreign_keys_paths, &diag)?;

    Ok(ParsedLocales {
        cfg,
        builder_keys,
        diag,
        tracked_files: Some(tracked_files),
    })
}

pub fn parse_locales_with_files(files: &TranslationFiles, cfg: Config) -> Result<ParsedLocales> {
    parse_locales_inner(parse_locales_raw_with_files(files, &cfg)?, cfg)
}

pub fn parse_locales(cargo_manifest_dir: Option<PathBuf>, cfg: Config) -> Result<ParsedLocales> {
    parse_locales_inner(parse_locales_raw(cargo_manifest_dir, &cfg)?, cfg)
}

fn check_locales(
    locales: LocalesOrNamespaces,
    extensions: &BTreeMap<Key, Key>,
    diag: &Diagnostics,
    options: &ParseOptions,
) -> Result<BuildersKeys> {
    match locales {
        LocalesOrNamespaces::NameSpaces(mut namespaces) => {
            let mut keys = BTreeMap::new();
            for namespace in &mut namespaces {
                let k = check_locales_inner(
                    &mut namespace.locales,
                    Some(namespace.key.clone()),
                    extensions,
                    diag,
                    options,
                )?;
                keys.insert(namespace.key.clone(), k);
            }
            Ok(BuildersKeys::NameSpaces { namespaces, keys })
        }
        LocalesOrNamespaces::Locales(mut locales) => {
            let keys = check_locales_inner(&mut locales, None, extensions, diag, options)?;
            Ok(BuildersKeys::Locales { locales, keys })
        }
    }
}

fn find_base_default(icu_locales: &BTreeMap<Key, icu_locale::Locale>, locale: &Key) -> Option<Key> {
    let icu_locale = icu_locales.get(locale).unwrap();

    // if just language, default to default.
    if icu_locale.extensions.is_empty()
        && icu_locale.id.variants.is_empty()
        && icu_locale.id.script.is_none()
        && icu_locale.id.region.is_none()
    {
        return None;
    }

    let mut looking_for = icu_locale::Locale {
        extensions: Default::default(),
        id: LanguageIdentifier {
            language: icu_locale.id.language,
            region: icu_locale.id.region,
            script: None,
            variants: Default::default(),
        },
    };

    // if has extensions, variants or script, find locale with same language and region but no script, variants nor extensions
    if !icu_locale.extensions.is_empty()
        || !icu_locale.id.variants.is_empty()
        || icu_locale.id.script.is_some()
    {
        for (key, loc) in icu_locales {
            if loc == &looking_for {
                return Some(key.clone());
            }
        }
    }

    // if not found, relax region bound
    looking_for.id.region = None;

    for (key, loc) in icu_locales {
        if loc == &looking_for {
            return Some(key.clone());
        }
    }

    None
}

fn get_locale_fallback(
    extensions: &BTreeMap<Key, Key>,
    icu_locales: &BTreeMap<Key, icu_locale::Locale>,
    default_locale: &Key,
    locale: &Key,
    suppress_key_warnings: bool,
) -> DefaultTo {
    extensions
        .get(locale)
        .cloned()
        // if some it has an explicit default
        // if none then try to find a base locale
        .or_else(|| find_base_default(icu_locales, locale))
        .map(DefaultTo::Explicit)
        // if neither, fallback to default locale.
        .unwrap_or_else(|| {
            if suppress_key_warnings {
                DefaultTo::Explicit(default_locale.clone())
            } else {
                DefaultTo::Implicit(default_locale.clone())
            }
        })
}

fn locales_to_icu(locales: &[Locale]) -> Result<BTreeMap<Key, icu_locale::Locale>> {
    locales
        .iter()
        .map(|locale| locale.top_locale_name.clone())
        .map(
            |locale| match icu_locale::Locale::try_from_str(&locale.name) {
                Ok(icu_locale) => Ok((locale, icu_locale)),
                Err(err) => Err(Error::InvalidLocale {
                    locale: locale.name,
                    err,
                }
                .into()),
            },
        )
        .collect()
}

fn check_locales_inner(
    locales: &mut [Locale],
    namespace: Option<Key>,
    extensions: &BTreeMap<Key, Key>,
    diag: &Diagnostics,
    options: &ParseOptions,
) -> Result<BuildersKeysInner> {
    let icu_locales = locales_to_icu(locales)?;
    let (default_locale, other_locales) =
        locales.split_first_mut().unwrap_at("check_locales_inner_1");
    let mut key_path = KeyPath::new(namespace);

    let mut string_indexer = StringIndexer::default();
    let mut default_keys =
        default_locale.make_builder_keys(&mut key_path, &mut string_indexer, diag)?;
    default_locale.strings = string_indexer.get_strings();
    default_locale.top_locale_string_count = default_locale.strings.len();

    for locale in other_locales {
        let top_locale = locale.top_locale_name.clone();

        let default_to = get_locale_fallback(
            extensions,
            &icu_locales,
            &default_locale.top_locale_name,
            &top_locale,
            options.suppress_key_warnings,
        );

        let mut string_indexer = StringIndexer::default();

        locale.merge(
            &mut default_keys,
            top_locale,
            &default_to,
            &mut key_path,
            &mut string_indexer,
            diag,
            options,
        )?;
        locale.strings = string_indexer.get_strings();
        locale.top_locale_string_count = locale.strings.len();
    }

    default_keys.propagate_string_count(locales);

    Ok(default_keys)
}

#[derive(Default)]
pub struct StringIndexer {
    current: HashMap<Rc<str>, usize>,
    acc: Vec<Rc<str>>,
}

impl StringIndexer {
    pub fn push_str(&mut self, s: &str) -> usize {
        if let Some(index) = self.current.get(s) {
            *index
        } else {
            let i = self.acc.len();
            let s: Rc<str> = Rc::from(s);
            self.acc.push(s.clone());
            self.current.insert(s, i);
            i
        }
    }

    pub fn get_strings(self) -> Vec<Rc<str>> {
        self.acc
    }
}

#[derive(Default, Debug)]
pub struct ForeignKeysPaths(RefCell<BTreeSet<Location>>);

impl ForeignKeysPaths {
    pub fn new() -> Self {
        Default::default()
    }

    pub fn push_path(&self, loc: Location) {
        self.0.borrow_mut().insert(loc);
    }

    pub fn into_inner(self) -> BTreeSet<Location> {
        self.0.into_inner()
    }
}

pub fn insert_with_collision_check(
    map: &mut BTreeMap<Key, ParsedValue>,
    key: Key,
    value: ParsedValue,
    top_locale: &Key,
    path: &KeyPath,
    diag: &Diagnostics,
) {
    match map.entry(key.clone()) {
        Entry::Vacant(vacant_entry) => {
            vacant_entry.insert(value);
        }
        Entry::Occupied(occupied_entry) => {
            // colliding keys
            let mut current_path = path.clone();
            current_path.path.push(key.clone());
            match (&value, occupied_entry.get()) {
                (ParsedValue::Plurals(p1), ParsedValue::Plurals(p2))
                    if p1.rule_type != p2.rule_type =>
                {
                    diag.emit_error(Error::ConflictingPluralRuleType {
                        loc: Location::new(top_locale.clone(), current_path),
                    });
                }
                (ParsedValue::Plurals(_), _) | (_, ParsedValue::Plurals(_))
                    if key.name == occupied_entry.key().name =>
                {
                    diag.emit_error(Error::PluralsAtNormalKey {
                        loc: Location::new(top_locale.clone(), current_path),
                    });
                }
                _ => {
                    let mut path = current_path.clone();
                    path.path.pop();
                    path.path.push(occupied_entry.key().clone());
                    diag.emit_error(Error::CollidingKeys {
                        loc1: Location::new(top_locale.clone(), current_path),
                        loc2: Location::new(top_locale.clone(), path),
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! make_icu_locale {
        ($val: literal) => {
            (Key::new($val).unwrap(), icu_locale::locale!($val))
        };
    }

    macro_rules! check_fallback {
        ($locales: ident, $val: literal) => {{
            let name = Key::new($val).unwrap();
            let found = find_base_default(&$locales, &name);
            assert!(found.is_none());
        }};
        ($locales: ident, $val: literal, $expected: literal) => {{
            let name = Key::new($val).unwrap();
            let expected = Key::new($expected).unwrap();
            let found = find_base_default(&$locales, &name).unwrap();
            assert_eq!(found, expected);
        }};
    }

    fn get_icu_locales() -> BTreeMap<Key, icu_locale::Locale> {
        BTreeMap::from_iter([
            // default
            make_icu_locale!("en"),
            // base
            make_icu_locale!("en"),
            make_icu_locale!("fr"),
            // base with region
            make_icu_locale!("en-US"),
            make_icu_locale!("fr-FR"),
            // locales with extension/script/variants
            make_icu_locale!("fr-FR-u-ca-buddhist"),
            make_icu_locale!("fr-u-ca-buddhist"),
            make_icu_locale!("en-Latn-US-Valencia"),
            make_icu_locale!("en-Latn-US-Valencia-u-ca-buddhist"),
            make_icu_locale!("en-Latn-US-u-ca-buddhist"),
            make_icu_locale!("en-Valencia"),
            make_icu_locale!("en-Latn"),
        ])
    }

    #[test]
    fn test_locale_defaulting() {
        // fr-FR-u-ca-buddhist => fr-FR => fr => en (default)
        // fr-u-ca-buddhist => fr => en (default)
        // fr-FR => fr => en (default)
        // fr => en (default)
        // en-Latn-US-Valencia => en-US => en
        // en-Latn-US-Valencia-u-ca-buddhist => en-US => en
        // en-Latn-US-u-ca-buddhist => en-US => en
        // en-Valencia => en
        // en-Latn => en
        // en => en
        let icu_locales = get_icu_locales();
        check_fallback!(icu_locales, "fr-FR-u-ca-buddhist", "fr-FR");
        check_fallback!(icu_locales, "fr-u-ca-buddhist", "fr");
        check_fallback!(icu_locales, "fr-FR", "fr");
        check_fallback!(icu_locales, "fr"); // default
        check_fallback!(icu_locales, "en-Latn-US-Valencia", "en-US");
        check_fallback!(icu_locales, "en-Latn-US-Valencia-u-ca-buddhist", "en-US");
        check_fallback!(icu_locales, "en-Latn-US-u-ca-buddhist", "en-US");
        check_fallback!(icu_locales, "en-Valencia", "en");
        check_fallback!(icu_locales, "en-Latn", "en");
        check_fallback!(icu_locales, "en-US", "en");
        check_fallback!(icu_locales, "en"); // default
    }

    #[test]
    fn defaulted_foreign_key_and_colliding_subkey_resolve_without_panic() {
        use super::files::LocaleFiles;
        use std::borrow::Cow;

        let cfg = Config::new("en").unwrap().add_locale("fr").unwrap();
        let files = TranslationFiles::Locales {
            locales: LocaleFiles {
                files: HashMap::from([
                    (
                        "en",
                        (
                            None,
                            Cow::Borrowed(
                                r#"{
                                    "target": "Hello {{ x }}",
                                    "arg_en": "World",
                                    "use_defaulted": "$t(target, {\"x\": \"$t(arg_en)\"})"
                                }"#,
                            ),
                        ),
                    ),
                    (
                        "fr",
                        (
                            None,
                            Cow::Borrowed(
                                r#"{
                                    "target": null,
                                    "arg_fr": "Monde",
                                    "use_defaulted": "$t(target, {\"x\": \"$t(arg_fr)\"})"
                                }"#,
                            ),
                        ),
                    ),
                ]),
            },
        };

        let parsed = parse_locales_with_files(&files, cfg).unwrap();
        assert!(
            parsed.diag.errors().is_empty(),
            "{:?}",
            parsed.diag.errors()
        );

        // Colliding subkey containing a foreign key must report CollidingKeys instead of panicking.
        let cfg_col = Config::new("en").unwrap();
        let files_col = TranslationFiles::Locales {
            locales: LocaleFiles {
                files: HashMap::from([(
                    "en",
                    (
                        None,
                        Cow::Borrowed(r#"{ "a_b": "plain", "a-b": { "nested": "$t(a_b)" } }"#),
                    ),
                )]),
            },
        };
        let parsed_col = parse_locales_with_files(&files_col, cfg_col).unwrap();
        assert!(
            parsed_col
                .diag
                .errors()
                .iter()
                .any(|e| matches!(e, Error::CollidingKeys { .. })),
            "expected CollidingKeys diagnostic, got {:?}",
            parsed_col.diag.errors()
        );
    }

    #[cfg(feature = "plurals")]
    #[test]
    fn foreign_key_inside_plural_resolves_without_panic() {
        use super::files::LocaleFiles;
        use std::borrow::Cow;

        let cfg = Config::new("en").unwrap().add_locale("fr").unwrap();
        let files = TranslationFiles::Locales {
            locales: LocaleFiles {
                files: HashMap::from([
                    (
                        "en",
                        (
                            None,
                            Cow::Borrowed(
                                r#"{
                                    "item": "apple",
                                    "basket_one": "1 $t(item)",
                                    "basket_other": "{{ count }} $t(item)s"
                                }"#,
                            ),
                        ),
                    ),
                    (
                        "fr",
                        (
                            None,
                            Cow::Borrowed(
                                r#"{
                                    "item": "pomme",
                                    "basket_one": "1 $t(item)",
                                    "basket_other": "{{ count }} $t(item)s"
                                }"#,
                            ),
                        ),
                    ),
                ]),
            },
        };

        let parsed = parse_locales_with_files(&files, cfg).unwrap();
        assert!(
            parsed.diag.errors().is_empty(),
            "{:?}",
            parsed.diag.errors()
        );
    }

    #[test]
    fn chained_foreign_keys_renamed_range_count_and_var_attributes_populate() {
        use super::files::LocaleFiles;
        use super::locale::LocaleValue;
        use super::parsed_value::{AttributeValue, Literal};
        use std::borrow::Cow;

        let cfg = Config::new("en").unwrap();
        let files = TranslationFiles::Locales {
            locales: LocaleFiles {
                files: HashMap::from([(
                    "en",
                    (
                        None,
                        Cow::Borrowed(
                            r#"{
                                "greet": "Hello {{ name }}",
                                "greet_alias": "$t(greet)",
                                "greet_world": "$t(greet_alias, {\"name\": \"World\"})",
                                "ranged": [
                                    ["none", 0],
                                    ["many {{ count }}"]
                                ],
                                "ranged_renamed": "$t(ranged, {\"count\": \"{{ n }}\"})",
                                "ranged_zero": "$t(ranged_renamed, {\"n\": 0})",
                                "link": "<a href={{ url }}>open</a>",
                                "link_var": "$t(link, {\"url\": \"{{ target }}\"})",
                                "base_url": "https://example.test",
                                "link_fk": "$t(link, {\"url\": \"$t(base_url)\"})"
                            }"#,
                        ),
                    ),
                )]),
            },
        };

        let parsed = parse_locales_with_files(&files, cfg).unwrap();
        assert!(
            parsed.diag.errors().is_empty(),
            "{:?}",
            parsed.diag.errors()
        );

        let BuildersKeys::Locales { locales, keys } = parsed.builder_keys else {
            panic!("expected Locales");
        };
        let en = &locales[0];

        assert_eq!(
            en.keys.get(&Key::new("greet_world").unwrap()),
            Some(&ParsedValue::Literal(Literal::String(
                "Hello World".to_string(),
                en.strings
                    .iter()
                    .position(|s| s.as_ref() == "Hello World")
                    .expect("Hello World indexed")
            )))
        );
        assert_eq!(
            en.keys.get(&Key::new("ranged_zero").unwrap()),
            Some(&ParsedValue::Literal(Literal::String(
                "none".to_string(),
                en.strings
                    .iter()
                    .position(|s| s.as_ref() == "none")
                    .expect("none indexed")
            )))
        );
        let var_target = Key::new("var_target").unwrap();
        assert!(matches!(
            keys.0.get(&Key::new("link_var").unwrap()),
            Some(LocaleValue::Value {
                value: super::locale::InterpolOrLit::Interpol(k),
                ..
            }) if k.iter_vars().any(|(v, _)| v == var_target)
        ));
        let Some(ParsedValue::Component { attributes, .. }) =
            en.keys.get(&Key::new("link_fk").unwrap())
        else {
            panic!("expected Component for link_fk");
        };
        assert!(matches!(
            attributes.0.as_slice(),
            [attr]
                if attr.key == "href"
                    && matches!(
                        &attr.value,
                        Some(AttributeValue::Literal(Literal::String(s, _)))
                            if s == "https://example.test"
                    )
        ));
    }

    #[cfg(feature = "format_nums")]
    #[test]
    fn foreign_key_rejects_formatted_attribute_arguments() {
        use super::files::LocaleFiles;
        use std::borrow::Cow;

        let cfg = Config::new("en").unwrap();
        let files = TranslationFiles::Locales {
            locales: LocaleFiles {
                files: HashMap::from([(
                    "en",
                    (
                        None,
                        Cow::Borrowed(
                            r#"{
                                "link": "<a href={{ url }}>open</a>",
                                "formatted": "$t(link, {\"url\": \"{{ target, number }}\"})"
                            }"#,
                        ),
                    ),
                )]),
            },
        };

        assert!(matches!(
            parse_locales_with_files(&files, cfg).map_err(|e| e.into_inner()),
            Err(Error::InvalidForeignKeyArgForAttribute { .. })
        ));
    }

    #[cfg(feature = "plurals")]
    #[test]
    fn chained_foreign_key_populates_renamed_plural_count() {
        use super::files::LocaleFiles;
        use super::parsed_value::Literal;
        use std::borrow::Cow;

        let cfg = Config::new("en").unwrap();
        let files = TranslationFiles::Locales {
            locales: LocaleFiles {
                files: HashMap::from([(
                    "en",
                    (
                        None,
                        Cow::Borrowed(
                            r#"{
                                "items_one": "1 item",
                                "items_other": "{{ count }} items",
                                "items_n": "$t(items, {\"count\": \"{{ n }}\"})",
                                "single_item": "$t(items_n, {\"n\": 1})"
                            }"#,
                        ),
                    ),
                )]),
            },
        };

        let parsed = parse_locales_with_files(&files, cfg).unwrap();
        assert!(
            parsed.diag.errors().is_empty(),
            "{:?}",
            parsed.diag.errors()
        );
        let BuildersKeys::Locales { locales, .. } = parsed.builder_keys else {
            panic!("expected Locales");
        };
        let en = &locales[0];
        assert!(matches!(
            en.keys.get(&Key::new("single_item").unwrap()),
            Some(ParsedValue::Literal(Literal::String(s, _))) if s == "1 item"
        ));
    }

    #[test]
    fn interpolation_keys_iter_keys_includes_self_closing_components() {
        use super::files::LocaleFiles;
        use super::locale::LocaleValue;
        use std::borrow::Cow;

        let cfg = Config::new("en").unwrap();
        let files = TranslationFiles::Locales {
            locales: LocaleFiles {
                files: HashMap::from([(
                    "en",
                    (
                        None,
                        Cow::Borrowed(r#"{ "msg": "<wrap><icon /> {{ name }}</wrap><icon />" }"#),
                    ),
                )]),
            },
        };

        let parsed = parse_locales_with_files(&files, cfg).unwrap();
        assert!(
            parsed.diag.errors().is_empty(),
            "{:?}",
            parsed.diag.errors()
        );
        let BuildersKeys::Locales { keys, .. } = parsed.builder_keys else {
            panic!("expected Locales");
        };
        let Some(LocaleValue::Value {
            value: super::locale::InterpolOrLit::Interpol(interp),
            ..
        }) = keys.0.get(&Key::new("msg").unwrap())
        else {
            panic!("expected Interpol for msg");
        };
        let all_keys: Vec<_> = interp.iter_keys().cloned().collect();
        assert!(all_keys.contains(&Key::new("comp_wrap").unwrap()));
        assert!(all_keys.contains(&Key::new("comp_icon").unwrap()));
        assert!(all_keys.contains(&Key::new("var_name").unwrap()));
    }

    #[test]
    fn range_validation_empty_typed_uncovered_fk_and_duplicate_value_field() {
        use super::files::LocaleFiles;
        use std::borrow::Cow;

        let parse_en = |json: &'static str| {
            let cfg = Config::new("en").unwrap();
            let files = TranslationFiles::Locales {
                locales: LocaleFiles {
                    files: HashMap::from([("en", (None, Cow::Borrowed(json)))]),
                },
            };
            parse_locales_with_files(&files, cfg)
        };

        // Empty typed range `["i32"]` must return an error instead of an empty Ranges node.
        assert!(parse_en(r#"{ "r": ["i32"] }"#).is_err());

        // Non-trailing fallback expressed as a sequence (`[1, "_"]`) must be flattened and rejected.
        assert!(parse_en(r#"{ "r": [["a", 1, "_"], ["b", 2]] }"#).is_err());
        assert!(parse_en(r#"{ "r": [["a", 1, [2, "_"]], ["b", 3]] }"#).is_err());

        // Foreign key count not covered by an integer range must return InvalidCountArg, not panic.
        let err = parse_en(r#"{ "r": [["zero", 0], ["one", 1]], "u": "$t(r, {\"count\": 5})" }"#)
            .err()
            .expect("expected InvalidCountArg")
            .into_inner();
        assert!(matches!(err, Error::InvalidCountArg { .. }), "got {err:?}");
        assert!(err.to_string().contains("match"), "{err}");

        // Duplicate `value` field in a range object should report `"value"`, not `"count"`.
        let dup_err = parse_en(r#"{ "r": [{"count": 0, "value": "a", "value": "b"}] }"#)
            .err()
            .expect("expected duplicate field error")
            .to_string();
        assert!(
            dup_err.contains("duplicate field `value`"),
            "unexpected error message: {dup_err}"
        );
    }

    #[test]
    fn config_file_unknown_fields_implicit_default_inherit_dedup_ns_and_raw_keys() {
        use super::cfg_file::ConfigFile;
        use super::files::LocaleFiles;
        use std::borrow::Cow;

        // Unknown fields are ignored via IgnoredAny, and `inherits` can target implicit `default`.
        let cfg_file: ConfigFile = toml::de::from_str(
            r#"
            default = "en"
            locales = ["fr"]
            extra_ignored = { nested = [1, 2, 3] }
            inherits = { fr = "en" }
            "#,
        )
        .expect("ConfigFile should ignore unknown fields and accept implicit default in inherits");
        assert_eq!(cfg_file.extensions.len(), 1);
        let cfg: Config = cfg_file.into();
        assert_eq!(cfg.locales.first(), Some(&cfg.default_locale));
        assert!(cfg.locales.contains(&Key::new("fr").unwrap()));

        // Duplicate namespaces are deduplicated on Config builder.
        let cfg = Config::new("en")
            .unwrap()
            .add_namespace("common")
            .unwrap()
            .add_namespace("common")
            .unwrap();
        assert_eq!(cfg.namespaces.len(), 1);

        // Raw identifier `r#foo` collides with `foo` as they resolve to the same Rust ident.
        assert_eq!(Key::new("foo").unwrap(), Key::new("r#foo").unwrap());

        // `Error::LocaleFileDeser` formats without `Some(...)` or `None`.
        let err_none = parse_locales_with_files(
            &TranslationFiles::Locales {
                locales: LocaleFiles {
                    files: HashMap::from([("en", (None, Cow::Borrowed("{ invalid")))]),
                },
            },
            Config::new("en").unwrap(),
        )
        .err()
        .unwrap()
        .to_string();
        assert!(
            err_none.starts_with("Parsing of locale file failed:"),
            "unexpected message: {err_none}"
        );

        let err_some = parse_locales_with_files(
            &TranslationFiles::Locales {
                locales: LocaleFiles {
                    files: HashMap::from([(
                        "en",
                        (
                            Some(PathBuf::from("locales/en.json")),
                            Cow::Borrowed("{ invalid"),
                        ),
                    )]),
                },
            },
            Config::new("en").unwrap(),
        )
        .err()
        .unwrap()
        .to_string();
        assert!(
            err_some.starts_with("Parsing of file \"locales/en.json\" failed:"),
            "unexpected message: {err_some}"
        );
    }

    #[cfg(feature = "format_currency")]
    #[test]
    fn formatter_empty_trailing_args_and_invalid_arg_stops_build() {
        use super::files::LocaleFiles;
        use std::borrow::Cow;

        // Empty `()` and trailing `;` in formatter arguments are accepted.
        let parsed = parse_locales_with_files(
            &TranslationFiles::Locales {
                locales: LocaleFiles {
                    files: HashMap::from([(
                        "en",
                        (
                            None,
                            Cow::Borrowed(
                                r#"{
                                    "a": "{{ n, number() }}",
                                    "b": "{{ n, number(grouping_strategy: auto;) }}"
                                }"#,
                            ),
                        ),
                    )]),
                },
            },
            Config::new("en").unwrap(),
        )
        .unwrap();
        assert!(
            parsed.diag.errors().is_empty(),
            "{:?}",
            parsed.diag.errors()
        );

        // Invalid `currency_code` argument emits InvalidFormatterArg and does not also emit
        // a secondary InvalidFormatter error from calling `build` on a broken builder.
        let parsed_err = parse_locales_with_files(
            &TranslationFiles::Locales {
                locales: LocaleFiles {
                    files: HashMap::from([(
                        "en",
                        (
                            None,
                            Cow::Borrowed(
                                r#"{ "p": "{{ n, currency(currency_code: TOOLONG) }}" }"#,
                            ),
                        ),
                    )]),
                },
            },
            Config::new("en").unwrap(),
        )
        .unwrap();
        let errors = parsed_err.diag.errors();
        assert_eq!(errors.len(), 1, "expected exactly 1 error, got {errors:?}");
        assert!(matches!(errors[0], Error::InvalidFormatterArg { .. }));
    }
}
