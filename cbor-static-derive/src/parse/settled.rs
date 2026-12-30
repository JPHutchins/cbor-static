//! What `#[cbor]` settles, whatever `#[serde]` says of the same thing.

use syn::Attribute;

use super::attrs::{Attr, Spanned};
use super::unread::About;

/// What `#[cbor]` settles, which leaves what `#[serde]` says of it unused.
#[derive(Clone, Copy, Default)]
pub struct Settled {
    /// How a field or a variant is told from its siblings, so its `rename` and `alias`.
    pub itself: bool,
    /// How its fields or variants are told apart, so its `rename_all` and each one's `rename`.
    pub within: bool,
}

impl Settled {
    /// The attributes in `attrs` but those unused, and what they settle beyond what is settled
    /// around them. `with` says which can go there at all.
    pub fn parse<T: Default>(
        self,
        attrs: &[Attribute],
        with: impl Fn(T, Spanned<Attr>) -> syn::Result<T>,
    ) -> syn::Result<(Vec<Spanned<Attr>>, Self)> {
        use super::attrs::{Parsed, parse};

        let Parsed {
            read: given,
            unread,
        } = parse(attrs)?;
        let settled = Self {
            itself: self.itself
                || in_cbor(&given, |attr| {
                    matches!(
                        attr,
                        Attr::Rename(_) | Attr::Key(_) | Attr::Skip | Attr::Flatten | Attr::Other
                    )
                }),
            within: self.within
                || in_cbor(&given, |attr| {
                    matches!(
                        attr,
                        Attr::Keys(_)
                            | Attr::Array
                            | Attr::Sequence
                            | Attr::Transparent
                            | Attr::Index
                            | Attr::Untagged
                            | Attr::ByKeys
                    )
                }),
        };
        if let Some(unread) = unread
            .into_iter()
            .find(|unread| unread.cbor || !settled.leaves_unused(unread.value.about, &given))
        {
            return Err(unread.refusal(with));
        }
        let skipped = skipped(&given);
        Ok((
            without_serdes(given, |attr| match attr {
                Attr::Rename(_) => settled.itself,
                Attr::RenameAll(_) => settled.within,
                Attr::Bytes(_) | Attr::SkipIfNone | Attr::Borrow(_) | Attr::Flatten => skipped,
                _ => false,
            }),
            settled,
        ))
    }

    /// Whether this, and what `#[cbor]` says in `given`, leave `#[serde]` nothing to say `about`.
    fn leaves_unused(self, about: About, given: &[Spanned<Attr>]) -> bool {
        match about {
            About::Name => self.itself,
            About::NamesWithin => {
                self.within || in_cbor(given, |attr| matches!(attr, Attr::RenameAll(_)))
            }
            About::Default => in_cbor(given, |attr| matches!(attr, Attr::Default(_))),
            About::Coding => {
                skipped(given)
                    || in_cbor(given, |attr| matches!(attr, Attr::With(_) | Attr::Bytes(_)))
            }
            About::Omission => {
                skipped(given) || in_cbor(given, |attr| matches!(attr, Attr::SkipIfNone))
            }
            About::Presence => skipped(given),
        }
    }
}

fn skipped(given: &[Spanned<Attr>]) -> bool {
    in_cbor(given, |attr| matches!(attr, Attr::Skip))
}

/// `attrs` without those of `#[serde]` that are `unused`.
pub fn without_serdes(
    attrs: Vec<Spanned<Attr>>,
    unused: impl Fn(&Attr) -> bool,
) -> Vec<Spanned<Attr>> {
    attrs
        .into_iter()
        .filter(|attr| attr.cbor || !unused(&attr.value))
        .collect()
}

/// Whether `#[cbor]` gives one of `attrs` that `chosen` names.
pub fn in_cbor(attrs: &[Spanned<Attr>], chosen: impl Fn(&Attr) -> bool) -> bool {
    attrs.iter().any(|attr| attr.cbor && chosen(&attr.value))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    /// What the derive writes for `item` with `attribute` at its `@`, or why it refuses it.
    fn derived(item: &str, attribute: &str) -> Result<String, String> {
        use crate::{Directions, codec};

        syn::parse_str(&item.replace('@', attribute))
            .and_then(|ast| codec(&ast, Directions::Both))
            .map(|tokens| tokens.to_string())
            .map_err(|error| error.to_string())
    }

    fn assert_ignored(item: &str, said: &str) {
        let without = derived(item, "");
        assert!(without.is_ok(), "{without:?}");
        assert_eq!(derived(item, &format!("#[serde({said})]")), without);
    }

    fn assert_refused(item: &str, attribute: &str, reason: &str) {
        assert!(derived(item, "").is_ok());
        let refusal = derived(item, attribute).expect_err("a refused attribute");
        assert!(refusal.contains(reason), "{refusal}");
    }

    #[rstest]
    fn a_settled_name_is_whatever_serde_calls_it(
        #[values(
            r#"struct T { #[cbor(rename = "c")] @ a: u8 }"#,
            "struct T { @ #[cbor(key = 1)] a: u8 }",
            "struct T { #[cbor(skip)] @ a: u8 }",
            "struct T { #[cbor(flatten)] @ a: U }",
            "struct T { #[cbor(other)] @ a: U }",
            "#[cbor(keys = L)] struct T { @ a: u8 }",
            "#[cbor(array)] struct T { @ a: u8 }",
            "#[cbor(sequence)] struct T { @ a: u8 }",
            "#[cbor(transparent)] struct T { @ a: u8 }",
            "#[cbor(transparent)] struct T(@ u8);",
            "enum T { #[cbor(array)] A { @ a: u8 } }",
            r#"enum T { #[cbor(rename = "c")] @ A }"#,
            "enum T { @ #[cbor(cbor_tag = 1)] A(u8) }",
            "#[cbor(index)] enum T { @ A }",
            "#[cbor(untagged)] enum T { @ A }",
            "#[cbor(untagged, by_keys)] enum T { @ A { a: u8 }, C { c: u8 } }",
            "#[serde(untagged)] #[cbor(by_keys)] enum T { @ A { a: u8 }, C { c: u8 } }"
        )]
        item: &str,
        #[values(
            r#"rename = "x""#,
            r#"rename(serialize = "x")"#,
            r#"rename(serialize = "x"), rename(deserialize = "y")"#,
            r#"alias = "x""#,
            r#"alias = "x", alias = "y""#
        )]
        said: &str,
    ) {
        assert_ignored(item, said);
    }

    #[rstest]
    fn settled_names_within_are_whatever_serde_calls_them(
        #[values(
            r#"#[cbor(rename_all = "camelCase")] @ struct T { a_b: u8 }"#,
            "#[cbor(keys = L)] @ struct T { a_b: u8 }",
            "@ #[cbor(array)] struct T { a_b: u8 }",
            "#[cbor(sequence)] @ struct T { a_b: u8 }",
            "#[cbor(transparent)] @ struct T { a_b: u8 }",
            "#[cbor(transparent)] @ struct T(u8);",
            r#"#[cbor(rename_all = "camelCase")] @ enum T { AbC }"#,
            "#[cbor(index)] @ enum T { AbC }",
            "#[cbor(untagged)] @ enum T { AbC }",
            "#[cbor(untagged, by_keys)] @ enum T { AbC { a: u8 }, C { c: u8 } }",
            "#[serde(untagged)] #[cbor(by_keys)] @ enum T { AbC { a: u8 }, C { c: u8 } }",
            "@ enum T { #[cbor(cbor_tag = 1)] AbC(u8) }",
            "enum T { #[cbor(array)] @ AbC { a_b: u8 } }"
        )]
        item: &str,
        #[values(
            r#"rename_all = "UPPERCASE""#,
            r#"rename_all(serialize = "UPPERCASE")"#,
            r#"rename_all(serialize = "UPPERCASE", deserialize = "lowercase")"#
        )]
        said: &str,
    ) {
        assert_ignored(item, said);
    }

    #[test]
    fn by_keys_is_the_same_beside_either_untagged() {
        let item = r#"@ enum T { #[serde(rename = "x")] A { a: u8 }, C { c: u8 } }"#;
        let in_cbor = derived(item, "#[cbor(untagged, by_keys)]");
        assert!(in_cbor.is_ok(), "{in_cbor:?}");
        assert_eq!(
            derived(item, "#[serde(untagged)] #[cbor(by_keys)]"),
            in_cbor
        );
    }

    #[rstest]
    #[case::beside_its_variant(r#"tag = "t""#)]
    #[case::around_its_variant(r#"tag = "t", content = "c""#)]
    fn a_tag_beside_by_keys_is_whatever_serde_writes(#[case] said: &str) {
        assert_ignored(
            "#[serde(untagged)] #[cbor(by_keys)] @ enum T { A { a: u8 }, C { c: u8 } }",
            said,
        );
    }

    #[rstest]
    fn a_settled_coding_is_whatever_serde_does(
        #[values("with = m", "bytes", "skip")] cbor: &str,
        #[values(
            r#"with = "hex""#,
            r#"serialize_with = "hex::serialize""#,
            r#"deserialize_with = "hex::deserialize""#
        )]
        said: &str,
    ) {
        assert_ignored(
            &format!("struct T {{ #[cbor({cbor})] @ a: [u8; 4] }}"),
            said,
        );
    }

    #[rstest]
    #[case::of_a_skipped_field("skip", r#"skip_serializing_if = "Vec::is_empty""#)]
    #[case::of_an_option(
        r#"skip_serializing_if = "Option::is_none""#,
        r#"skip_serializing_if = "Option::is_some""#
    )]
    fn a_settled_omission_is_whatever_serde_leaves_out(#[case] cbor: &str, #[case] said: &str) {
        assert_ignored(
            &format!("struct T {{ #[cbor({cbor})] @ a: Option<u8> }}"),
            said,
        );
    }

    #[rstest]
    #[case::as_written("skip_serializing")]
    #[case::as_read("skip_deserializing")]
    #[case::in_two_halves("skip_serializing, skip_deserializing")]
    #[case::bound(r#"bound = "T: Copy""#)]
    #[case::no_bound(r#"bound = """#)]
    #[case::bound_by_direction(r#"bound(serialize = "T: Copy")"#)]
    #[case::getter(r#"getter = "T::a""#)]
    fn a_settled_presence_is_whatever_serde_makes_of_it(#[case] said: &str) {
        assert_ignored("struct T { #[cbor(skip)] @ a: u8 }", said);
    }

    #[rstest]
    fn a_skipped_field_is_whatever_serde_does_with_it(
        #[values(
            r#"with = "serde_bytes""#,
            r#"skip_serializing_if = "Option::is_none""#,
            "borrow",
            r#"borrow = "'a""#,
            r#"borrow = "'a + 'other""#,
            "flatten"
        )]
        said: &str,
    ) {
        assert_ignored("struct T<'a> { #[cbor(skip)] @ a: Option<&'a [u8]> }", said);
    }

    #[test]
    fn a_skipped_field_keeps_its_default() {
        let in_cbor = derived("struct T { #[cbor(skip, default = \"f\")] @ a: u8 }", "");
        assert!(in_cbor.is_ok(), "{in_cbor:?}");
        assert_eq!(
            derived(
                "struct T { #[cbor(skip)] @ a: u8 }",
                r#"#[serde(default = "f")]"#
            ),
            in_cbor
        );
    }

    #[rstest]
    #[case::coding(r#"with = "serde_bytes""#, "a skipped field takes only `default`")]
    #[case::omission(
        r#"skip_serializing_if = "Option::is_none""#,
        "a skipped field takes only `default`"
    )]
    #[case::borrow("borrow", "a skipped field takes only `default`")]
    #[case::flatten("flatten", "a field takes one of `skip`, `flatten` and `other`")]
    fn serde_says_nothing_beside_its_own_skip(#[case] said: &str, #[case] reason: &str) {
        assert_refused(
            "struct T<'a> { @ a: Option<&'a [u8]> }",
            &format!("#[serde(skip, {said})]"),
            reason,
        );
    }

    #[test]
    fn a_settled_default_is_whatever_serde_makes() {
        assert_ignored(
            "struct T { #[cbor(default)] @ a: u8 }",
            r#"default = "<u8 as Made>::made""#,
        );
    }

    const NAME: &str = "`rename` is the same in both directions";
    const NAMES: &str = "`rename_all` is the same in both directions";
    const ALIAS: &str = "`alias` is an unsupported attribute";
    const WITH: &str = "under `#[serde]`, only `with = \"serde_bytes\"`";
    const OMISSION: &str = "only `skip_serializing_if = \"Option::is_none\"`";
    const PRESENCE: &str = "a field is skipped in both directions or not at all";
    const DEFAULT: &str = "`default` takes the path of a function";

    #[rstest]
    #[case::rename("struct T { @ a: u8 }", r#"rename(serialize = "x")"#, NAME)]
    #[case::alias("struct T { @ a: u8 }", r#"alias = "x""#, ALIAS)]
    #[case::alias_under_a_rule(
        r#"#[cbor(rename_all = "camelCase")] struct T { @ a: u8 }"#,
        r#"alias = "x""#,
        ALIAS
    )]
    #[case::alias_in_an_indexed_variant(
        "#[cbor(index)] enum T { A { @ a: u8 } }",
        r#"alias = "x""#,
        ALIAS
    )]
    #[case::alias_of_a_variant("enum T { @ A }", r#"alias = "x""#, ALIAS)]
    #[case::alias_of_an_array_variant(
        "enum T { #[cbor(array)] @ A { a: u8 } }",
        r#"alias = "x""#,
        ALIAS
    )]
    #[case::rename_all(
        "@ struct T { a: u8 }",
        r#"rename_all(serialize = "camelCase")"#,
        NAMES
    )]
    #[case::rename_all_under_a_tag(
        r#"#[cbor(tag = "t")] @ enum T { A }"#,
        r#"rename_all(serialize = "camelCase")"#,
        NAMES
    )]
    #[case::rename_of_an_untagged_variant(
        "#[serde(untagged)] enum T { @ A }",
        r#"rename(serialize = "x")"#,
        NAME
    )]
    #[case::rename_all_fields(
        "#[cbor(index)] @ enum T { #[cbor(array)] A { a: u8 } }",
        r#"rename_all_fields = "camelCase""#,
        "`rename_all_fields` is an unsupported attribute"
    )]
    #[case::alias_of_a_unit_struct("@ struct T;", r#"alias = "x""#, ALIAS)]
    #[case::with("struct T { @ a: u8 }", r#"with = "hex""#, WITH)]
    #[case::with_beside_key("struct T { #[cbor(key = 1)] @ a: u8 }", r#"with = "hex""#, WITH)]
    #[case::with_beside_flatten("struct T { #[cbor(flatten)] @ a: U }", r#"with = "hex""#, WITH)]
    #[case::with_beside_other("struct T { #[cbor(other)] @ a: U }", r#"with = "hex""#, WITH)]
    #[case::with_on_a_variant("#[cbor(index)] enum T { @ A(u8) }", r#"with = "hex""#, WITH)]
    #[case::serialize_with(
        "struct T { @ a: u8 }",
        r#"serialize_with = "f""#,
        "`serialize_with` is an unsupported attribute"
    )]
    #[case::deserialize_with(
        "struct T { @ a: u8 }",
        r#"deserialize_with = "f""#,
        "`deserialize_with` is an unsupported attribute"
    )]
    #[case::omission(
        "struct T { @ a: Vec<u8> }",
        r#"skip_serializing_if = "Vec::is_empty""#,
        OMISSION
    )]
    #[case::omission_beside_with(
        "struct T { #[cbor(with = m)] @ a: Vec<u8> }",
        r#"skip_serializing_if = "Vec::is_empty""#,
        OMISSION
    )]
    #[case::presence("struct T { @ a: u8 }", "skip_serializing", PRESENCE)]
    #[case::presence_beside_omission(
        r#"struct T { #[cbor(skip_serializing_if = "Option::is_none")] @ a: Option<u8> }"#,
        "skip_deserializing",
        PRESENCE
    )]
    #[case::bound(
        "struct T { #[cbor(key = 1)] @ a: u8 }",
        r#"bound = "T: Copy""#,
        "`bound` is an unsupported attribute"
    )]
    #[case::bound_of_a_type(
        "#[cbor(array)] @ struct T { a: u8 }",
        r#"bound(serialize = "")"#,
        "`bound` is an unsupported attribute"
    )]
    #[case::getter(
        "struct T { #[cbor(key = 1)] @ a: u8 }",
        r#"getter = "T::a""#,
        "`getter` is an unsupported attribute"
    )]
    #[case::default("struct T { @ a: u8 }", r#"default = "<u8 as Made>::made""#, DEFAULT)]
    #[case::default_beside_skip(
        "struct T { #[cbor(skip)] @ a: u8 }",
        r#"default = "<u8 as Made>::made""#,
        DEFAULT
    )]
    fn what_cbor_does_not_settle_is_refused(
        #[case] item: &str,
        #[case] said: &str,
        #[case] reason: &str,
    ) {
        assert_refused(item, &format!("#[serde({said})]"), reason);
    }

    fn assert_refused_alike(item: &str, attribute: &str, plain: &str) {
        assert!(derived(item, "").is_ok());
        let refusal = derived(item, attribute);
        assert!(refusal.is_err(), "{refusal:?}");
        assert_eq!(refusal, derived(item, plain));
    }

    #[rstest]
    fn a_name_by_direction_is_refused_as_a_name_is_where_none_goes(
        #[values(
            "@ struct T { a: u8 }",
            "@ struct T(u8);",
            "@ struct T;",
            "@ enum T { A }"
        )]
        item: &str,
        #[values("cbor", "serde")] by: &str,
    ) {
        assert_refused_alike(
            item,
            &format!(r#"#[{by}(rename(serialize = "x"))]"#),
            &format!(r#"#[{by}(rename = "x")]"#),
        );
    }

    #[rstest]
    fn a_rule_by_direction_is_refused_as_a_rule_is_where_none_goes(
        #[values(
            "@ struct T(u8);",
            "@ struct T;",
            "enum T { @ A { a: u8 } }",
            "#[cbor(index)] enum T { @ A { a: u8 } }",
            "struct T { @ a: u8 }"
        )]
        item: &str,
        #[values("cbor", "serde")] by: &str,
    ) {
        assert_refused_alike(
            item,
            &format!(r#"#[{by}(rename_all(serialize = "camelCase"))]"#),
            &format!(r#"#[{by}(rename_all = "camelCase")]"#),
        );
    }

    #[rstest]
    fn half_a_skip_is_refused_as_a_skip_is_where_none_goes(
        #[values(
            "@ struct T { a: u8 }",
            "@ struct T(u8);",
            "@ struct T;",
            "@ enum T { A }",
            "enum T { @ A }"
        )]
        item: &str,
        #[values("skip_serializing", "skip_deserializing")] half: &str,
        #[values("cbor", "serde")] by: &str,
    ) {
        assert_refused_alike(item, &format!("#[{by}({half})]"), &format!("#[{by}(skip)]"));
    }

    #[rstest]
    #[case::attribute(r#"renamed = "x""#, "`renamed` is an unsupported attribute")]
    #[case::direction(
        r#"rename(encode = "x")"#,
        "the directions are `serialize` and `deserialize`"
    )]
    #[case::name("rename(serialize = 1)", "expected string literal")]
    #[case::nameless("alias", "expected `=`")]
    #[case::module(r#"with = "not a path""#, "unexpected token")]
    fn what_serde_does_not_know_is_refused_beside_cbor(#[case] said: &str, #[case] reason: &str) {
        assert_refused(
            "struct T { #[cbor(key = 1, with = m)] @ a: u8 }",
            &format!("#[serde({said})]"),
            reason,
        );
    }

    #[rstest]
    #[case::bound(r#"bound = "not a bound""#, "expected `:`")]
    #[case::bound_by_direction(r#"bound(serialize = "not a bound")"#, "expected `:`")]
    #[case::getter(r#"getter = "not a path""#, "unexpected token")]
    #[case::borrow(r#"borrow = "not a lifetime""#, "expected lifetime")]
    #[case::borrow_without_a_plus(r#"borrow = "'a 'b""#, "expected `+`")]
    #[case::borrow_of_none(r#"borrow = """#, "`borrow` names at least one lifetime")]
    fn what_serde_does_not_know_is_refused_beside_skip(#[case] said: &str, #[case] reason: &str) {
        assert_refused(
            "struct T { #[cbor(skip)] @ a: u8 }",
            &format!("#[serde({said})]"),
            reason,
        );
    }

    #[rstest]
    #[case::alone(r#"rename_all = "Shouty""#)]
    #[case::as_written(r#"rename_all(serialize = "Shouty")"#)]
    #[case::as_read(r#"rename_all(serialize = "camelCase", deserialize = "Shouty")"#)]
    fn an_unknown_rule_is_refused_beside_cbor(#[case] said: &str) {
        assert_refused(
            "#[cbor(array)] @ struct T { a: u8 }",
            &format!("#[serde({said})]"),
            "`rename_all` is one of",
        );
    }

    #[rstest]
    #[case::rename(r#"rename(serialize = "x")"#, NAME)]
    #[case::alias(r#"alias = "x""#, ALIAS)]
    #[case::omission(r#"skip_serializing_if = "Vec::is_empty""#, OMISSION)]
    #[case::presence("skip_serializing", PRESENCE)]
    #[case::default(r#"default = "<u8 as Made>::made""#, DEFAULT)]
    fn cbor_says_nothing_that_is_ignored(#[case] said: &str, #[case] reason: &str) {
        assert_refused(
            "struct T { #[cbor(skip)] @ a: u8 }",
            &format!("#[cbor({said})]"),
            reason,
        );
    }
}
