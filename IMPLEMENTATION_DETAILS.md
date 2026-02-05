# ZooParse Implementation Details

This document defines the domain entities and their relationships for implementing the ZooParse format according to [RFC-001](file:///Users/bctm/Documents/zooparse/RFC.md).

---

## 1. General Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                     ZooParse File                           │
├─────────────────────────────────────────────────────────────┤
│  ┌─────────────────────────────────────────────────────┐    │
│  │            FILE HEADER (64 bytes)                   │    │
│  │  Magic | Version | CreatedAt | UUID | Reserved      │    │
│  └─────────────────────────────────────────────────────┘    │
│                            │                                │
│                            ▼                                │
│  ┌─────────────────────────────────────────────────────┐    │
│  │            DATA REGION (Variable)                   │    │
│  │                                                     │    │
│  │   ┌──────────┐ ┌──────────┐ ┌──────────┐           │    │
│  │   │Primitives│ │ Strings  │ │ Arrays   │           │    │
│  │   │Null,Bool │ │ Binary   │ │ Objects  │           │    │
│  │   │U8-U64    │ │          │ │ Packed   │           │    │
│  │   │I8-I64    │ │          │ │          │           │    │
│  │   │F32,F64   │ │          │ │          │           │    │
│  └──────────┘ └──────────┘ └──────────┘           │    │
│  └─────────────────────────────────────────────────────┘    │
│                            │                                │
│                            ▼                                │
│  ┌─────────────────────────────────────────────────────┐    │
│  │            FILE FOOTER (64 bytes)                   │    │
│  │  RootOffset | TxID | Checksum | PrevFooter | Magic  │    │
│  └─────────────────────────────────────────────────────┘    │
└─────────────────────────────────────────────────────────────┘
```

---

## 2. Main Entities

### 2.1 File Header

| Field        | Type       | Offset | Size | Description                              |
|--------------|------------|--------|--------|------------------------------------------|
| magic        | `[u8; 8]`  | 0      | 8      | Magic Bytes: `0x5A4F4F010D0A0000`        |
| file_uuid    | `[u8; 16]` | 8      | 16     | Unique file UUID                         |
| created_at   | `u64`      | 24     | 8      | UNIX Timestamp in nanoseconds            |
| version      | `u32`      | 32     | 4      | Format version (currently 1)             |
| reserved     | `[u8; 28]` | 36     | 28     | Reserved (zeros)                         |

**Total: 64 bytes (immutable)**

---

### 2.2 File Footer

| Field                  | Type       | Offset | Size | Description                                   |
|------------------------|------------|--------|--------|-----------------------------------------------|
| root_offset            | `u64`      | 0      | 8      | Offset to the root Object/Array               |
| transaction_id         | `u64`      | 8      | 8      | Monotonic ID of the last transaction          |
| checksum               | `u64`      | 16     | 8      | XXHash64 of footer bytes 0-55                 |
| previous_footer_offset | `u64`      | 24     | 8      | Offset to the previous footer (0 = none)      |
| reserved               | `[u8; 24]` | 32     | 24     | Reserved (zeros)                              |
| magic                  | `[u8; 8]`  | 56     | 8      | Same as header: `0x5A4F4F010D0A0000`          |

**Total: 64 bytes**

---

### 2.3 ZooType (Tag Enum)

Represents the type of each value. Occupies 1 byte.

```rust
#[repr(u8)]
enum ZooType {
    Null     = 0x00,
    Bool     = 0x01,
    U8       = 0x02,
    U16      = 0x03,
    U32      = 0x04,
    U64      = 0x05,
    I8       = 0x06,
    I16      = 0x07,
    I32      = 0x08,
    I64      = 0x09,
    F32      = 0x0A,
    F64      = 0x0B,
    String   = 0x0C,
    Binary   = 0x0D,
    Array    = 0x0E,
    Object   = 0x0F,
    PackedU8  = 0x10,
    PackedU16 = 0x11,
    PackedU32 = 0x12,
    PackedU64 = 0x13,
    PackedI8  = 0x14,
    PackedI16 = 0x15,
    PackedI32 = 0x16,
    PackedI64 = 0x17,
    PackedF32 = 0x18,
    PackedF64 = 0x19,
}
```

---

### 2.4 ZooValue (Value Union)

Represents any serializable value in the format.

```
                               ZooValue (enum)
                                    │
        ┌───────────────────────────┼───────────────────────────┐
        │                           │                           │
    Primitives               Variable Length              Compound
        │                           │                           │
    ┌───┴───┐                   ┌───┴───┐                   ┌───┴───┐
    │       │                   │       │                   │       │
 ┌──┴──┐ ┌──┴──┐             ┌──┴──┐ ┌──┴──┐             ┌──┴──┐ ┌──┴──┐
 │Null │ │Bool │             │Str  │ │Bin  │             │Array│ │Obj  │
 └─────┘ └─────┘             └─────┘ └─────┘             └─────┘ └─────┘

 ┌───────────────────────────────────────────────────────────────────┐
 │                        Numeric Types                              │
 ├─────────┬─────────┬─────────┬─────────┬─────────┬─────────────────┤
 │   U8    │   U16   │   U32   │   U64   │   I8    │   I16           │
 │   I32   │   I64   │   F32   │   F64   │         │                 │
 └─────────┴─────────┴─────────┴─────────┴─────────┴─────────────────┘

 ┌───────────────────────────────────────────────────────────────────┐
 │                       Packed Arrays                               │
 ├──────────┬──────────┬──────────┬──────────┬──────────┬────────────┤
 │ PackedU8 │ PackedU16│ PackedU32│ PackedU64│ PackedI8 │ PackedI16  │
 │ PackedI32│ PackedI64│ PackedF32│ PackedF64│          │            │
 └──────────┴──────────┴──────────┴──────────┴──────────┴────────────┘
```

---

## 3. Memory Layouts

### 3.1 Fixed-Size Primitives (8 bytes)

```
[ Tag (1B) ] [ Padding ] [ Value ]
```

| Type   | Padding | Value Size | Total |
|--------|---------|------------|-------|
| Null   | 7       | 0          | 8     |
| Bool   | 6       | 1          | 8     |
| U8/I8  | 6       | 1          | 8     |
| U16/I16| 5       | 2          | 8     |
| U32/I32| 3       | 4          | 8     |
| F32    | 3       | 4          | 8     |

### 3.2 16-byte Primitives

```
[ Tag (1B) ] [ Padding (7B) ] [ Value (8B) ]
```

| Type   | Padding | Value Size | Total |
|--------|---------|------------|-------|
| U64/I64| 7       | 8          | 16    |
| F64    | 7       | 8          | 16    |

### 3.3 Variable Length (String/Binary)

```
[ Tag (1B) ] [ Reserved (7B) ] [ Length (8B) ] [ Bytes... ] [ Padding ]
```

- Header: 16 fixed bytes
- Payload: `length` bytes
- Padding: `(64 - (offset + length) % 64) % 64` bytes

### 3.4 Array

```
[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B) ] [ Offset₀ (8B) ] [ Offset₁ (8B) ] ...
```

- Header: 16 bytes (tag + reserved + count)
- Offsets: `count × 8` bytes

### 3.5 Object

```
[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B) ]
  [ KeyOffset₀ (8B) ] [ ValOffset₀ (8B) ]
  [ KeyOffset₁ (8B) ] [ ValOffset₁ (8B) ]
  ...
```

- Header: 16 bytes
- Entries: `count × 16` bytes (key offset + value offset)
- **Invariant**: Keys lexicographically sorted, no duplicates

### 3.6 Packed Arrays

```
[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B) ] [ Value₀ ] [ Value₁ ] ... [ Padding ]
```

- Header: 16 bytes
- Data: `count × element_size` bytes
- Padding for 64-byte alignment

---

## 4. Entity Relationships

```
┌─────────────────────────────────────────────────────────────────────────┐
│                        ENTITY RELATIONSHIPS                             │
└─────────────────────────────────────────────────────────────────────────┘

    ZooFile
       │
       ├──────────────────┐ contains (1:1)
       │                  ▼
       │            FileHeader
       │
       ├──────────────────┐ contains (1:N)
       │                  ▼
       │             ZooValue ─────────────────────────┐
       │                 ▲                             │
       │                 │ root_offset (1:1)           │
       │                 │                             │
       └─────────────────┤ ends_with (1:1)             │
                         ▼                             │
                   FileFooter                          │
                         │                             │
                         │ previous_footer (0:1)       │
                         ▼                             │
                   FileFooter (previous)               │
                                                       │
    ┌──────────────────────────────────────────────────┘
    │
    ▼
  Object ────────────────────────────────────────────────┐
    │                                                    │
    ├─── key_offsets (1:N) ──────► ZooString             │
    │                                                    │
    └─── value_offsets (1:N) ───► ZooValue               │
                                                         │
  Array ─────────────────────────────────────────────────┤
    │                                                    │
    └─── item_offsets (1:N) ────► ZooValue ◄─────────────┘
```

---

## 5. Runtime Entities

### 5.1 ZooFile (File handling)

Represents an open ZooParse file.

| Field         | Type              | Description                           |
|---------------|-------------------|---------------------------------------|
| path          | `PathBuf`         | Path to the file                      |
| mmap          | `Mmap`            | Memory-mapped region                  |
| header        | `FileHeader`      | Parsed Header                         |
| current_footer| `FileFooter`      | Current Footer (snapshot)             |

### 5.2 ZooReader (Zero-copy reading)

Provides read-only access to the file.

| Field      | Type           | Description                              |
|------------|----------------|------------------------------------------|
| file       | `&ZooFile`     | Reference to the file                    |
| root       | `ValueRef`     | Reference to the root value              |

### 5.3 ZooWriter (Transactional writing)

Handles append-only writes with transactions.

| Field           | Type            | Description                            |
|-----------------|-----------------|----------------------------------------|
| file            | `File`          | File handle                            |
| buffer          | `Vec<u8>`       | Write buffer                           |
| next_offset     | `u64`           | Next write offset                      |
| transaction_id  | `u64`           | Current transaction ID                 |

### 5.4 ValueRef (Lazy value reference)

Represents a zero-copy reference to a value in the mmap.

| Field   | Type        | Description                               |
|---------|-------------|-------------------------------------------|
| offset  | `u64`       | Offset in the file                        |
| tag     | `ZooType`   | Value type                                |

---

## 6. Errors

```rust
#[derive(Debug, thiserror::Error)]
enum ZooError {
    #[error("Invalid magic bytes")]
    InvalidMagic,
    
    #[error("Unsupported format version {0} (expected 1)")]
    UnsupportedVersion(u32),
    
    #[error("Invalid footer checksum")]
    InvalidChecksum,
    
    #[error("Invalid UTF-8 in string at offset {0}")]
    InvalidUtf8(u64),
    
    #[error("Invalid tag byte: 0x{0:02X}")]
    InvalidTag(u8),
    
    #[error("Offset {0} out of bounds (file size: {1})")]
    OffsetOutOfBounds(u64, u64),
    
    #[error("Max nesting depth exceeded ({0} levels)")]
    MaxNestingExceeded(u8),
    
    #[error("String/Binary length exceeds limit: {0}")]
    LengthExceedsLimit(u64),
    
    #[error("Array/Object count exceeds limit: {0}")]
    CountExceedsLimit(u64),
    
    #[error("Duplicate key in object: {0}")]
    DuplicateKey(String),
    
    #[error("Object keys not sorted")]
    KeysNotSorted,
    
    #[error("Root must be Object or Array, found {0:?}")]
    InvalidRootType(ZooType),
    
    #[error("File appears corrupted: trailing garbage after footer")]
    TrailingGarbage,
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}
```

---

## 7. Limits and Constants

```rust
mod limits {
    pub const MAX_STRING_LENGTH: u64 = u32::MAX as u64;      // ~4.3 GB
    pub const MAX_BINARY_LENGTH: u64 = u32::MAX as u64;      // ~4.3 GB
    pub const MAX_ARRAY_COUNT: u64 = u32::MAX as u64;        // ~4.3 billion
    pub const MAX_OBJECT_COUNT: u64 = u32::MAX as u64;       // ~4.3 billion
    pub const MAX_PACKED_COUNT: u64 = u32::MAX as u64;       // ~4.3 billion
    pub const MAX_FILE_SIZE: u64 = (1 << 48) - 1;            // ~256 TB
    pub const MAX_NESTING_DEPTH: u8 = 255;
}

mod constants {
    pub const MAGIC: [u8; 8] = [0x5A, 0x4F, 0x4F, 0x01, 0x0D, 0x0A, 0x00, 0x00];
    pub const VERSION: u32 = 1;
    pub const HEADER_SIZE: usize = 64;
    pub const FOOTER_SIZE: usize = 64;
    pub const ALIGNMENT: usize = 64;
}
```

---

## 8. Operation Flow

### 8.1 Reading

```
READ FLOW:
══════════

  User                Reader              File               Mmap
   │                    │                  │                  │
   │  open(path)        │                  │                  │
   │───────────────────►│                  │                  │
   │                    │  mmap file       │                  │
   │                    │─────────────────►│                  │
   │                    │                  │  create mapping  │
   │                    │                  │─────────────────►│
   │                    │                  │                  │
   │                    │  read header @ 0 │                  │
   │                    │─────────────────►│                  │
   │                    │                  │                  │
   │                    │  read footer @ EOF-64               │
   │                    │─────────────────►│                  │
   │                    │                  │                  │
   │                    │  validate magic + checksum          │
   │                    │◄────────────────────────────────────│
   │                    │                  │                  │
   │                    │  [if invalid: scan backwards]       │
   │                    │                  │                  │
   │  ZooReader ready   │                  │                  │
   │◄───────────────────│                  │                  │
   │                    │                  │                  │
   │  get_root()        │                  │                  │
   │───────────────────►│                  │                  │
   │                    │  read at root_offset                │
   │                    │─────────────────────────────────────►
   │  ValueRef          │                  │                  │
   │◄───────────────────│                  │                  │
```

### 8.2 Writing

```
WRITE FLOW:
═══════════

  User                Writer              File               Buffer
   │                    │                  │                  │
   │  begin_transaction │                  │                  │
   │───────────────────►│                  │                  │
   │                    │  acquire lock    │                  │
   │                    │─────────────────►│                  │
   │                    │  read footer     │                  │
   │                    │─────────────────►│                  │
   │                    │                  │                  │
   │  write_value(v1)   │                  │                  │
   │───────────────────►│  serialize       │                  │
   │                    │─────────────────────────────────────►
   │  write_value(v2)   │                  │                  │
   │───────────────────►│  serialize       │                  │
   │                    │─────────────────────────────────────►
   │  ...               │                  │                  │
   │                    │                  │                  │
   │  commit()          │                  │                  │
   │───────────────────►│  create footer   │                  │
   │                    │─────────────────────────────────────►
   │                    │  append buffer   │                  │
   │                    │─────────────────►│◄─────────────────│
   │                    │  append footer   │                  │
   │                    │─────────────────►│                  │
   │                    │  fsync           │                  │
   │                    │─────────────────►│                  │
   │                    │  release lock    │                  │
   │                    │─────────────────►│                  │
   │  new transaction_id│                  │                  │
   │◄───────────────────│                  │                  │
```

---

## 9. Proposed Module Structure

```
src/zooparse_core/src/
├── lib.rs              # Entry point, PyO3 bindings
├── types/
├── mod.rs
│   ├── tag.rs          # ZooType enum
│   ├── value.rs        # ZooValue enum
│   ├── header.rs       # FileHeader
│   └── footer.rs       # FileFooter
├── io/
├── mod.rs
│   ├── reader.rs       # ZooReader, ValueRef
│   └── writer.rs       # ZooWriter, serialization
├── validation/
├── mod.rs
│   └── limits.rs       # Limit checks
├── error.rs            # ZooError
└── constants.rs        # Magic, version, sizes
```

---

## 10. Design Decisions

### 10.1 String Interning

**Decision**: Manual interning by the user.

The Writer returns the offset of each written value. The user can reuse that offset 
to point to the same value from multiple places.

```rust
let name_offset = writer.write_string("Alice")?;

let obj1 = writer.write_object(&[("name", name_offset)])?;
let obj2 = writer.write_object(&[("author", name_offset)])?; // reuse offset
```

**Rationale**: Consistent with the "No Implicit Magic" philosophy of the RFC.

---

### 10.2 UTF-8 Validation

**Decision**: Validate UTF-8 only on write.

The Reader assumes the file is valid if created with the official Writer.

**Rationale**: Maximum read performance, consistent with zero-copy.

---

### 10.3 Python API

**Decision**: Lazy loading with native Python types + ValueRef access.

Objects behave like Python types (`dict`, `list`) but read lazily from the mmap.
The user can access the underlying `ValueRef` if they need the offset or raw type.

```python
zoo_data = zooparse.open("data.zoo")
root = zoo_data.root                  # Lazy, acts like dict

name = root["user"]["name"]           # Read on demand -> str
ages = root["ages"]                   # Behaves like list

ref = root["user"]._ref               # Access to ValueRef (offset, tag)
```

---

### 10.4 Compaction

**Decision**: Available in CLI and API.

```bash
zooparse compact input.zoo output.zoo
```

```python
zooparse.compact("input.zoo", "output.zoo")
```

> [!WARNING]
> Compaction is a destructive operation that removes transaction history.
> After compacting, it's not possible to return to previous snapshots.

---

### 10.4.1 Repairing Corrupt Files

If a file is corrupt (e.g., incomplete write), `TrailingGarbage` is thrown.

Utilities available via CLI and API:

```bash
zooparse repair input.zoo output.zoo           # Copy to last valid snapshot
zooparse repair input.zoo output.zoo --tx=5    # Rollback to specific transaction
```

```python
zooparse.repair("input.zoo", "output.zoo")              # Last valid snapshot
zooparse.repair("input.zoo", "output.zoo", tx_id=5)     # Specific transaction
```

---

### 10.5 Memory Safety

**Decision**: Immutable snapshot with manual refresh.

- When opening the file, the current footer is copied to RAM (snapshot)
- The snapshot is immutable during the Reader's lifetime
- The user calls `.refresh()` to see new transactions
- The append-only model guarantees the snapshot remains valid

---

### 10.6 Python Writer API

**Decision**: Unified API with automatic conversion.

```python
with zooparse.open("data.zoo") as zoo_data:
    zoo_data.root = {"name": "Alice", "ages": [25, 30]}
```

- `with` statement performs automatic commit on exit
- Automatic conversion from Python types to ZooValue
- Additional methods exposed for fine-grained control (offset reuse)

---

### 10.7 Structure Cycles

**Decision**: Allow cycles, document the limit.

By manually reusing offsets, users can create cyclic graphs.
The Reader uses MAX_NESTING_DEPTH (255) to prevent infinite loops during traversal.

---

### 10.8 Refresh

**Decision**: Recreate entire mmap on `.refresh()`.

When the user calls `.refresh()`:
1. Current mmap is closed
2. New mmap of the entire file is created (it may have grown)
3. Current footer is read as the new snapshot

The cost of recreating the mmap is negligible (~microseconds) as the OS doesn't copy data.

---

### 10.9 Python Type Conversion

**Decision**: Default to maximum types with helpers for specifics.

| Python | ZooValue |
|--------|----------|
| `int` | I64 |
| `float` | F64 |
| `bool` | Bool |
| `None` | Null |
| `str` | String |
| `bytes` | Binary |
| `list` | Array |
| `dict` | Object |

For specific types:
```python
zoo.u8(255)      # → U8
zoo.f32(3.14)    # → F32
zoo.i16(-100)    # → I16
```

---

### 10.10 Packed Arrays

**Decision**: Explict helper only for now.

```python
zoo_data.root = {"values": zoo.packed_u64([1, 2, 3])}
```

Automatic numpy conversion is planned for future versions.

---

### 10.11 Opening Modes

**Decision**: Read + write, create if not exists.

```python
zooparse.open("data.zoo")  # Opens or creates, allows read and write
```

---

## 11. References

- [RFC-001: ZooParse Architecture](file:///Users/bctm/Documents/zooparse/RFC.md)
- [XXHash64](https://xxhash.com/) - Checksum algorithm
- [mmap](https://man7.org/linux/man-pages/man2/mmap.2.html) - Memory mapping

---

End of Implementation Details
