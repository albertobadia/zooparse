# Getting Started

## Installation

### From PyPI

```bash
pip install zooparse
```

### From Source

```bash
git clone https://github.com/youruser/zooparse.git
cd zooparse
uv sync
uv run maturin develop
```

## Basic Usage

### Writing Data

```python
from zooparse import ZooWriter

# Create a new file
writer = ZooWriter("mydata.zoo")

# Write any JSON-compatible data structure
data = {
    "users": [
        {"name": "Alice", "age": 30},
        {"name": "Bob", "age": 25}
    ],
    "version": 1
}

offset = writer.write(data)
tx_id = writer.commit(offset)
print(f"Committed transaction {tx_id}")
```

### Reading Data

```python
from zooparse import ZooReader

reader = ZooReader("mydata.zoo")

# Access the root data
print(reader.root)

# Check transaction ID
print(f"Transaction: {reader.transaction_id}")
```

### Using Context Manager

```python
from zooparse import ZooWriter

with ZooWriter("config.zoo") as writer:
    offset = writer.write({"setting": "value"})
    writer.commit(offset)
```

## Supported Types

| Python Type | ZooParse Type |
|-------------|---------------|
| `None` | Null |
| `bool` | Bool |
| `int` | I64 |
| `float` | F64 |
| `str` | String |
| `bytes` | Binary |
| `list` | Array |
| `dict` | Object |

## Multiple Transactions

ZooParse is append-only. Each `commit()` creates a new transaction without overwriting previous data:

```python
from zooparse import ZooWriter, ZooReader

writer = ZooWriter("log.zoo")

# First transaction
offset = writer.write({"event": "start"})
writer.commit(offset)  # tx_id = 1

# Second transaction
offset = writer.write({"event": "update"})
writer.commit(offset)  # tx_id = 2

# Reader sees the latest transaction
reader = ZooReader("log.zoo")
print(reader.transaction_id)  # 2
print(reader.root)  # {"event": "update"}
```

## Opening Existing Files

```python
from zooparse import ZooWriter

# Open existing file (don't create new)
writer = ZooWriter("existing.zoo", create=False)

# Append new transaction
offset = writer.write({"updated": True})
writer.commit(offset)
```

## Next Steps

- See [API Reference](api-reference.md) for complete documentation
- Check [Examples](../examples/) for more use cases
- Read [File Format](file-format.md) for technical details
