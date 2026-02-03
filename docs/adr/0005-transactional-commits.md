# ADR-0005: Transactional Commits

## Status

Accepted

## Context

We need atomic writes that:
- Either fully succeed or fully fail
- Don't corrupt existing data
- Are visible to readers atomically

Options considered:
1. **No transactions** - Simple, but no atomicity
2. **Write-ahead log** - Standard, but complex
3. **Footer-based commits** - Simple, leverages append-only

## Decision

Use footer-based transactional commits:

1. Buffer all writes in memory
2. On commit:
   - Append buffered data to file
   - Append new footer with root offset
   - fsync to ensure durability
3. Reader sees new data only after footer is complete

## Consequences

### Positive
- Atomic: either footer is valid or not
- Simple implementation
- No separate journal file
- Crash recovery is automatic

### Negative
- Entire transaction must fit in memory
- No partial commits
- fsync on every commit (performance cost)

## Implementation

```rust
pub fn commit(&mut self, root_offset: u64) -> Result<u64> {
    self.write_padding();
    
    let footer = FileFooter::new(
        root_offset,
        self.transaction_id + 1,
        self.previous_footer_offset
    );
    
    self.buffer.extend_from_slice(&footer.to_bytes());
    self.file.write_all(&self.buffer)?;
    self.file.sync_all()?;  // Ensure durability
    
    Ok(new_transaction_id)
}
```

## Recovery

On open, scan from end of file for valid footer:
- Valid checksum → use that footer
- Invalid → scan backwards to find previous valid footer
- No valid footer → file is corrupted
