# ADR-0004: Type System

## Status

Accepted

## Context

We need a type system that:
- Covers common data types
- Is efficient to serialize/deserialize
- Maps well to Python and other languages

Options considered:
1. **Minimal types** (null, bool, number, string, array, object)
2. **Rich types** (add integers, floats, binary, packed arrays)
3. **Extensible types** (user-defined schemas)

## Decision

Use a rich type system with 26 types:

### Primitives (12 types)
- Null, Bool
- U8, U16, U32, U64
- I8, I16, I32, I64
- F32, F64

### Variable-length (2 types)
- String (UTF-8)
- Binary (raw bytes)

### Compound (2 types)
- Array (heterogeneous)
- Object (string keys, sorted)

### Packed Arrays (10 types)
- PackedU8 through PackedF64

## Consequences

### Positive
- Precise numeric types preserve precision
- Packed arrays efficient for numeric data
- Binary type for raw data
- No schema required

### Negative
- More complex serialization logic
- Python only sees I64/F64 (loses precision info)
- 26 type tags to handle

## Type Tag Encoding

```
0x00 = Null    0x06 = I8     0x0C = String  0x12 = PackedU32
0x01 = Bool    0x07 = I16    0x0D = Binary  0x13 = PackedU64
0x02 = U8      0x08 = I32    0x0E = Array   0x14 = PackedI8
0x03 = U16     0x09 = I64    0x0F = Object  0x15 = PackedI16
0x04 = U32     0x0A = F32    0x10 = PackedU8  0x16 = PackedI32
0x05 = U64     0x0B = F64    0x11 = PackedU16 0x17-0x19 = Packed*
```
