//! `rename_all`'s rules, exactly as serde applies them: `serde_derive`'s `RenameRule`
//! (`apply_to_field`, `apply_to_variant`) at 1.0.230. The tests below hold serde's own test tables,
//! and more rows, each checked against what serde 1.0.230 writes.

/// A `rename_all` rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Snake,
    Camel,
    Pascal,
    Kebab,
}

/// The rules cbor-static accepts, by the name `rename_all = "…"` gives each.
pub const RULES: [(&str, Case); 4] = [
    ("snake_case", Case::Snake),
    ("camelCase", Case::Camel),
    ("PascalCase", Case::Pascal),
    ("kebab-case", Case::Kebab),
];

impl Case {
    /// The rule `rename_all = "…"` names, if it is one of [`RULES`].
    pub fn named(rule: &str) -> Option<Self> {
        RULES
            .iter()
            .find(|(name, _)| *name == rule)
            .map(|&(_, case)| case)
    }

    /// A field's name, written in `snake_case`, under this rule; `Snake` keeps any name as written.
    pub fn field(self, field: &str) -> String {
        match self {
            Self::Snake => field.to_owned(),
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
        }
    }

    /// A variant's name, written in `PascalCase`, under this rule; `Pascal` keeps any name as
    /// written.
    pub fn variant(self, variant: &str) -> String {
        match self {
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
            Self::Kebab => Self::Snake.variant(variant).replace('_', "-"),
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
    use super::Case;

    #[test]
    fn variants_follow_serde() {
        for (original, camel, snake, kebab) in [
            ("Outcome", "outcome", "outcome", "outcome"),
            ("VeryTasty", "veryTasty", "very_tasty", "very-tasty"),
            ("A", "a", "a", "a"),
            ("Z42", "z42", "z42", "z42"),
            (
                "HTTPServer",
                "hTTPServer",
                "h_t_t_p_server",
                "h-t-t-p-server",
            ),
        ] {
            assert_eq!(Case::Pascal.variant(original), original);
            assert_eq!(Case::Camel.variant(original), camel);
            assert_eq!(Case::Snake.variant(original), snake);
            assert_eq!(Case::Kebab.variant(original), kebab);
        }
    }

    #[test]
    fn fields_follow_serde() {
        for (original, pascal, camel, kebab) in [
            ("outcome", "Outcome", "outcome", "outcome"),
            ("very_tasty", "VeryTasty", "veryTasty", "very-tasty"),
            ("a", "A", "a", "a"),
            ("z42", "Z42", "z42", "z42"),
            ("x_y_z", "XYZ", "xYZ", "x-y-z"),
            ("keyOps", "KeyOps", "keyOps", "keyOps"),
        ] {
            assert_eq!(Case::Snake.field(original), original);
            assert_eq!(Case::Pascal.field(original), pascal);
            assert_eq!(Case::Camel.field(original), camel);
            assert_eq!(Case::Kebab.field(original), kebab);
        }
    }

    #[test]
    fn the_default_rules_keep_any_name_as_written() {
        for name in ["key_ops", "KeyOps", "keyOps", "r#type"] {
            assert_eq!(Case::Snake.field(name), name);
            assert_eq!(Case::Pascal.variant(name), name);
        }
    }

    #[test]
    fn only_the_listed_rules_are_accepted() {
        use super::RULES;

        for (name, case) in RULES {
            assert_eq!(Case::named(name), Some(case), "{name}");
        }
        for rejected in [
            "lowercase",
            "UPPERCASE",
            "SCREAMING_SNAKE_CASE",
            "SCREAMING-KEBAB-CASE",
            "kebab_case",
            "",
        ] {
            assert_eq!(Case::named(rejected), None, "{rejected}");
        }
    }
}
