# ZooParse

A high-performance, append-only binary data format with zero-copy reads and transactional writes.

## Features

- **Zero-copy reads** via memory mapping
- **Transactional writes** with append-only semantics
- **Rich type system** including primitives, strings, arrays, objects, and packed arrays
- **MVCC support** for concurrent read/write access
- **Crash-safe** with checksum-validated footers

## Installation

```bash
pip install zooparse
```

## Quick Start

```python
from zooparse import ZooReader, ZooWriter

# Write data
writer = ZooWriter("data.zoo")
offset = writer.write({
    "name": "Alice",
    "scores": [95, 87, 92],
    "active": True
})
writer.commit(offset)

# Read data
reader = ZooReader("data.zoo")
print(reader.root)  # {'active': True, 'name': 'Alice', 'scores': [95, 87, 92]}
```

## Documentation

- [Getting Started](docs/getting-started.md) - Installation and basic usage
- [API Reference](docs/api-reference.md) - Complete API documentation
- [File Format](docs/file-format.md) - Binary format specification
- [Examples](examples/) - Code examples from basic to advanced

## Architecture Decisions

All major design decisions are documented as ADRs:

- [ADR-0001: Binary Format](docs/adr/0001-binary-format.md)
- [ADR-0002: Append-Only Storage](docs/adr/0002-append-only.md)
- [ADR-0003: Memory Mapping](docs/adr/0003-memory-mapping.md)
- [ADR-0004: Type System](docs/adr/0004-type-system.md)
- [ADR-0005: Transactional Commits](docs/adr/0005-transactional-commits.md)
- [ADR-0006: Footer Chain](docs/adr/0006-footer-chain.md)
- [ADR-0007: Object Key Ordering](docs/adr/0007-object-key-ordering.md)

## Development

```bash
# Setup
uv sync

# Build
uv run maturin develop

# Test
uv run pytest

# Lint
sh lint.sh
```

## License

MIT
