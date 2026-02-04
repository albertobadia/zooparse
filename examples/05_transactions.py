"""
Example 05: Multiple Transactions

Demonstrates the append-only nature of ZooParse with multiple commits.
Each commit creates a new transaction without overwriting previous data.
"""

import zooparse


path = "transactions.zoo"

# ZooParse.open automatically handles creation and appending
zoo = zooparse.open(path)

zoo.root = {"version": 1, "data": "initial"}
tx1 = zoo.commit()
print(f"Transaction 1: {tx1}")

zoo.root = {"version": 2, "data": "updated"}
tx2 = zoo.commit()
print(f"Transaction 2: {tx2}")

zoo.root = {"version": 3, "data": "final"}
tx3 = zoo.commit()
print(f"Transaction 3: {tx3}")

print(f"\nCurrent transaction ID: {zoo.transaction_id}")
print(f"Current data: {zoo.root}")
zoo.close()
