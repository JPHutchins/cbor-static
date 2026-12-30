//! `rename_all`'s rules, exactly as serde applies them: `serde_derive`'s `RenameRule`
//! (`apply_to_field`, `apply_to_variant`) at 1.0.230. The tests below hold serde's own test tables,
//! and more rows, all as serde 1.0.230 writes them.

/// A `rename_all` rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Lower,
    Upper,
    Pascal,
    Camel,
    Snake,
    ScreamingSnake,
    Kebab,
    ScreamingKebab,
}

/// serde's rules, by the name `rename_all = "…"` gives each.
pub const RULES: [(&str, Case); 8] = [
    ("lowercase", Case::Lower),
    ("UPPERCASE", Case::Upper),
    ("PascalCase", Case::Pascal),
    ("camelCase", Case::Camel),
    ("snake_case", Case::Snake),
    ("SCREAMING_SNAKE_CASE", Case::ScreamingSnake),
    ("kebab-case", Case::Kebab),
    ("SCREAMING-KEBAB-CASE", Case::ScreamingKebab),
];

impl Case {
    /// The rule `rename_all = "…"` names, if it is one of [`RULES`].
    pub fn named(rule: &str) -> Option<Self> {
        RULES
            .iter()
            .find(|(name, _)| *name == rule)
            .map(|&(_, case)| case)
    }

    /// A field's name, written in `snake_case`, under this rule; `Snake` and `Lower` keep any name as
    /// written.
    pub fn field(self, field: &str) -> String {
        match self {
            Self::Lower | Self::Snake => field.to_owned(),
            Self::Upper | Self::ScreamingSnake => field.to_ascii_uppercase(),
            Self::Pascal => field
                .split('_')
                .flat_map(|word| {
                    word.chars()
                        .take(1)
                        .map(|first| first.to_ascii_uppercase())
                        .chain(word.chars().skip(1))
                })
                .collect(),
            Self::Camel => lower_first(&Self::Pascal.field(field)),
            Self::Kebab => field.replace('_', "-"),
            Self::ScreamingKebab => Self::Kebab.field(field).to_ascii_uppercase(),
        }
    }

    /// A variant's name, written in `PascalCase`, under this rule; `Pascal` keeps any name as
    /// written.
    pub fn variant(self, variant: &str) -> String {
        match self {
            Self::Lower => variant.to_ascii_lowercase(),
            Self::Upper => variant.to_ascii_uppercase(),
            Self::Pascal => variant.to_owned(),
            Self::Camel => lower_first(variant),
            Self::Snake => variant
                .char_indices()
                .flat_map(|(at, ch)| {
                    (at > 0 && ch.is_uppercase())
                        .then_some('_')
                        .into_iter()
                        .chain([ch.to_ascii_lowercase()])
                })
                .collect(),
            Self::ScreamingSnake => Self::Snake.variant(variant).to_ascii_uppercase(),
            Self::Kebab => Self::Snake.variant(variant).replace('_', "-"),
            Self::ScreamingKebab => Self::Kebab.variant(variant).to_ascii_uppercase(),
        }
    }
}

fn lower_first(name: &str) -> String {
    name.chars()
        .take(1)
        .map(|first| first.to_ascii_lowercase())
        .chain(name.chars().skip(1))
        .collect()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{Case, RULES};

    #[rstest]
    #[case(Case::variant, "Outcome", ["outcome", "OUTCOME", "Outcome", "outcome", "outcome", "OUTCOME", "outcome", "OUTCOME"])]
    #[case(Case::variant, "VeryTasty", ["verytasty", "VERYTASTY", "VeryTasty", "veryTasty", "very_tasty", "VERY_TASTY", "very-tasty", "VERY-TASTY"])]
    #[case(Case::variant, "A", ["a", "A", "A", "a", "a", "A", "a", "A"])]
    #[case(Case::variant, "Z42", ["z42", "Z42", "Z42", "z42", "z42", "Z42", "z42", "Z42"])]
    #[case(Case::variant, "HTTPServer", ["httpserver", "HTTPSERVER", "HTTPServer", "hTTPServer", "h_t_t_p_server", "H_T_T_P_SERVER", "h-t-t-p-server", "H-T-T-P-SERVER"])]
    #[case(Case::variant, "Key_Ops", ["key_ops", "KEY_OPS", "Key_Ops", "key_Ops", "key__ops", "KEY__OPS", "key--ops", "KEY--OPS"])]
    #[case(Case::variant, "MaßÜber", ["maßÜber", "MAßÜBER", "MaßÜber", "maßÜber", "maß_Über", "MAß_ÜBER", "maß-Über", "MAß-ÜBER"])]
    #[case(Case::field, "outcome", ["outcome", "OUTCOME", "Outcome", "outcome", "outcome", "OUTCOME", "outcome", "OUTCOME"])]
    #[case(Case::field, "very_tasty", ["very_tasty", "VERY_TASTY", "VeryTasty", "veryTasty", "very_tasty", "VERY_TASTY", "very-tasty", "VERY-TASTY"])]
    #[case(Case::field, "a", ["a", "A", "A", "a", "a", "A", "a", "A"])]
    #[case(Case::field, "z42", ["z42", "Z42", "Z42", "z42", "z42", "Z42", "z42", "Z42"])]
    #[case(Case::field, "x_y_z", ["x_y_z", "X_Y_Z", "XYZ", "xYZ", "x_y_z", "X_Y_Z", "x-y-z", "X-Y-Z"])]
    #[case(Case::field, "keyOps", ["keyOps", "KEYOPS", "KeyOps", "keyOps", "keyOps", "KEYOPS", "keyOps", "KEYOPS"])]
    #[case(Case::field, "_led", ["_led", "_LED", "Led", "led", "_led", "_LED", "-led", "-LED"])]
    #[case(Case::field, "two__gaps", ["two__gaps", "TWO__GAPS", "TwoGaps", "twoGaps", "two__gaps", "TWO__GAPS", "two--gaps", "TWO--GAPS"])]
    #[case(Case::field, "maß_über", ["maß_über", "MAß_üBER", "Maßüber", "maßüber", "maß_über", "MAß_üBER", "maß-über", "MAß-üBER"])]
    fn a_name_follows_serde(
        #[case] renamed: fn(Case, &str) -> String,
        #[case] name: &str,
        #[case] expected: [&str; RULES.len()],
        #[values(
            "lowercase",
            "UPPERCASE",
            "PascalCase",
            "camelCase",
            "snake_case",
            "SCREAMING_SNAKE_CASE",
            "kebab-case",
            "SCREAMING-KEBAB-CASE"
        )]
        rule: &str,
    ) {
        let at = RULES
            .iter()
            .position(|(listed, _)| *listed == rule)
            .expect("a rule of serde's");
        assert_eq!(renamed(RULES[at].1, name), expected[at]);
    }

    #[test]
    fn the_default_rules_keep_any_name_as_written() {
        for name in ["key_ops", "KeyOps", "keyOps", "r#type"] {
            assert_eq!(Case::Snake.field(name), name);
            assert_eq!(Case::Pascal.variant(name), name);
        }
    }

    #[rstest]
    #[case::unknown("Shouty")]
    #[case::nearly("kebab_case")]
    #[case::in_another_case("Lowercase")]
    #[case::empty("")]
    fn no_other_rule_is_accepted(#[case] rule: &str) {
        assert_eq!(Case::named(rule), None);
    }
}
