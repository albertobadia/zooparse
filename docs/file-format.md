# File Format Specification

## Overview

ZooParse uses a binary format optimized for:
- Zero-copy reads via memory mapping
- Append-only writes for crash safety
- Efficient navigation without full deserialization

## File Structure

```
┌─────────────────────────────────┐
│         Header (64 bytes)       │
├─────────────────────────────────┤
│                                 │
│         Data Region             │
│    (variable length, aligned)   │
│                                 │
├─────────────────────────────────┤
│         Footer (64 bytes)       │
├─────────────────────────────────┤
│      [Additional Data...]       │
├─────────────────────────────────┤
│      [Additional Footer...]     │
└─────────────────────────────────┘
```

## Header (64 bytes)

| Offset | Size | Field | Description |
|--------|------|-------|-------------|
| 0 | 8 | Magic | `ZOOPARSE` (0x5A4F4F5041525345) |
| 8 | 2 | Version | Format version (currently 1) |
| 10 | 6 | Reserved | Zero-filled |
| 16 | 16 | UUID | File unique identifier |
| 32 | 8 | Created | Creation timestamp (nanoseconds since epoch) |
| 40 | 24 | Reserved | Zero-filled |

## Footer (64 bytes)

| Offset | Size | Field | Description |
|--------|------|-------|-------------|
| 0 | 8 | Root Offset | Offset to root value |
| 8 | 8 | Transaction ID | Monotonically increasing |
| 16 | 8 | Checksum | XXHash64 of footer fields |
| 24 | 8 | Previous Footer | Offset to previous footer (0 if first) |
| 32 | 32 | Reserved | Zero-filled |

## Type Tags

| Tag | Type | Fixed Size |
|-----|------|------------|
| 0x00 | Null | 8 bytes |
| 0x01 | Bool | 8 bytes |
| 0x02 | U8 | 8 bytes |
| 0x03 | U16 | 8 bytes |
| 0x04 | U32 | 8 bytes |
| 0x05 | U64 | 16 bytes |
| 0x06 | I8 | 8 bytes |
| 0x07 | I16 | 8 bytes |
| 0x08 | I32 | 8 bytes |
| 0x09 | I64 | 16 bytes |
| 0x0A | F32 | 8 bytes |
| 0x0B | F64 | 16 bytes |
| 0x0C | String | Variable |
| 0x0D | Binary | Variable |
| 0x0E | Array | Variable |
| 0x0F | Object | Variable |
| 0x10-0x19 | Packed* | Variable |

## Value Layouts

### Primitives (8 or 16 bytes)

```
┌──────┬─────────┬───────────────┐
│ Tag  │ Padding │     Value     │
│ 1B   │ varies  │    varies     │
└──────┴─────────┴───────────────┘
```

### String / Binary

```
┌──────┬─────────┬──────────┬────────────┐
│ Tag  │ Padding │  Length  │    Data    │
│ 1B   │   7B    │    8B    │  Length B  │
└──────┴─────────┴──────────┴────────────┘
```

### Array

```
┌──────┬─────────┬──────────┬────────────────────┐
│ Tag  │ Padding │  Count   │  Offsets[Count]    │
│ 1B   │   7B    │    8B    │    Count × 8B      │
└──────┴─────────┴──────────┴────────────────────┘
```

### Object

```
┌──────┬─────────┬──────────┬─────────────────────────┐
│ Tag  │ Padding │  Count   │  Entries[Count]         │
│ 1B   │   7B    │    8B    │  Count × (8B + 8B)      │
└──────┴─────────┴──────────┴─────────────────────────┘

Entry = (key_offset: u64, value_offset: u64)
```

Keys are sorted lexicographically for O(log n) lookup.

## Alignment

All values start at 8-byte aligned offsets.

## Byte Order

All multi-byte values are little-endian.

## Limits

| Limit | Value |
|-------|-------|
| Max string length | 2³² - 1 bytes |
| Max binary length | 2³² - 1 bytes |
| Max array count | 2³² - 1 elements |
| Max object count | 2³² - 1 entries |
| Max file size | 2⁴⁸ - 1 bytes |
| Max nesting depth | 255 levels |
