"""Generate a large .zoo file for benchmarking.

Usage:
    uv run python -m benchmarks.generate [--count N] [--output FILE]
"""

import argparse
import datetime
import os
import random
import time

import zooparse


DEFAULT_OUTPUT = "large_zoo.zoo"
DEFAULT_COUNT = 100_000
CHUNK_SIZE = 10_000


def generate_user(index: int) -> dict:
    return {
        "id": index,
        "is_active": random.choice([True, False]),
        "scores": {
            "u8": random.randint(0, 255),
            "i16": random.randint(-32000, 32000),
        },
        "balance": random.uniform(-10000.0, 100000.0),
        "profile": {
            "name": f"User_{index}",
            "bio": "Bio content for user " * 5,
            "avatar": os.urandom(16),
        },
        "tags": [f"tag_{i}" for i in range(random.randint(0, 5))],
        "metadata": {
            "created_at": datetime.datetime.now().isoformat(),
            "login_count": random.randint(0, 1000),
            "preferences": {
                "theme": random.choice(["dark", "light"]),
                "notifications": random.choice([True, False]),
            },
        },
        "history": zooparse.PackedU64(list(range(index, index + 100))),
        "metrics": zooparse.PackedF32([random.random() for _ in range(50)]),
        "null_field": None,
    }


def generate(output: str = DEFAULT_OUTPUT, count: int = DEFAULT_COUNT) -> str:
    if os.path.exists(output):
        os.remove(output)

    print(f"Generating {output} with {count:,} records...")
    zoo = zooparse.open(output, create=True)
    zoo.root = []

    start_time = time.time()
    written = 0

    while written < count:
        batch = min(CHUNK_SIZE, count - written)
        for _ in range(batch):
            zoo.root.append(generate_user(written))
            written += 1

        elapsed = time.time() - start_time
        rate = written / elapsed if elapsed > 0 else 0
        size_mb = os.path.getsize(output) / (1024 * 1024)
        print(
            f"  {written:>8,} / {count:,} records ({size_mb:.1f} MB, {rate:.0f} rec/s)"
        )

    zoo.commit()
    final_size = os.path.getsize(output) / (1024 * 1024)
    total_time = time.time() - start_time
    print(f"Done: {final_size:.1f} MB in {total_time:.1f}s")
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--count", type=int, default=DEFAULT_COUNT)
    parser.add_argument("--output", type=str, default=DEFAULT_OUTPUT)
    args = parser.parse_args()
    generate(output=args.output, count=args.count)
