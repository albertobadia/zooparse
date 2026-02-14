"""Benchmark: random access and sequential scan on a large .zoo file.

Each test opens a fresh reader to avoid page cache bias between tests.

Requires a pre-generated large_zoo.zoo (use: uv run python -m benchmarks.generate).
"""

import os
import random

import zooparse
from benchmarks.helpers import (
    BenchmarkResult,
    file_info,
    print_header,
    print_result,
    print_summary,
    require_file,
    timed,
)


FILENAME = "large_zoo.zoo"
RANDOM_SAMPLES = 10_000
SEQUENTIAL_COUNT = 100_000


def open_zoo():
    zoo = zooparse.open(FILENAME)
    root = zoo.root
    list_len = len(root)
    return zoo, root, list_len


def run() -> list[BenchmarkResult]:
    require_file(FILENAME)
    info = file_info(FILENAME)
    results: list[BenchmarkResult] = []
    file_size = os.path.getsize(FILENAME)

    print_header("Read Benchmark")
    print(f"  File: {info['path']} ({info['size_display']})")

    with timed() as t:
        zoo, root, list_len = open_zoo()
    results.append(BenchmarkResult("open", 1, t["duration"]))
    print(f"  List length: {list_len:,}")
    print()

    # --- Sequential iteration (with field access) ---
    zoo, root, list_len = open_zoo()
    try:
        zoo.advise(0, file_size, "sequential")
    except Exception:
        pass

    count = 0
    with timed() as t:
        for entry in root:
            _ = entry["id"]
            _ = entry["is_active"]
            count += 1
            if count >= SEQUENTIAL_COUNT:
                break
    r = BenchmarkResult("sequential_with_fields", count, t["duration"])
    results.append(r)
    print_result(r)

    # --- Sequential iteration (raw, no field access) ---
    zoo, root, list_len = open_zoo()
    try:
        zoo.advise(0, file_size, "sequential")
    except Exception:
        pass

    count = 0
    with timed() as t:
        for _ in root:
            count += 1
            if count >= SEQUENTIAL_COUNT:
                break
    r = BenchmarkResult("sequential_iter_raw", count, t["duration"])
    results.append(r)
    print_result(r)

    # --- Random access (raw) ---
    zoo, root, list_len = open_zoo()
    try:
        zoo.advise(0, file_size, "random")
    except Exception:
        pass

    indices = [random.randint(0, list_len - 1) for _ in range(RANDOM_SAMPLES)]
    with timed() as t:
        for idx in indices:
            _ = root[idx]
    r = BenchmarkResult("random_access_raw", RANDOM_SAMPLES, t["duration"])
    results.append(r)
    print_result(r)

    # --- Random access (with field access) ---
    zoo, root, list_len = open_zoo()
    try:
        zoo.advise(0, file_size, "random")
    except Exception:
        pass

    indices = [random.randint(0, list_len - 1) for _ in range(RANDOM_SAMPLES)]
    with timed() as t:
        for idx in indices:
            entry = root[idx]
            _ = entry["id"]
            _ = entry["is_active"]
    r = BenchmarkResult("random_access_with_fields", RANDOM_SAMPLES, t["duration"])
    results.append(r)
    print_result(r)

    print_summary(results)
    return results


if __name__ == "__main__":
    run()
