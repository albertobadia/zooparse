"""
Example 05: Multiple Transactions

Demonstrates the append-only nature of ZooParse with multiple commits.
Each commit creates a new transaction without overwriting previous data.
"""

from zooparse import ZooReader, ZooWriter

path = "transactions.zoo"

writer = ZooWriter(path)

offset1 = writer.write({"version": 1, "data": "initial"})
tx1 = writer.commit(offset1)
print(f"Transaction 1: {tx1}")

offset2 = writer.write({"version": 2, "data": "updated"})
tx2 = writer.commit(offset2)
print(f"Transaction 2: {tx2}")

offset3 = writer.write({"version": 3, "data": "final"})
tx3 = writer.commit(offset3)
print(f"Transaction 3: {tx3}")

reader = ZooReader(path)
print(f"\nCurrent transaction ID: {reader.transaction_id}")
print(f"Current data: {reader.root}")
