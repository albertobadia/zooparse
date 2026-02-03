# API Reference

## ZooWriter

Writer for creating and appending to ZooParse files.

### Constructor

```python
ZooWriter(path: str, create: bool = True)
```

**Parameters:**
- `path`: Path to the file
- `create`: If `True` (default), create file if it doesn't exist. If `False`, file must exist.

**Raises:**
- `IOError`: If file doesn't exist and `create=False`

### Methods

#### write(value) → int

Write a value to the file buffer and return its offset.

```python
offset = writer.write({"key": "value"})
```

**Parameters:**
- `value`: Any supported Python type (None, bool, int, float, str, bytes, list, dict)

**Returns:** Offset where the value was written

#### commit(root_offset) → int

Commit the current buffer as a new transaction.

```python
tx_id = writer.commit(offset)
```

**Parameters:**
- `root_offset`: Offset of the root value (returned by `write()`)

**Returns:** Transaction ID of the new commit

### Context Manager

ZooWriter supports the `with` statement:

```python
with ZooWriter("file.zoo") as writer:
    offset = writer.write(data)
    writer.commit(offset)
# Writer is automatically closed
```

---

## ZooReader

Reader for ZooParse files using memory mapping.

### Constructor

```python
ZooReader(path: str)
```

**Parameters:**
- `path`: Path to the file

**Raises:**
- `IOError`: If file doesn't exist
- `ValueError`: If file is corrupted or invalid

### Properties

#### root

The root value of the current transaction.

```python
data = reader.root  # Returns dict, list, or primitive
```

#### transaction_id

The current transaction ID.

```python
tx_id = reader.transaction_id  # Returns int
```

### Methods

#### refresh() → bool

Refresh the reader to see new transactions written by other writers.

```python
has_new_data = reader.refresh()
```

**Returns:** `True` if a new transaction was found, `False` otherwise

#### has_trailing_garbage() → bool

Check if there's trailing data after the last valid footer.

```python
if reader.has_trailing_garbage():
    print("File may have incomplete writes")
```

**Returns:** `True` if trailing garbage exists

---

## Type Mappings

### Python → ZooParse

| Python | ZooParse | Notes |
|--------|----------|-------|
| `None` | Null | |
| `True`/`False` | Bool | |
| `int` | I64 | 64-bit signed |
| `float` | F64 | 64-bit IEEE 754 |
| `str` | String | UTF-8 encoded |
| `bytes` | Binary | Raw bytes |
| `list` | Array | Heterogeneous |
| `dict` | Object | String keys only |

### ZooParse → Python

| ZooParse | Python | Notes |
|----------|--------|-------|
| Null | `None` | |
| Bool | `bool` | |
| U8-U64, I8-I64 | `int` | |
| F32, F64 | `float` | |
| String | `str` | |
| Binary | `bytes` | |
| Array | `list` | |
| Object | `dict` | Keys sorted |
| PackedU8-PackedF64 | `list` | Numeric lists |

---

## Errors

All errors are raised as Python exceptions:

| Error | Condition |
|-------|-----------|
| `IOError` | File not found, permission denied |
| `ValueError` | Invalid magic bytes, checksum mismatch, invalid UTF-8 |
| `RuntimeError` | Writer closed, offset out of bounds |
