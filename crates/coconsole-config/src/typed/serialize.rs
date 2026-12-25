//! Neutral-tree serialization: the crate-local serializer behind
//! [`to_value`](super::to_value).

use std::collections::BTreeMap;

use serde_core::ser::{
    self, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
    SerializeTuple, SerializeTupleStruct, SerializeTupleVariant, Serializer,
};

use crate::value::Value;

use super::DeserializeError;

/// Converts a plain serde value into the neutral tree.
///
/// The crate-local serializer preserves literal map keys (a
/// quoted `"a.b"` stays one segment, per the neutral contract)
/// and empty containers, both of which the engine serializer
/// would reshape or drop; see the module docs.
pub fn to_value<T>(value: &T) -> Result<Value, DeserializeError>
where
    T: Serialize,
{
    value
        .serialize(NeutralSerializer)
        .map_err(|_| DeserializeError::conversion_error::<T>())
}

/// Serializer to the neutral tree for [`to_value`]. Preserves
/// literal map keys and empty containers; integer kinds beyond
/// `i64` are rejected, never truncated.
struct NeutralSerializer;

struct SeqSerializer {
    items: Vec<Value>,
}

struct MapSerializer {
    entries: BTreeMap<String, Value>,
    pending_key: Option<String>,
}

struct TupleVariantSerializer {
    variant: String,
    items: Vec<Value>,
}

struct StructVariantSerializer {
    variant: String,
    entries: BTreeMap<String, Value>,
}

fn out_of_range() -> DeserializeError {
    DeserializeError::serializer_error()
}

/// Serializes one struct field into a neutral table entry.
fn serialize_entry<T: Serialize + ?Sized>(
    entries: &mut BTreeMap<String, Value>,
    key: &'static str,
    value: &T,
) -> Result<(), DeserializeError> {
    let value = value.serialize(NeutralSerializer)?;
    entries.insert(key.to_owned(), value);
    Ok(())
}

impl Serializer for NeutralSerializer {
    type Ok = Value;
    type Error = DeserializeError;
    type SerializeSeq = SeqSerializer;
    type SerializeTuple = SeqSerializer;
    type SerializeTupleStruct = SeqSerializer;
    type SerializeTupleVariant = TupleVariantSerializer;
    type SerializeMap = MapSerializer;
    type SerializeStruct = MapSerializer;
    type SerializeStructVariant = StructVariantSerializer;

    fn serialize_bool(self, value: bool) -> Result<Value, DeserializeError> {
        Ok(Value::Bool(value))
    }

    fn serialize_i8(self, value: i8) -> Result<Value, DeserializeError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_i16(self, value: i16) -> Result<Value, DeserializeError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_i32(self, value: i32) -> Result<Value, DeserializeError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_i64(self, value: i64) -> Result<Value, DeserializeError> {
        Ok(Value::Int(value))
    }

    fn serialize_i128(self, value: i128) -> Result<Value, DeserializeError> {
        i64::try_from(value)
            .map(Value::Int)
            .map_err(|_| out_of_range())
    }

    fn serialize_u8(self, value: u8) -> Result<Value, DeserializeError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_u16(self, value: u16) -> Result<Value, DeserializeError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_u32(self, value: u32) -> Result<Value, DeserializeError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_u64(self, value: u64) -> Result<Value, DeserializeError> {
        i64::try_from(value)
            .map(Value::Int)
            .map_err(|_| out_of_range())
    }

    fn serialize_u128(self, value: u128) -> Result<Value, DeserializeError> {
        i64::try_from(value)
            .map(Value::Int)
            .map_err(|_| out_of_range())
    }

    fn serialize_f32(self, value: f32) -> Result<Value, DeserializeError> {
        Ok(Value::Float(f64::from(value)))
    }

    fn serialize_f64(self, value: f64) -> Result<Value, DeserializeError> {
        Ok(Value::Float(value))
    }

    fn serialize_char(self, value: char) -> Result<Value, DeserializeError> {
        Ok(Value::String(value.to_string()))
    }

    fn serialize_str(self, value: &str) -> Result<Value, DeserializeError> {
        Ok(Value::String(value.to_owned()))
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<Value, DeserializeError> {
        Ok(Value::Array(
            value
                .iter()
                .map(|byte| Value::Int(i64::from(*byte)))
                .collect(),
        ))
    }

    fn serialize_none(self) -> Result<Value, DeserializeError> {
        Ok(Value::Null)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Value, DeserializeError> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Value, DeserializeError> {
        Ok(Value::Null)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Value, DeserializeError> {
        Ok(Value::Null)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
    ) -> Result<Value, DeserializeError> {
        Ok(Value::String(variant.to_owned()))
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Value, DeserializeError> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Value, DeserializeError> {
        let payload = value.serialize(NeutralSerializer)?;
        Ok(Value::Table(BTreeMap::from([(
            variant.to_owned(),
            payload,
        )])))
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<SeqSerializer, DeserializeError> {
        Ok(SeqSerializer {
            items: Vec::with_capacity(len.unwrap_or(0)),
        })
    }

    fn serialize_tuple(self, len: usize) -> Result<SeqSerializer, DeserializeError> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<SeqSerializer, DeserializeError> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<TupleVariantSerializer, DeserializeError> {
        Ok(TupleVariantSerializer {
            variant: variant.to_owned(),
            items: Vec::with_capacity(len),
        })
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<MapSerializer, DeserializeError> {
        Ok(MapSerializer {
            entries: BTreeMap::new(),
            pending_key: None,
        })
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<MapSerializer, DeserializeError> {
        self.serialize_map(None)
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<StructVariantSerializer, DeserializeError> {
        Ok(StructVariantSerializer {
            variant: variant.to_owned(),
            entries: BTreeMap::new(),
        })
    }

    fn is_human_readable(&self) -> bool {
        true
    }
}

impl SerializeSeq for SeqSerializer {
    type Ok = Value;
    type Error = DeserializeError;

    fn serialize_element<T: Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), DeserializeError> {
        self.items.push(value.serialize(NeutralSerializer)?);
        Ok(())
    }

    fn end(self) -> Result<Value, DeserializeError> {
        Ok(Value::Array(self.items))
    }
}

impl SerializeTuple for SeqSerializer {
    type Ok = Value;
    type Error = DeserializeError;

    fn serialize_element<T: Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), DeserializeError> {
        SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Value, DeserializeError> {
        Ok(Value::Array(self.items))
    }
}

impl SerializeTupleStruct for SeqSerializer {
    type Ok = Value;
    type Error = DeserializeError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), DeserializeError> {
        SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Value, DeserializeError> {
        Ok(Value::Array(self.items))
    }
}

impl SerializeTupleVariant for TupleVariantSerializer {
    type Ok = Value;
    type Error = DeserializeError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), DeserializeError> {
        self.items.push(value.serialize(NeutralSerializer)?);
        Ok(())
    }

    fn end(mut self) -> Result<Value, DeserializeError> {
        Ok(Value::Table(BTreeMap::from([(
            std::mem::take(&mut self.variant),
            Value::Array(std::mem::take(&mut self.items)),
        )])))
    }
}

fn insert_entry(
    entries: &mut BTreeMap<String, Value>,
    pending_key: &mut Option<String>,
    value: Value,
) -> Result<(), DeserializeError> {
    let key = pending_key
        .take()
        .ok_or_else(DeserializeError::serializer_error)?;
    entries.insert(key, value);
    Ok(())
}

impl SerializeMap for MapSerializer {
    type Ok = Value;
    type Error = DeserializeError;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), DeserializeError> {
        self.pending_key = Some(key.serialize(MapKeySerializer)?);
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), DeserializeError> {
        let value = value.serialize(NeutralSerializer)?;
        insert_entry(&mut self.entries, &mut self.pending_key, value)
    }

    fn end(self) -> Result<Value, DeserializeError> {
        Ok(Value::Table(self.entries))
    }
}

impl SerializeStruct for MapSerializer {
    type Ok = Value;
    type Error = DeserializeError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), DeserializeError> {
        serialize_entry(&mut self.entries, key, value)
    }

    fn end(self) -> Result<Value, DeserializeError> {
        Ok(Value::Table(self.entries))
    }
}

impl SerializeStructVariant for StructVariantSerializer {
    type Ok = Value;
    type Error = DeserializeError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), DeserializeError> {
        serialize_entry(&mut self.entries, key, value)
    }

    fn end(mut self) -> Result<Value, DeserializeError> {
        Ok(Value::Table(BTreeMap::from([(
            std::mem::take(&mut self.variant),
            Value::Table(std::mem::take(&mut self.entries)),
        )])))
    }
}

/// Map keys are names, never values: only string spellings are
/// accepted, literally (dots included); everything else is
/// rejected with a static, value-free reason.
struct MapKeySerializer;

macro_rules! key_reject {
    (compound $name:ident, $($arg:ident : $ty:ty),*) => {
        fn $name(self, $($arg: $ty),*) -> Result<ser::Impossible<String, DeserializeError>, DeserializeError> {
            Err(DeserializeError::serializer_error())
        }
    };
    ($name:ident) => {
        fn $name(self) -> Result<String, DeserializeError> {
            Err(DeserializeError::serializer_error())
        }
    };
    ($name:ident, $($arg:ident : $ty:ty),+) => {
        fn $name(self, $($arg: $ty),+) -> Result<String, DeserializeError> {
            Err(DeserializeError::serializer_error())
        }
    };
}

impl Serializer for MapKeySerializer {
    type Ok = String;
    type Error = DeserializeError;
    type SerializeSeq = ser::Impossible<String, DeserializeError>;
    type SerializeTuple = ser::Impossible<String, DeserializeError>;
    type SerializeTupleStruct = ser::Impossible<String, DeserializeError>;
    type SerializeTupleVariant = ser::Impossible<String, DeserializeError>;
    type SerializeMap = ser::Impossible<String, DeserializeError>;
    type SerializeStruct = ser::Impossible<String, DeserializeError>;
    type SerializeStructVariant = ser::Impossible<String, DeserializeError>;

    fn serialize_str(self, value: &str) -> Result<String, DeserializeError> {
        Ok(value.to_owned())
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<String, DeserializeError> {
        value.serialize(self)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _value: &T,
    ) -> Result<String, DeserializeError> {
        Err(DeserializeError::serializer_error())
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<String, DeserializeError> {
        Err(DeserializeError::serializer_error())
    }

    key_reject!(serialize_bool, _value: bool);
    key_reject!(serialize_i8, _value: i8);
    key_reject!(serialize_i16, _value: i16);
    key_reject!(serialize_i32, _value: i32);
    key_reject!(serialize_i64, _value: i64);
    key_reject!(serialize_i128, _value: i128);
    key_reject!(serialize_u8, _value: u8);
    key_reject!(serialize_u16, _value: u16);
    key_reject!(serialize_u32, _value: u32);
    key_reject!(serialize_u64, _value: u64);
    key_reject!(serialize_u128, _value: u128);
    key_reject!(serialize_f32, _value: f32);
    key_reject!(serialize_f64, _value: f64);
    key_reject!(serialize_char, _value: char);
    key_reject!(serialize_bytes, _value: &[u8]);
    key_reject!(serialize_none);
    key_reject!(serialize_unit);
    key_reject!(serialize_unit_struct, _name: &'static str);
    key_reject!(
        serialize_unit_variant,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str
    );
    key_reject!(compound serialize_seq, _len: Option<usize>);
    key_reject!(compound serialize_tuple, _len: usize);
    key_reject!(compound serialize_tuple_struct, _name: &'static str, _len: usize);
    key_reject!(
        compound serialize_tuple_variant,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize
    );
    key_reject!(compound serialize_map, _len: Option<usize>);
    key_reject!(compound serialize_struct, _name: &'static str, _len: usize);
    key_reject!(
        compound serialize_struct_variant,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize
    );
}
