"""
Example 06: Opening and Appending

Demonstrates opening an existing file and adding new transactions.
"""

import zooparse


path = "append.zoo"

# First write (creates file)
with zooparse.open(path) as zoo:
    zoo.root = {"count": 1}
print("Created file with count=1")

# Second write (appends)
with zooparse.open(path) as zoo:
    zoo.root = {"count": 2}
print("Appended count=2")

# Third write (appends)
with zooparse.open(path) as zoo:
    zoo.root = {"count": 3}
print("Appended count=3")

# Read final state
zoo = zooparse.open(path)
print(f"\nFinal state: {zoo.root}")
print(f"Transaction ID: {zoo.transaction_id}")
