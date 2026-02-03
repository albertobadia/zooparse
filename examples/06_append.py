"""
Example 06: Opening and Appending

Demonstrates opening an existing file and adding new transactions.
"""

from zooparse import ZooReader, ZooWriter

path = "append.zoo"

writer1 = ZooWriter(path, create=True)
offset = writer1.write({"count": 1})
writer1.commit(offset)
print("Created file with count=1")

writer2 = ZooWriter(path, create=False)
offset = writer2.write({"count": 2})
writer2.commit(offset)
print("Appended count=2")

writer3 = ZooWriter(path, create=False)
offset = writer3.write({"count": 3})
writer3.commit(offset)
print("Appended count=3")

reader = ZooReader(path)
print(f"\nFinal state: {reader.root}")
print(f"Transaction ID: {reader.transaction_id}")
