"""
Example 03: Arrays and Nested Structures

Demonstrates arrays and nested data structures.
"""

from zooparse import ZooReader, ZooWriter

path = "nested.zoo"

writer = ZooWriter(path)

data = {
    "simple_array": [1, 2, 3, 4, 5],
    "mixed_array": [None, True, 42, 3.14, "hello"],
    "nested_array": [[1, 2], [3, 4], [5, 6]],
    "nested_object": {
        "user": {
            "name": "Alice",
            "age": 30,
            "tags": ["admin", "developer"],
        }
    },
}

offset = writer.write(data)
writer.commit(offset)

reader = ZooReader(path)
root = reader.root

print("Simple array:", root["simple_array"])
print("Mixed array:", root["mixed_array"])
print("Nested array:", root["nested_array"])
print("User name:", root["nested_object"]["user"]["name"])
print("User tags:", root["nested_object"]["user"]["tags"])
