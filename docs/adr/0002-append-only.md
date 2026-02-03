# ADR-0002: Append-Only Storage

## Status

Accepted

## Context

We need a write strategy that provides:
- Crash safety without complex recovery
- Support for concurrent readers
- Transaction isolation

Options considered:
1. **In-place updates** - Fast, but requires locking and journaling
2. **Copy-on-write** - Safe, but doubles storage temporarily
3. **Append-only** - Safe, simple, but grows file size

## Decision

Use append-only storage where:
- New data is always appended to the end
- Previous data is never modified
- Each commit adds a new footer pointing to new root
- Old footers form a chain for history

## Consequences

### Positive
- Crash-safe by design (incomplete writes are orphaned)
- Readers are never blocked by writers
- Full history preserved (enables time-travel)
- Simple implementation

### Negative
- File grows with each transaction
- Requires compaction for long-lived files
- More disk I/O for small updates

## Implementation

```
[Header][Data1][Footer1][Data2][Footer2][Data3][Footer3]
                   ↑          ↑              ↑
                   └──────────┴──────────────┘
                        Footer chain
```

The reader always finds the last valid footer by scanning from the end.
