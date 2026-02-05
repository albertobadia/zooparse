import random
import time

import zooparse


FILENAME = "large_zoo.zoo"
RANDOM_SAMPLES = 10000
SEQUENTIAL_COUNT = 100000


def run_benchmark():
    print(f"Benchmarking read performance on {FILENAME}...")

    # Initial open
    start = time.perf_counter()
    zoo = zooparse.open(FILENAME)
    zoo.preload()
    open_time = time.perf_counter() - start
    print(f"Open Time: {open_time:.6f} s")

    root = zoo.root
    list_len = len(root)
    print(f"List Length: {list_len}")

    # Random Access
    indices = [random.randint(0, list_len - 1) for _ in range(RANDOM_SAMPLES)]

    start = time.perf_counter()
    for idx in indices:
        _ = root[idx]
    duration = time.perf_counter() - start

    ops_sec = RANDOM_SAMPLES / duration
    print(
        f"Random Access ({RANDOM_SAMPLES} items): {duration:.4f} s "
        f"({ops_sec:.2f} ops/sec)"
    )

    # Sequential Scan
    start = time.perf_counter()
    count = 0
    iterator = iter(root)
    for _ in range(SEQUENTIAL_COUNT):
        try:
            _ = next(iterator)
            count += 1
        except StopIteration:
            break

    duration = time.perf_counter() - start
    ops_sec = SEQUENTIAL_COUNT / duration
    print(f"Sequential Scan ({count} items): {duration:.4f} s ({ops_sec:.2f} ops/sec)")


if __name__ == "__main__":
    run_benchmark()
