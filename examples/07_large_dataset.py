"""
Example 07: Large Dataset

Demonstrates handling larger datasets efficiently.
"""

import time

import zooparse


path = "large.zoo"

records = [{"id": i, "name": f"User_{i}", "score": i * 1.5} for i in range(10000)]

start = time.time()
with zooparse.open(path) as zoo:
    zoo.root = {"records": records}
write_time = time.time() - start

start = time.time()
zoo = zooparse.open(path)
data = zoo.root
# Force read of first and last to ensure lazy loading works
first = data["records"][0]
# Negative indexing not supported by value ref directly
count = len(data["records"])
last = data["records"][count - 1]
read_time = time.time() - start

print(f"Records written: {len(records)}")
print(f"Write time: {write_time:.3f}s")
print(f"Read time: {read_time:.3f}s")
print(f"First record: {first}")
print(f"Last record: {last}")
