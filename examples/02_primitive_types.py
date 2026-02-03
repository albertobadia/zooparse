"""
Example 02: Primitive Types

Demonstrates all supported primitive types in ZooParse.
"""

import zooparse

path = "primitives.zoo"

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

with zooparse.open(path) as zoo:
    zoo.root = data

zoo = zooparse.open(path)
root = zoo.root

# PyValueRef does not support .items(), iterate keys instead
for key in root.keys():
    value = root[key]
    print(f"{key}: {value} (type: {type(value).__name__})")
