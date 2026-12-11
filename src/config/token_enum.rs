//! [`token_enum!`]: the config's string-keyed enums from one table, each
//! variant with its TOML token and its Settings label, so a token is spelled
//! once. An unknown token parses as the default, so a typo in a hand-edited
//! config costs only that key.

/// Generate a string-keyed config enum from a `Variant => "token", "Label"`
/// table. `default <Variant>;` names the fallback for an unrecognized token, and
/// a variant may list retired spellings that parse but are never written back.
macro_rules! token_enum {
    (
        $(#[$emeta:meta])*
        $vis:vis enum $name:ident {
            default $default:ident;
            $(
                $(#[$vmeta:meta])*
                $variant:ident => $token:literal $(| $alias:literal)*, $label:literal,
            )+
        }
    ) => {
        $(#[$emeta])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        $vis enum $name {
            $( $(#[$vmeta])* $variant, )+
        }

        impl $name {
            /// `(label, token)` pairs for the settings GUI, in declaration order.
            // Config-only enums (not shown in the GUI) never read this.
            #[allow(dead_code)]
            pub const CHOICES: &'static [(&'static str, &'static str)] =
                &[ $( ($label, $token), )+ ];

            /// The stable TOML/UI token for this value.
            pub fn as_str(self) -> &'static str {
                match self {
                    $( $name::$variant => $token, )+
                }
            }

            /// The label this value shows under.
            #[allow(dead_code)]
            pub fn label(self) -> &'static str {
                match self {
                    $( $name::$variant => $label, )+
                }
            }

            /// The variant `delta` places along the declaration order, past
            /// either end to the other.
            // Only the enums a button cycles read this.
            #[allow(dead_code)]
            pub fn step(self, delta: i32) -> Self {
                const ALL: &[$name] = &[ $( $name::$variant, )+ ];
                let at = ALL
                    .iter()
                    .position(|v| *v == self)
                    .expect("ALL lists every variant");
                ALL[$crate::data::list::wrap(at, delta, ALL.len())]
            }

            /// Parse leniently: a case- and whitespace-insensitive match on the token
            /// or any of its aliases, falling back to the default so a typo in a
            /// hand-edited config can't break the whole parse.
            pub fn from_value(s: &str) -> Self {
                let s = s.trim();
                $(
                    if s.eq_ignore_ascii_case($token)
                        $( || s.eq_ignore_ascii_case($alias) )*
                    {
                        return $name::$variant;
                    }
                )+
                $name::$default
            }
        }

        #[allow(clippy::derivable_impls)] // the default lives in the table, not a derive
        impl ::core::default::Default for $name {
            fn default() -> Self {
                $name::$default
            }
        }

        // Serialize through the token so the on-disk form stays the single
        // source of truth in both directions (matches the old `rename_all`).
        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(
                &self,
                s: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }

        // Deserialize via any value so an unknown token, or a value of another
        // type, falls back to the default instead of failing the whole config parse.
        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                d: D,
            ) -> ::core::result::Result<Self, D::Error> {
                let value = <::toml::Value as ::serde::Deserialize>::deserialize(d)?;
                Ok(value
                    .as_str()
                    .map_or_else(Self::default, Self::from_value))
            }
        }

        // One test module per invocation (fine while each file declares one
        // enum; a second invocation fails loudly on the duplicate name).
        #[cfg(test)]
        mod token_round_trip {
            /// Every variant parses back from its own token (a duplicated token
            /// or alias would resolve to the wrong variant), and an unknown
            /// token falls back to the default — the lenient parse contract.
            #[test]
            fn every_variant_round_trips() {
                $(
                    assert_eq!(
                        super::$name::from_value(super::$name::$variant.as_str()),
                        super::$name::$variant,
                    );
                )+
                assert_eq!(
                    super::$name::from_value("not-a-real-token"),
                    <super::$name as ::core::default::Default>::default(),
                );
            }

            /// A full turn of steps either way lands back on the variant.
            #[test]
            fn a_full_turn_of_steps_comes_back() {
                let turn = super::$name::CHOICES.len() as i32;
                $(
                    assert_eq!(super::$name::$variant.step(turn), super::$name::$variant);
                    assert_eq!(super::$name::$variant.step(-turn), super::$name::$variant);
                    assert_eq!(
                        super::$name::$variant.step(1) != super::$name::$variant,
                        turn > 1,
                    );
                )+
            }
        }
    };
}

pub(crate) use token_enum;
