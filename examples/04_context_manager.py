"""
Example 04: Context Manager

Using ZooWriter with a context manager for automatic cleanup.
"""

from zooparse import ZooReader, ZooWriter

path = "context.zoo"

with ZooWriter(path) as writer:
    offset = writer.write(
        {
            "created_with": "context manager",
            "items": [1, 2, 3],
        }
    )
    writer.commit(offset)

reader = ZooReader(path)
print("Data:", reader.root)
