//! Facade-owned primitive value shapes recognized for command inputs.
//!
//! Core metadata carries only a validated [`ValueShapeTag`]; this enum
//! and its Clap projection live in the facade beside the parser adapter.

use crate::core_contracts::metadata::ValueShapeTag;

/// A primitive value shape a parser may validate before binding.
///
/// Declaration data only: the Clap adapter projects recognized shapes
/// onto its value parsers, while [`Custom`](ValueKind::Custom) keeps
/// string collection and lets the generated binder parse and report.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ValueKind {
    /// Binder-parsed type (every unrecognized or custom type).
    Custom,
    /// `String` text.
    String,
    /// `bool` text (`true`/`false`).
    Bool,
    /// `u8` value.
    U8,
    /// `u16` value.
    U16,
    /// `u32` value.
    U32,
    /// `u64` value.
    U64,
    /// `u128` value.
    U128,
    /// `usize` value.
    Usize,
    /// `i8` value.
    I8,
    /// `i16` value.
    I16,
    /// `i32` value.
    I32,
    /// `i64` value.
    I64,
    /// `i128` value.
    I128,
    /// `isize` value.
    Isize,
    /// `f32` value.
    F32,
    /// `f64` value.
    F64,
}

impl ValueKind {
    /// The stable declaration tag carried by core metadata.
    pub const fn as_tag(self) -> &'static str {
        match self {
            Self::Custom => "custom",
            Self::String => "string",
            Self::Bool => "bool",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::U128 => "u128",
            Self::Usize => "usize",
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::I128 => "i128",
            Self::Isize => "isize",
            Self::F32 => "f32",
            Self::F64 => "f64",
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
            Some("string") => Self::String,
            Some("bool") => Self::Bool,
            Some("u8") => Self::U8,
            Some("u16") => Self::U16,
            Some("u32") => Self::U32,
            Some("u64") => Self::U64,
            Some("u128") => Self::U128,
            Some("usize") => Self::Usize,
            Some("i8") => Self::I8,
            Some("i16") => Self::I16,
            Some("i32") => Self::I32,
            Some("i64") => Self::I64,
            Some("i128") => Self::I128,
            Some("isize") => Self::Isize,
            Some("f32") => Self::F32,
            Some("f64") => Self::F64,
            _ => Self::Custom,
        }
    }
}
