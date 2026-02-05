RFC-001: ZooParse Architecture & Data Format Specification

Status: Draft
Date: 2026-02-01
Target: High-performance data persistence & interchange.

1. Abstract

ZooParse is a binary, zero-copy, structural data format designed to replace JSON in high-throughput applications. Unlike traditional formats that require parsing (text-to-struct) or unpacking, ZooParse uses 64-bit offsets and memory mapping (mmap) to allow applications to navigate the file structure directly on disk/memory without serialization overhead.

2. Core Philosophy

1. The File IS the Database: No parsing step. The in-memory representation matches the on-disk representation.
2. Append-Only Concurrency: New data is always written to the end of the file. Writers never block readers.
3. Structural Navigation: Instead of blobs, the format natively understands Objects, Arrays, and primitives (u64, str, etc.).
4. No Implicit Magic: Strict typing (ZooType). No guessing. No hidden compression (speed > storage).
5. Little-Endian Byte Order: All multi-byte numeric values (u16, u32, u64, i8-i64, f32, f64) use little-endian encoding for maximum compatibility with modern CPU architectures (x86-64, ARM64, RISC-V).

3. Physical Layout

A ZooParse file consists of three regions:

[ FILE HEADER (64 bytes) ]
[ DATA REGION (Variable) ]  <-- New data is appended here
[ FILE FOOTER (64 bytes) ]  <-- Points to the current Root Object

3.1. File Header (Immutable)

Located at offset 0. Created once.

| Offset | Size | Type | Description                                            |
| ------ | ---- | ---- | ------------------------------------------------------ |
| 0      | 8    | u64  | Magic Bytes: 0x5A4F4F010D0A0000 ("ZOO\x01\r\n\0\0")    |
| 8      | 16   | [u8; 16] | File UUID: 16-byte raw UUID.                       |
| 24     | 8    | u64  | Created At: UNIX Timestamp in **nanoseconds**.         |
| 32     | 4    | u32  | Version: Format version (currently 1).                 |
| 36     | 28   | [u8] | Reserved: MUST be written as zeros.                    |

3.2. Data Region & ZooTypes

The data region contains a sequence of Values. Every value starts with a 1-byte Tag identifying its type.

The Primitive Enum (ZooType):

| Tag (u8) | Type   | Description      | Layout                                      | Total Size         |
| -------- | ------ | ---------------- | ------------------------------------------- | ------------------ |
| 0x00     | Null   | Empty value.     | `[ Tag (1B) ] [ Pad (7B) ]`                 | 8 bytes            |
| 0x01     | Bool   | Boolean.         | `[ Tag (1B) ] [ Pad (6B) ] [ Value (1B) ]`  | 8 bytes            |
| 0x02     | U8     | Unsigned 8-bit.  | `[ Tag (1B) ] [ Pad (6B) ] [ Value (1B) ]`  | 8 bytes            |
| 0x03     | U16    | Unsigned 16-bit. | `[ Tag (1B) ] [ Pad (5B) ] [ Value (2B) ]`  | 8 bytes            |
| 0x04     | U32    | Unsigned 32-bit. | `[ Tag (1B) ] [ Pad (3B) ] [ Value (4B) ]`  | 8 bytes            |
| 0x05     | U64    | Unsigned 64-bit. | `[ Tag (1B) ] [ Pad (7B) ] [ Value (8B) ]`  | 16 bytes           |
| 0x06     | I8     | Signed 8-bit.    | `[ Tag (1B) ] [ Pad (6B) ] [ Value (1B) ]`  | 8 bytes            |
| 0x07     | I16    | Signed 16-bit.   | `[ Tag (1B) ] [ Pad (5B) ] [ Value (2B) ]`  | 8 bytes            |
| 0x08     | I32    | Signed 32-bit.   | `[ Tag (1B) ] [ Pad (3B) ] [ Value (4B) ]`  | 8 bytes            |
| 0x09     | I64    | Signed 64-bit.   | `[ Tag (1B) ] [ Pad (7B) ] [ Value (8B) ]`  | 16 bytes           |
| 0x0A     | F32    | Float 32-bit.    | `[ Tag (1B) ] [ Pad (3B) ] [ Value (4B) ]`  | 8 bytes            |
| 0x0B     | F64    | Float 64-bit.    | `[ Tag (1B) ] [ Pad (7B) ] [ Value (8B) ]`  | 16 bytes           |
| 0x0C     | String | UTF-8 Text.      | See Section 3.3                             | Variable           |
| 0x0D     | Binary | Raw bytes.       | See Section 3.3                             | Variable           |
| 0x0E     | Array  | List of items.   | See Section 3.4                             | Variable           |
| 0x0F     | Object | Key-Value map.   | See Section 3.5                             | Variable           |
| 0x10-0x19| Packed | Typed arrays.    | See Section 3.6                             | Variable           |

Notes:
- **Bool values**: `0x00 = false`, `0x01 = true`. Other values are invalid.
- **All numeric values** use little-endian byte order.
- **Padding bytes** MUST be written as zeros. Readers SHOULD ignore padding.

Alignment Rule: All Values must start at an offset divisible by 64 (Cache Line alignment) to ensure CPU cache efficiency. Padding is added after the previous value if necessary.

Padding Calculation:
```
padding_bytes = (64 - (current_offset % 64)) % 64
```
Examples:
- After writing 5 bytes → padding = 59 bytes (to reach offset 64)
- After writing 64 bytes → padding = 0 bytes (already aligned)
- After writing 100 bytes → padding = 28 bytes (to reach offset 128)


3.3. Variable Length Data (String / Binary)

Used for types 0x0C (String) and 0x0D (Binary).

[ Tag (1B) ] [ Reserved (7B) ] [ Length (8B, u64) ] [ Bytes... ] [ Padding ]

• Tag: 0x0C or 0x0D.
• Reserved: 7 bytes. MUST be written as zeros. Readers SHOULD ignore.
• Length: Number of bytes in the payload (little-endian u64).
• Bytes: The raw data.
• Padding: Zeros to align the next value to 64 bytes.

**String Validation (Tag 0x0C):**
- Writers MUST ensure the Bytes field contains valid UTF-8.
- Readers MAY assume strings are valid UTF-8 if produced by a compliant writer.
- Readers ARE NOT REQUIRED to validate UTF-8 upon access (to preserve zero-copy performance), but MAY do so in debug/strict modes.
- For arbitrary binary data, use Binary (0x0D) instead.

3.4. Arrays (Type 0x0E)

A contiguous list of offsets pointing to other values.

[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B, u64) ] [ Offset 0 (8B) ] [ Offset 1 (8B) ] ...

• Tag: 0x0E.
• Reserved: 7 bytes. MUST be written as zeros. Readers SHOULD ignore.
• Count: Number of elements.

3.5. Objects (Type 0x0F)

Objects are key-value maps where keys are Strings and values are Offsets to other Values.
To allow binary search, keys MUST be sorted lexicographically.

[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B, u64) ]
   [ KeyOffset 0 (8B) ] [ ValOffset 0 (8B) ]
   [ KeyOffset 1 (8B) ] [ ValOffset 1 (8B) ]
   ...

• Tag: 0x0F
• Reserved: 7 bytes. MUST be written as zeros. Readers SHOULD ignore.
• Count: Number of Key-Value pairs
• KeyOffset N: Offset to a String Value (0x0C) acting as the key
• ValOffset N: Offset to the Value associated with the key

Key Ordering: Keys MUST be sorted lexicographically (byte-wise comparison of UTF-8 strings).
Duplicate Keys: Duplicate keys are **FORBIDDEN**. An Object with duplicate keys is invalid.

An Object with unsorted keys or duplicate keys is considered invalid, and readers MUST reject such files with an error.

Lookup complexity is O(log n) via binary search on sorted keys.

3.6. Packed Arrays (Types 0x10-0x19)

For performance-critical scenarios with homogeneous numeric data, Packed Arrays store values contiguously without per-element tags or offsets. This enables true zero-copy access and optimal cache locality.

| Tag  | Type       | Element Size | Description                    |
| ---- | ---------- | ------------ | ------------------------------ |
| 0x10 | PackedU8   | 1 byte       | Contiguous u8 values           |
| 0x11 | PackedU16  | 2 bytes      | Contiguous u16 values (LE)     |
| 0x12 | PackedU32  | 4 bytes      | Contiguous u32 values (LE)     |
| 0x13 | PackedU64  | 8 bytes      | Contiguous u64 values (LE)     |
| 0x14 | PackedI8   | 1 byte       | Contiguous i8 values           |
| 0x15 | PackedI16  | 2 bytes      | Contiguous i16 values (LE)     |
| 0x16 | PackedI32  | 4 bytes      | Contiguous i32 values (LE)     |
| 0x17 | PackedI64  | 8 bytes      | Contiguous i64 values (LE)     |
| 0x18 | PackedF32  | 4 bytes      | Contiguous f32 values (IEEE754)|
| 0x19 | PackedF64  | 8 bytes      | Contiguous f64 values (IEEE754)|

**Layout:**
```
[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B, u64) ] [ Value0 ] [ Value1 ] ... [ Padding ]
```

• Tag: 0x10-0x19 (identifies element type)
• Reserved: 7 bytes. MUST be zeros.
• Count: Number of elements (not bytes).
• Values: Contiguous, no per-element tags. Directly mappable to `&[T]` in Rust or `T*` in C.
• Padding: Zeros to align the next value to 64 bytes.

**Example - PackedU64 with 1 million elements:**
- Header: 16 bytes (Tag + Reserved + Count)
- Data: 8,000,000 bytes (1M × 8 bytes)
- Total: ~8 MB

Compare to generic Array (0x0E) with same data:
- Offsets: 8,000,000 bytes
- Values: 16,000,000 bytes (1M × 16 bytes per boxed U64)
- Total: ~24 MB (3× larger, plus cache-unfriendly pointer chasing)

**When to use:**
- Use **Array (0x0E)** for heterogeneous data or mixed types
- Use **Packed Arrays** for large homogeneous numeric datasets (vectors, matrices, time series)

3.7. File Footer

The file footer determines the "Current State" of the database. It is always located at the very end of the file (Filesize - 64 bytes).

| Offset | Size | Type | Description                                            |
| ------ | ---- | ---- | ------------------------------------------------------ |
| 0      | 8    | u64  | Root Offset: Pointer to the root Object (0x0F) or Array (0x0E). MUST NOT point to primitive types. |
| 8      | 8    | u64  | Transaction ID: Monotonic ID of the last commit.       |
| 16     | 8    | u64  | Checksum: XXHash64 of the footer itself (bytes 0-55).  |
| 24     | 8    | u64  | Previous Footer Offset: Offset to the previous footer. Value 0 indicates no previous footer (note: offset 0 is always the file header, never a footer). |
| 32     | 24   | [u8] | Reserved: MUST be written as zeros. Readers SHOULD ignore. |
| 56     | 8    | u64  | Magic Bytes: Same as header (0x5A4F4F010D0A0000).      |

4. Transaction & Concurrency

ZooParse uses an append-only MVCC model.

4.1. Reading

Readers MUST handle the case where a write is in progress (race condition safety).

1. Open file, get file size.
2. Seek to (EOF - 64).
3. Read 64 bytes as candidate Footer.
4. Verify Magic Bytes (offset 56) AND Checksum (offset 16).
   - **If BOTH valid** → This is the current footer. Proceed to step 5.
   - **If EITHER invalid** → A write may be in progress. Scan backwards:
     a. Try (EOF - 128), then (EOF - 192), etc.
     b. Continue until a valid footer is found.
     c. If no valid footer found before reaching the header → File is corrupt.
5. Read Root Offset from the valid Footer.
6. Traverse structure from Root Offset using mmap.

This algorithm ensures readers always find the last **committed** transaction, even if a writer is actively appending data.

4.2. Writing (Commit)
1. Acquire exclusive write lock.
   - Writers MUST use an OS-level file lock (advisory).
   - Lock MUST be automatically released by the OS if the process terminates.
   - Implementations SHOULD use appropriate mechanisms (e.g., flock/fcntl on POSIX, LockFileEx on Windows).
2. Read current file size and last footer to get previous Transaction ID.
3. Serialize new data (Strings, Arrays, Objects) to a buffer.
   - Root MUST be an Object (0x0F) or Array (0x0E).
   - Validate all String values contain valid UTF-8.
4. Append buffer to file (Data Region).
5. Create new Footer:
   - Root Offset → points to new root
   - Transaction ID → previous TX ID + 1 (or higher)
   - Previous Footer Offset → offset of previous footer
   - Checksum → XXHash64 of footer bytes 0-55
6. Append Footer (64 bytes).
7. Flush/Fsync.
8. Release lock.

If a writer crashes before step 6, the old footer remains valid at `OLD_EOF - 64`. The appended garbage data is ignored by readers because the Footer pointer hasn't moved.

4.3. SWMR (Single-Writer, Multiple-Reader) Semantics

ZooParse guarantees consistent reads via snapshot isolation:

**Reader Behavior:**
1. When a reader opens a file, it reads the current footer (at `EOF - 64`).
2. This footer defines the reader's **snapshot** of the database.
3. All subsequent reads use this snapshot. Changes made by writers after the reader opened the file are NOT visible.
4. To see newer transactions, the reader must explicitly:
   - Re-read the footer (refresh operation), OR
   - Close and reopen the file.

**Writer Behavior:**
- Only ONE writer can hold the lock at a time.
- Writers append new data and a new footer without modifying existing data.
- Readers continue to use their snapshot (old footer) even as the file grows.

**Consistency Guarantee:**
- Readers always see a consistent, complete transaction.
- No partial writes are ever visible (atomicity via footer append).
- Writers do not block readers.

5. Performance Characteristics

5.1. Reads (Zero-Copy & Random Access)
- **Zero-Copy**: ZooParse relies on `mmap`. The kernel maps the file directly into process memory. There is no parsing phase, and no memory allocation for deserialized objects.
- **Lazy Loading**: Data is paged in by the OS only when accessed. Reading a single field from a 1TB file requires reading only 4KB (one page) from disk.
- **O(log n) Lookups**: Since Object keys are sorted, looking up a field by name uses binary search.

5.2. Writes (Append-Only Throughput)
- **Sequential writes**: Data is always appended. This leverages the maximum write throughput of modern SSDs and HDDs.
- **Non-Blocking**: Readers see a consistent snapshot defined by the Footer. Writing new data does not interfere with active readers (Single-Writer, Multi-Reader).
- **Preparation Cost**: Writing an Object requires buffering all keys/values in memory first to sort the keys and calculate offsets. This makes the format write-heavy on memory implementation-wise compared to streaming formats, but guarantees read optimality.

6. Limits and Restrictions

To ensure robust implementations and early detection of corrupted files, ZooParse enforces the following limits:

| Limit                        | Value                | Rationale                                                  |
| ---------------------------- | -------------------- | ---------------------------------------------------------- |
| Max String/Binary Length     | 2^32 - 1 bytes       | ≈4.3 GB. Prevents excessive memory allocation.             |
| Max Array/Object Count       | 2^32 - 1 elements    | ≈4.3 billion items. Practical limit for in-memory indexing.|
| Max Packed Array Count       | 2^32 - 1 elements    | ≈4.3 billion. Same as generic arrays.                      |
| Max File Size                | 2^48 - 1 bytes       | ≈256 TB. Allows for very large databases with headroom.    |
| Max Nesting Depth            | 255 levels           | Prevents stack overflow during recursive traversal.        |

Readers and writers MUST validate these limits and reject files or operations that exceed them.

7. Error Handling and Data Integrity

7.1. Format Version Validation

ZooParse uses strict versioning. Readers MUST reject files with a version field != 1 with a clear error message:
```
Error: Unsupported format version X (expected 1)
```

This simplifies implementation and ensures predictable behavior. Future versions may introduce backward compatibility as needed.

7.2. Checksum Validation

The Footer contains a checksum (XXHash64) of bytes 0-55 of the footer itself. This ensures:
- Detection of incomplete writes
- Detection of footer corruption

The checksum does NOT cover the Data Region. This design prioritizes zero-copy read performance over comprehensive corruption detection.

7.3. Corruption Detection

Readers SHOULD validate:
- Magic bytes in Header (offset 0) and Footer (offset 56 of footer)
- Footer checksum
- File size consistency: `file_size == (last_valid_footer_offset + 64)`

If the file size does not match the expected size after the last valid footer, the file has trailing garbage (likely from a crashed write). Readers SHOULD:
- Issue a warning or error indicating corruption
- In permissive mode: ignore the garbage and read the last valid state
- In strict mode: reject the file

7.4. Repair Tool

Files with trailing garbage can be repaired using:
```bash
zooparse repair <filename>
```
This tool truncates the file to `last_valid_footer_offset + 64`, removing any incomplete write data.

8. Transaction ID Semantics

The Transaction ID field in the footer serves multiple purposes:

1. **Debugging and Logging**: Uniquely identifies each committed state of the file.
2. **Conflict Detection**: In multi-process scenarios, detect when another process has modified the file.
3. **Time-Travel Queries**: Combined with the Previous Footer Offset, allows traversing the history of the file:
   ```
   Current Footer → TX 100 → Previous Footer @ offset X
                 → TX 99  → Previous Footer @ offset Y
                 → TX 98  → ...
   ```

The Transaction ID MUST be monotonically increasing. Writers SHOULD increment it by 1 for each commit, though larger increments are permitted.

9. Maintenance Operations

9.1. File Compaction

Over time, append-only writes create files containing historical data and multiple footers. To reclaim space:

**Manual Offline Compaction:**
```bash
zooparse compact input.zoo output.zoo
```

This operation:
1. Reads the current state (last footer)
2. Writes a new file containing only the current data
3. Results in a clean file with no history

Compaction MUST be performed offline (no active readers/writers on the input file).

9.2. Garbage Collection After Crash

If a writer crashes during a commit (before writing the footer), the file will contain trailing garbage. This garbage:
- Does NOT affect readers (they stop at the last valid footer)
- CAN be cleaned using `zooparse repair` (see Section 7.4)
- SHOULD be detected and reported by readers in strict validation mode

10. Design Rationale

ZooParse is designed for workloads where:
- **Read performance is critical**: Zero-copy, mmap-based access
- **Write throughput matters more than write latency**: Append-only design favors SSDs
- **Structured data is the norm**: Not optimized for opaque blobs
- **Simplicity over features**: No compression, no schema evolution, no partial updates

Compared to alternatives:
- **vs JSON**: No parsing, binary format, random access
- **vs FlatBuffers/Cap'n Proto**: No schema required, simpler format, native database semantics
- **vs SQLite**: No SQL engine, zero-copy reads, simpler concurrency (SWMR)
- **vs MessagePack/BSON**: First-class Object/Array navigation, alignment for performance

11. Advanced Structures & Interning

ZooParse supports Directed Acyclic Graphs (DAGs). 
- **Interning**: Multiple Objects or Arrays may point to the same value offset (e.g., deduplicating common strings).
- **Cycles**: While the format allows graph structures, cycles are implicitly handled by the **Max Nesting Depth** limit (Section 6). Readers tracking depth will naturally error on infinite loops.

12. Standard Identification

- **File Extension**: `.zoo`
- **MIME Type**: `application/vnd.zooparse`


Appendix A: Byte-Level Example

Example: Encoding `{"age": 30, "name": "Alice"}`

Note: Keys are sorted lexicographically ("age" < "name").

**File Structure:**
```
[ FILE HEADER (64 bytes) ]
[ DATA REGION ]
  - String "age"     @ offset 64
  - String "name"    @ offset 80
  - String "Alice"   @ offset 96
  - U64 value 30     @ offset 112
  - Object (root)    @ offset 120
[ FILE FOOTER (64 bytes) ]
```

**Detailed Byte Layout:**

```
Offset  | Hex Bytes                        | Description
--------+----------------------------------+---------------------------------------
HEADER (64 bytes)
0x0000  | 5A 4F 4F 01 0D 0A 00 00          | Magic: "ZOO\x01\r\n\0\0"
0x0008  | XX XX .. XX (16 bytes)           | File UUID: [u8; 16] raw bytes
0x0018  | XX XX XX XX XX XX XX XX          | Created At: UNIX timestamp (nanoseconds, u64)
0x0020  | 01 00 00 00                      | Version: 1 (u32, little-endian)
0x0024  | 00 00 .. 00 (28 bytes)           | Reserved (zeros)

DATA REGION
0x0040  | 0C                               | Tag: String (0x0C)
0x0041  | 00 00 00 00 00 00 00             | Reserved: 7 bytes (zeros)
0x0048  | 03 00 00 00 00 00 00 00          | Length: 3 (u64, little-endian)
0x0050  | 61 67 65                         | Bytes: "age"
0x0053  | 00 00 00 00 00                   | Padding: 5 bytes (to reach 0x0058)

0x0058  | 0C                               | Tag: String (0x0C)
0x0059  | 00 00 00 00 00 00 00             | Reserved: 7 bytes (zeros)
0x0060  | 04 00 00 00 00 00 00 00          | Length: 4 (u64)
0x0068  | 6E 61 6D 65                      | Bytes: "name"
0x006C  | 00 00 00 00                      | Padding: 4 bytes (to reach 0x0070)

0x0070  | 0C                               | Tag: String (0x0C)
0x0071  | 00 00 00 00 00 00 00             | Reserved: 7 bytes (zeros)
0x0078  | 05 00 00 00 00 00 00 00          | Length: 5 (u64)
0x0080  | 41 6C 69 63 65                   | Bytes: "Alice"
0x0085  | 00 00 00                         | Padding: 3 bytes (to reach 0x0088)

0x0088  | 05                               | Tag: U64 (0x05)
0x0089  | 00 00 00 00 00 00 00             | Padding: 7 bytes (to reach 0x0090)
0x0090  | 1E 00 00 00 00 00 00 00          | Value: 30 (u64, little-endian)

0x0098  | 0F                               | Tag: Object (0x0F)
0x0099  | 00 00 00 00 00 00 00             | Reserved: 7 bytes (zeros)
0x00A0  | 02 00 00 00 00 00 00 00          | Count: 2 key-value pairs (u64)
0x00A8  | 40 00 00 00 00 00 00 00          | KeyOffset[0]: 0x0040 → "age" (u64)
0x00B0  | 88 00 00 00 00 00 00 00          | ValOffset[0]: 0x0088 → 30 (u64)
0x00B8  | 58 00 00 00 00 00 00 00          | KeyOffset[1]: 0x0058 → "name" (u64)
0x00C0  | 70 00 00 00 00 00 00 00          | ValOffset[1]: 0x0070 → "Alice" (u64)

FOOTER (64 bytes) starts at file end - 64
0x00C8  | 98 00 00 00 00 00 00 00          | Root Offset: 0x0098 → Object (u64)
0x00D0  | 01 00 00 00 00 00 00 00          | Transaction ID: 1 (u64)
0x00D8  | XX XX XX XX XX XX XX XX          | Checksum: XXHash64 of footer bytes 0-55
0x00E0  | 00 00 00 00 00 00 00 00          | Previous Footer Offset: 0 (first footer)
0x00E8  | 00 00 .. 00 (24 bytes)           | Reserved (zeros)
0x0100  | 5A 4F 4F 01 0D 0A 00 00          | Magic: Same as header
```

Total file size: 0x0108 (264 bytes)

---

End of RFC-001