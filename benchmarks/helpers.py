import os
import sys
import time
from contextlib import contextmanager
from dataclasses import dataclass, field


@dataclass
class BenchmarkResult:
    name: str
    items: int
    duration: float
    extra: dict = field(default_factory=dict)

    @property
    def ops_per_sec(self) -> float:
        return self.items / self.duration if self.duration > 0 else float("inf")

    @property
    def us_per_item(self) -> float:
        return (self.duration / self.items) * 1e6 if self.items > 0 else 0.0


def print_header(title: str) -> None:
    width = 60
    print()
    print("=" * width)
    print(f"  {title}")
    print("=" * width)


def print_result(result: BenchmarkResult) -> None:
    print(f"  {result.name}")
    print(f"    Items:    {result.items:>12,}")
    print(f"    Duration: {result.duration:>12.4f} s")
    print(f"    Speed:    {result.ops_per_sec:>12,.0f} ops/sec")
    print(f"    Latency:  {result.us_per_item:>12.2f} µs/item")
    for key, val in result.extra.items():
        print(f"    {key}: {val}")
    print()


def print_summary(results: list[BenchmarkResult]) -> None:
    print("-" * 60)
    print(f"  {'Name':<30} {'ops/sec':>12} {'µs/item':>10}")
    print("-" * 60)
    for r in results:
        print(f"  {r.name:<30} {r.ops_per_sec:>12,.0f} {r.us_per_item:>10.2f}")
    print("-" * 60)


@contextmanager
def timed():
    start = time.perf_counter()
    result = {"duration": 0.0}
    yield result
    result["duration"] = time.perf_counter() - start


def require_file(path: str) -> None:
    if not os.path.exists(path):
        print(f"ERROR: Required file '{path}' not found.")
        print("Generate it first with: uv run python generate_zoo.py")
        sys.exit(1)


def file_info(path: str) -> dict:
    stat = os.stat(path)
    size_mb = stat.st_size / (1024 * 1024)
    return {
        "path": path,
        "size_bytes": stat.st_size,
        "size_mb": size_mb,
        "size_display": (
            f"{size_mb:.1f} MB" if size_mb < 1024 else f"{size_mb / 1024:.2f} GB"
        ),
    }
