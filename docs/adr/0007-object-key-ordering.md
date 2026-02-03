# ADR-0007: Object Key Ordering

## Status

Accepted

## Context

Objects (key-value maps) need a storage strategy that:
- Supports efficient key lookup
- Has predictable serialization
- Works with binary search

Options considered:
1. **Insertion order** - Preserves order, but O(n) lookup
2. **Hash order** - O(1) lookup, but requires hash table
3. **Sorted order** - O(log n) lookup, deterministic

## Decision

Store object keys in sorted lexicographic order:
- Keys are sorted on write
- Binary search for O(log n) lookup
- Duplicate keys are forbidden

## Consequences

### Positive
- Efficient lookup without hash table overhead
- Deterministic output (same data = same bytes)
- Simple implementation with binary search
- Easy to iterate in order

### Negative
- O(n log n) sorting on write
- Insertion order not preserved
- Keys must be comparable (strings only)

## Implementation

### Write

```rust
pub fn write_object(&mut self, entries: &[(u64, u64)]) -> Result<u64> {
    // Entries already sorted by key string
    for &(key_offset, val_offset) in entries {
        self.buffer.extend(key_offset.to_le_bytes());
        self.buffer.extend(val_offset.to_le_bytes());
    }
    Ok(offset)
}
```

### Read (Binary Search)

```rust
pub fn object_get(&self, key: &str) -> Result<Option<ValueRef>> {
    let mut left = 0;
    let mut right = len;
    
    while left < right {
        let mid = left + (right - left) / 2;
        let stored_key = self.get_key_at(mid)?;
        
        match stored_key.cmp(key) {
            Equal => return Ok(Some(self.get_value_at(mid)?)),
            Less => left = mid + 1,
            Greater => right = mid,
        }
    }
    Ok(None)
}
```

## Duplicate Key Handling

Duplicate keys are rejected at write time:

```rust
for i in 1..sorted_entries.len() {
    if sorted_entries[i].0 == sorted_entries[i - 1].0 {
        return Err(ZooError::DuplicateKey(key));
    }
}
```
