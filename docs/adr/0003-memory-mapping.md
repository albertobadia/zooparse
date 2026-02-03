# ADR-0003: Memory Mapping

## Status

Accepted

## Context

We need efficient read access that:
- Minimizes memory copies
- Handles large files gracefully
- Provides fast random access

Options considered:
1. **Read into buffer** - Simple, but copies all data
2. **Streaming** - Low memory, but no random access
3. **Memory mapping (mmap)** - Zero-copy, but OS-dependent

## Decision

Use memory mapping (`mmap`) for reads:
- File is mapped directly into process address space
- OS handles paging transparently
- Data accessed via pointer arithmetic

## Consequences

### Positive
- True zero-copy: data stays in kernel page cache
- Automatic memory management by OS
- Excellent performance for random access
- Handles files larger than RAM

### Negative
- Platform-specific behavior
- 32-bit systems limited to ~2GB files
- Requires careful handling of file growth
- Unsafe code required in Rust

## Implementation

```rust
use memmap2::Mmap;

let file = File::open(path)?;
let mmap = unsafe { Mmap::map(&file)? };

// Direct access to bytes
let tag = mmap[offset];
```

Readers hold an immutable snapshot. To see new writes, call `refresh()`.
