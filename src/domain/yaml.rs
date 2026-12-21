//! Reading YAML, the same way for frontmatter and for `.renga.yml`.

use anyhow::Result;
use serde::de::DeserializeOwned;
use serde_saphyr::{DuplicateKeyPolicy, UserMessageFormatter};

/// Parse `text` as a single YAML document into `T`, the way renga reads
/// frontmatter and `.renga.yml`.
///
/// The Rust type serves as the schema: a plain scalar such as `1.0` or `yes`
/// becomes a string where `T` expects one. An empty value becomes an empty
/// string, list, or mapping where `T` expects one, and `None` for an
/// `Option`. A written `~` or `null` becomes that text where `T` expects a
/// string, `None` for an `Option`, and is an error where `T` expects a list
/// or mapping. In addition:
///
/// - Only `true` and `false` (in any of their three spellings) are booleans,
///   as in YAML 1.2. `yes` and `on` are not.
/// - A `<<` key is an ordinary key, not a merge of another mapping.
/// - A key repeated in a mapping is an error only where `T` names that key
///   as a field; a map such as `HashMap` keeps the last value. Use
///   [`from_yaml_without_repeated_keys`] to reject every repeated key.
/// - Input beyond the parser's default limits, such as nesting deeper than
///   64 levels or aliases that expand into too many nodes, is an error.
///
/// An error message says what is wrong and, usually, where, as a line and
/// column counted within `text`; a field repeated in a struct is named
/// without a location. The caller says which file it is about.
///
/// These rules match how renga read YAML before it moved to `serde-saphyr`
/// (with `serde_yaml`), so existing files read the same.
pub(crate) fn from_yaml<T: DeserializeOwned>(text: &str) -> Result<T> {
    parse(text, DuplicateKeyPolicy::PassThrough)
}

/// Like [`from_yaml`], but any key repeated in a mapping is an error.
pub(crate) fn from_yaml_without_repeated_keys<T: DeserializeOwned>(text: &str) -> Result<T> {
    parse(text, DuplicateKeyPolicy::Error)
}

fn parse<T: DeserializeOwned>(text: &str, duplicate_keys: DuplicateKeyPolicy) -> Result<T> {
    let options = serde_saphyr::options! {
        strict_booleans: true,
        // An empty value or `~` where a string is expected is text.
        null_as_string: true,
        merge_keys: serde_saphyr::MergeKeyPolicy::AsOrdinary,
        // `.inf` and `.nan` are valid YAML, even where renga ignores them.
        non_finite_float_policy: serde_saphyr::NonFiniteFloatPolicy::PassThrough,
        // `1_0` is not the number 10.
        allow_numeric_underscores: false,
        duplicate_keys: duplicate_keys,
        with_snippet: false,
    };
    serde_saphyr::from_str_with_options(text, options)
        .map_err(|e| anyhow::anyhow!(e.render_with_formatter(&UserMessageFormatter)))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde::{de::IgnoredAny, Deserialize};

    use super::*;

    #[derive(Debug, Deserialize)]
    struct Flags {
        dir: Option<bool>,
        area: Option<String>,
    }

    #[test]
    fn yes_is_not_a_boolean() {
        assert!(from_yaml::<Flags>("dir: yes").is_err());
        assert_eq!(from_yaml::<Flags>("dir: true").unwrap().dir, Some(true));
    }

    #[test]
    fn a_plain_scalar_is_a_string_where_a_string_is_expected() {
        let flags: Flags = from_yaml("area: 1.0").unwrap();
        assert_eq!(flags.area.as_deref(), Some("1.0"));
    }

    #[test]
    fn a_merge_key_is_not_expanded() {
        let flags: Flags = from_yaml("base: &b {area: core}\n<<: *b").unwrap();
        assert_eq!(flags.area, None);
    }

    #[derive(Debug, Deserialize)]
    struct Fields {
        #[serde(default)]
        labels: Vec<String>,
        area: Option<String>,
        #[serde(default)]
        defaults: HashMap<String, String>,
    }

    #[test]
    fn an_empty_value_is_the_default_or_none() {
        let fields: Fields = from_yaml("labels:\narea:\ndefaults:\n").unwrap();
        assert!(fields.labels.is_empty());
        assert_eq!(fields.area, None);
        assert!(fields.defaults.is_empty());
    }

    #[test]
    fn a_repeated_field_is_an_error_and_a_repeated_map_key_keeps_the_last() {
        assert!(from_yaml::<Fields>("area: a\narea: b").is_err());
        assert!(from_yaml::<Fields>("other: 1\nother: 2").is_ok());
        let map: HashMap<String, String> = from_yaml("a: 1\na: 2").unwrap();
        assert_eq!(map["a"], "2");
    }

    #[test]
    fn an_underscore_does_not_make_a_number() {
        assert!(from_yaml::<Option<u32>>("1_0").is_err());
    }

    #[test]
    fn infinity_and_nan_are_valid_yaml() {
        assert!(from_yaml_without_repeated_keys::<IgnoredAny>("a: .inf\nb: .nan").is_ok());
    }

    #[test]
    fn without_repeated_keys_rejects_any_repeated_key() {
        let err = from_yaml_without_repeated_keys::<IgnoredAny>("other: 1\nother: 2").unwrap_err();
        assert!(err.to_string().contains("duplicate"), "{err}");
    }

    #[test]
    fn an_error_is_one_line_with_its_location() {
        let err = from_yaml::<HashMap<String, String>>("a: [1").unwrap_err();
        let message = err.to_string();
        assert!(!message.contains('\n'), "{message}");
        assert!(message.ends_with("at line 1, column 4"), "{message}");
    }
}
