# Architecture

## Overview

ZooParse is a binary format for structured data with zero-copy reads via memory mapping and append-only writes for crash safety.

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
│  │   Primitives, Strings, Binary, Arrays, Objects,     │    │
│  │   Packed Arrays, BigLists                           │    │
│  │                                                     │    │
│  └─────────────────────────────────────────────────────┘    │
│                            │                                │
│                            ▼                                │
│  ┌─────────────────────────────────────────────────────┐    │
│  │            FILE FOOTER (64 bytes)                   │    │
│  │  RootOffset | TxID | Checksum | PrevFooter | Magic  │    │
│  └─────────────────────────────────────────────────────┘    │
└─────────────────────────────────────────────────────────────┘
```

## Entity Relationships

```
    ZooFile
       │
       ├──── contains (1:1) ────► FileHeader
       │
       ├──── contains (1:N) ────► ZooValue ◄──────────────┐
       │                              ▲                    │
       │                              │ root_offset        │
       │                              │                    │
       └──── ends_with (1:1) ───► FileFooter               │
                                      │                    │
                                      │ previous_footer    │
                                      ▼                    │
                                FileFooter (chain)         │
                                                           │
  Object ──── key_offsets ────► ZooString                   │
       └──── value_offsets ──► ZooValue ───────────────────┘
                                                           │
  Array ──── item_offsets ───► ZooValue ───────────────────┘
```

## Runtime Components

### ZooReader

Provides read-only access via memory mapping. Opens the file, validates the footer chain, and exposes the root value as a lazy `ValueRef`.

| Field | Type | Description |
|-------|------|-------------|
| mmap | `Mmap` | Memory-mapped file region |
| current_footer | `FileFooter` | Snapshot of the active footer |
| py_string_cache | `ShardedTinyCache` | LRU cache for Python string objects |

### ZooWriter

Handles append-only writes with transactional commits.

| Field | Type | Description |
|-------|------|-------------|
| file | `File` | File handle for writing |
| buffer | `Vec<u8>` | In-memory write buffer |
| next_offset | `u64` | Next write position |
| transaction_id | `u64` | Current transaction counter |

### ValueRef

A zero-copy reference to a value in the memory-mapped file. Does not allocate or copy data until the value is materialized into a Python object.

| Field | Type | Description |
|-------|------|-------------|
| reader | `&ZooReader` | Reference to the reader |
| offset | `u64` | Byte offset in the file |

## Operation Flows

### Reading

```
  User                Reader              File               Mmap
   │  open(path)        │                  │                  │
   │───────────────────►│  mmap file       │                  │
   │                    │─────────────────►│  create mapping  │
   │                    │                  │─────────────────►│
   │                    │  read footer @ EOF-64               │
   │                    │  validate magic + checksum          │
   │                    │  [if invalid: scan backwards]       │
   │  ZooReader ready   │                  │                  │
   │◄───────────────────│                  │                  │
   │  get_root()        │                  │                  │
   │───────────────────►│  read at root_offset ──────────────►│
   │  ValueRef (lazy)   │                  │                  │
   │◄───────────────────│                  │                  │
```

### Writing

```
  User                Writer              File               Buffer
   │  write_value(v)    │                  │                  │
   │───────────────────►│  serialize ─────────────────────────►│
   │  offset            │                  │                  │
   │◄───────────────────│                  │                  │
   │  commit(offset)    │                  │                  │
   │───────────────────►│  create footer ─────────────────────►│
   │                    │  append buffer ──►│◄─────────────────│
   │                    │  append footer ──►│                  │
   │                    │  fsync ──────────►│                  │
   │  transaction_id    │                  │                  │
   │◄───────────────────│                  │                  │
```

## Design Decisions

### Lazy Loading

Values are not deserialized until accessed. The Python API returns `ValueRef` objects that behave like native Python types (`dict`, `list`) but read from the mmap on demand.

```python
zoo = zooparse.open("data.zoo")
root = zoo.root              # Lazy ValueRef, no data read yet
name = root["user"]["name"]  # Reads only the bytes needed for this path
```

### UTF-8 Validation

UTF-8 is validated only on write. The reader assumes valid data if created with the official writer, maximizing read performance.

### String Interning

Manual interning by the user. The writer returns offsets that can be reused to point multiple locations to the same string value.

```python
writer = ZooWriter("data.zoo")
name_off = writer.write("Alice")
obj1 = writer.write({"name_offset": name_off})
obj2 = writer.write({"author_offset": name_off})  # reuses same bytes
```

### Memory Safety

The reader takes an immutable snapshot of the footer on open. The snapshot remains valid for the reader's lifetime due to the append-only model. Call `.refresh()` to see new transactions.

### BigList (B-tree Arrays)

Large lists are stored as B-trees with configurable page sizes. This enables O(log N) random access and O(N) sequential iteration without loading the entire list into memory.

## Module Structure

```
src/zooparse_core/src/
├── lib.rs                  # Entry point, PyO3 module definition
├── constants.rs            # Magic bytes, sizes, limits
├── error.rs                # ZooError enum
├── types/
│   ├── tag.rs              # ZooType enum (type tags)
│   ├── value.rs            # ZooValue enum (in-memory values)
│   ├── header.rs           # FileHeader
│   └── footer.rs           # FileFooter
├── io/
│   ├── reader.rs           # ZooReader (mmap-based)
│   ├── builder.rs          # BigListBuilder
│   ├── cache.rs            # ShardedTinyCache for string interning
│   ├── writer/
│   │   ├── mod.rs          # ZooWriter
│   │   ├── primitives.rs   # Primitive serialization
│   │   └── complex.rs      # Array/Object/Packed serialization
│   └── value_ref/
│       ├── mod.rs          # ValueRef (zero-copy access)
│       ├── primitives.rs   # Primitive deserialization
│       ├── collections.rs  # Array/Object access
│       ├── packed.rs       # Packed array access
│       └── biglist.rs      # BigList B-tree traversal
└── python/
    ├── mod.rs              # PyO3 module registration
    ├── io.rs               # PyZooReader, PyZooWriter
    ├── conversion.rs       # Python ↔ ZooValue conversion
    ├── biglist.rs          # PyBigList builder
    └── value/
        ├── mod.rs          # PyValueRef (lazy Python proxy)
        └── types.rs        # Iterator, slice, packed types
```
