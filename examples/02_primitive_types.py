"""
Example 02: Primitive Types

Demonstrates all supported primitive types in ZooParse.
"""

from zooparse import ZooReader, ZooWriter

path = "primitives.zoo"

writer = ZooWriter(path)

data = {
    "null_value": None,
    "boolean_true": True,
    "boolean_false": False,
    "integer": 42,
    "negative_int": -100,
    "large_int": 2**62,
    "float": 3.14159,
    "string": "Hello, ZooParse!",
    "unicode": "日本語 🎉 émoji",
}

offset = writer.write(data)
writer.commit(offset)

reader = ZooReader(path)
root = reader.root

for key, value in root.items():
    print(f"{key}: {value} (type: {type(value).__name__})")
