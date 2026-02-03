"""
Example 07: Large Dataset

Demonstrates handling larger datasets efficiently.
"""

import time

from zooparse import ZooReader, ZooWriter

path = "large.zoo"

records = [{"id": i, "name": f"User_{i}", "score": i * 1.5} for i in range(10000)]

start = time.time()
writer = ZooWriter(path)
offset = writer.write({"records": records})
writer.commit(offset)
write_time = time.time() - start

start = time.time()
reader = ZooReader(path)
data = reader.root
read_time = time.time() - start

print(f"Records written: {len(records)}")
print(f"Write time: {write_time:.3f}s")
print(f"Read time: {read_time:.3f}s")
print(f"First record: {data['records'][0]}")
print(f"Last record: {data['records'][-1]}")
