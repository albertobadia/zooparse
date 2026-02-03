# ADR-0001: Binary Format

## Status

Accepted

## Context

We need a data storage format that supports:
- Fast reads without full deserialization
- Efficient storage for structured data
- Cross-language compatibility

Options considered:
1. **JSON** - Human readable, but slow parsing and large size
2. **MessagePack** - Compact, but requires full deserialization
3. **Protocol Buffers** - Fast, but requires schema
4. **Custom binary** - Full control over trade-offs

## Decision

Use a custom binary format with:
- Fixed 8-byte alignment for all values
- Little-endian byte order
- Type tags as first byte of each value
- Length-prefixed variable data

## Consequences

### Positive
- Zero-copy reads via memory mapping
- Predictable memory layout
- No external schema required
- Direct pointer arithmetic for navigation

### Negative
- Not human readable
- Custom tooling required for inspection
- Platform-specific considerations for endianness

## References

- [File Format Specification](../file-format.md)
