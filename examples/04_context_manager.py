"""
Example 04: Context Manager

Using ZooParse with a context manager for automatic commit and cleanup.
"""

import zooparse


path = "context.zoo"

with zooparse.open(path) as zoo:
    zoo.root = {
        "created_with": "context manager",
        "items": [1, 2, 3],
    }

zoo = zooparse.open(path)
print("Data:", zoo.root)
