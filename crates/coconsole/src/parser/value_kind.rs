//! Facade-owned primitive value shapes recognized for command inputs.
//!
//! Core metadata carries only a validated [`ValueShapeTag`]; this enum
//! and its Clap projection live in the facade beside the parser adapter.

use crate::core_contracts::metadata::ValueShapeTag;

/// Declares the shape vocabulary once: the enum variants, their stable
/// core tags, and the reverse lookup all derive from one list.
macro_rules! value_kinds {
    (
        custom {
            $(#[$custom_meta:meta])*
            $custom:ident => $custom_tag:literal
        }
        shapes {
            $(
                $(#[$meta:meta])*
                $variant:ident => $tag:literal
            ),+ $(,)?
        }
    ) => {
        /// A primitive value shape a parser may validate before binding.
        ///
        /// Declaration data only: the Clap adapter projects recognized shapes
        /// onto its value parsers, while [`Custom`](ValueKind::Custom) keeps
        /// string collection and lets the generated binder parse and report.
#[non_exhaustive]
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        pub enum ValueKind {
            $(#[$custom_meta])*
            $custom,
            $(
                $(#[$meta])*
                $variant,
            )+
        }

        impl ValueKind {
            /// The stable declaration tag carried by core metadata.
            pub const fn as_tag(self) -> &'static str {
                match self {
                    Self::$custom => $custom_tag,
                    $( Self::$variant => $tag, )+
                }
            }

            /// The validated core tag for this shape.
            pub const fn shape_tag(self) -> ValueShapeTag {
                match ValueShapeTag::from_static(self.as_tag()) {
                    Some(tag) => tag,
                    None => panic!("value shape tags are registered"),
                }
            }

            /// Maps a validated core shape tag back to the facade shape; an
            /// absent tag is the binder-parsed custom shape.
            pub fn from_shape(tag: Option<ValueShapeTag>) -> Self {
                match tag.map(ValueShapeTag::as_str) {
                    $( Some($tag) => Self::$variant, )+
                    _ => Self::$custom,
                }
            }
        }
    };
}

value_kinds! {
    custom {
        /// Binder-parsed type (every unrecognized or custom type).
        Custom => "custom"
    }
    shapes {
        /// `String` text.
        String => "string",
        /// `bool` text (`true`/`false`).
        Bool => "bool",
        /// `u8` value.
        U8 => "u8",
        /// `u16` value.
        U16 => "u16",
        /// `u32` value.
        U32 => "u32",
        /// `u64` value.
        U64 => "u64",
        /// `u128` value.
        U128 => "u128",
        /// `usize` value.
        Usize => "usize",
        /// `i8` value.
        I8 => "i8",
        /// `i16` value.
        I16 => "i16",
        /// `i32` value.
        I32 => "i32",
        /// `i64` value.
        I64 => "i64",
        /// `i128` value.
        I128 => "i128",
        /// `isize` value.
        Isize => "isize",
        /// `f32` value.
        F32 => "f32",
        /// `f64` value.
        F64 => "f64",
    }
}

/// Byte-string equality usable in const contexts.
const fn str_eq(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

impl ValueKind {
    /// The core tag for a Rust type spelling, when it names a primitive
    /// shape.
    ///
    /// The tag vocabulary is owned by `coconsole-core`; `String` is the
    /// one type spelling that differs from its tag. Unknown spellings and
    /// the `custom` fallback tag resolve to `None`, leaving the input's
    /// default (binder parsing).
    pub const fn tag_for_type_name(name: &'static str) -> Option<ValueShapeTag> {
        let tag = if str_eq(name, "String") {
            "string"
        } else {
            name
        };
        if str_eq(tag, "custom") {
            return None;
        }
        ValueShapeTag::from_static(tag)
    }
}

#[cfg(test)]
mod tests {
    use super::ValueKind;

    /// One representative of every variant.
    const ALL: &[ValueKind] = &[
        ValueKind::Custom,
        ValueKind::String,
        ValueKind::Bool,
        ValueKind::U8,
        ValueKind::U16,
        ValueKind::U32,
        ValueKind::U64,
        ValueKind::U128,
        ValueKind::Usize,
        ValueKind::I8,
        ValueKind::I16,
        ValueKind::I32,
        ValueKind::I64,
        ValueKind::I128,
        ValueKind::Isize,
        ValueKind::F32,
        ValueKind::F64,
    ];

    #[test]
    fn type_spellings_resolve_through_core_tags() {
        assert_eq!(
            ValueKind::tag_for_type_name("u8"),
            Some(ValueKind::U8.shape_tag())
        );
        assert_eq!(
            ValueKind::tag_for_type_name("String"),
            Some(ValueKind::String.shape_tag())
        );
        assert_eq!(
            ValueKind::tag_for_type_name("bool"),
            Some(ValueKind::Bool.shape_tag())
        );
        assert_eq!(ValueKind::tag_for_type_name("MyType"), None);
        assert_eq!(ValueKind::tag_for_type_name("custom"), None);
    }

    #[test]
    fn every_shape_tag_round_trips_through_core() {
        for &kind in ALL {
            let tag = kind.shape_tag();
            assert_eq!(tag.as_str(), kind.as_tag());
            assert_eq!(ValueKind::from_shape(Some(tag)), kind);
        }
        assert_eq!(ValueKind::from_shape(None), ValueKind::Custom);
    }
}
