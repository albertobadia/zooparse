"""
Example 15: Compression

Demonstrates selective compression of large values with zstd.
"""

import os
import sys


sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "src"))

import zooparse


DB_PATH = "compressed_data.zoo"


def cleanup():
    if os.path.exists(DB_PATH):
        os.remove(DB_PATH)


def example_basic_compression():
    """Basic compression of large strings and binary data."""
    print("=== Basic Compression ===")
    cleanup()

    # Create sample data
    large_text = "This is repeated text. " * 500  # ~11KB
    binary_data = b"\x00\x01\x02\x03" * 300  # ~1.2KB

    with zooparse.open(DB_PATH) as zoo:
        zoo.root = {
            "id": 123,
            "name": "Small name",  # Won't compress (< 1024 bytes)
            "description": zoo.compress(large_text, level=3),  # Compressed
            "data": zoo.compress(binary_data),  # Compressed
        }

    # Read back
    zoo = zooparse.open(DB_PATH)
    data = dict(zoo.root.items())

    print(f"ID: {data['id']}")
    print(f"Name: {data['name']}")
    print(f"Description length: {len(data['description'])} chars")
    print(f"Description matches: {data['description'] == large_text}")
    print(f"Data length: {len(data['data'])} bytes")
    print(f"Data matches: {data['data'] == binary_data}")
    print()


def example_compression_levels():
    """Demonstrate different compression levels."""
    print("=== Compression Levels ===")
    cleanup()

    text = "Compressible data " * 1000  # ~17KB

    with zooparse.open(DB_PATH) as zoo:
        zoo.root = {
            "fast": zoo.compress(text, level=1),  # Fast, less compression
            "balanced": zoo.compress(text, level=3),  # Default
            "max": zoo.compress(text, level=19),  # Slow, max compression
        }
        zoo.commit()

    # Show file sizes
    file_size = os.path.getsize(DB_PATH)
    print(f"Total file size: {file_size} bytes")
    print(f"Original data size: {len(text)} bytes")
    print(f"Compression ratio: {len(text) / file_size:.2f}x")
    print()


def example_nested_compression():
    """Compression in nested structures."""
    print("=== Nested Compression ===")
    cleanup()

    with zooparse.open(DB_PATH) as zoo:
        documents = [
            {"title": "Doc 1", "content": zoo.compress("Content of document 1 " * 100)},
            {"title": "Doc 2", "content": zoo.compress("Content of document 2 " * 100)},
        ]

        zoo.root = {
            "metadata": {"version": "1.0"},  # Not compressed
            "documents": documents,  # Array with compressed values
        }

    # Read back
    zoo = zooparse.open(DB_PATH)
    data = dict(zoo.root.items())
    docs = data["documents"]

    print(f"Version: {data['metadata']['version']}")
    print(f"Documents: {len(docs)}")
    for i, doc in enumerate(docs):
        doc_dict = dict(doc.items())
        print(f"  Doc {i + 1}: {doc_dict['title']} ({len(doc_dict['content'])} chars)")
    print()


def example_threshold_control():
    """Control compression threshold."""
    print("=== Threshold Control ===")
    cleanup()

    # Small text that wouldn't normally compress
    small_text = "x" * 500  # 500 bytes

    with zooparse.open(DB_PATH) as zoo:
        zoo.root = {
            "default_threshold": zoo.compress(
                small_text
            ),  # Won't compress (min_size=1024)
            "low_threshold": zoo.compress(small_text, min_size=100),  # Will compress
            "no_threshold": zoo.compress(small_text, min_size=0),  # Always compress
        }

    zoo = zooparse.open(DB_PATH)
    data = dict(zoo.root.items())

    print(f"Small text (500 bytes) read back: {len(data['default_threshold'])} chars")
    print(f"Low threshold (100): {len(data['low_threshold'])} chars")
    print(f"No threshold (0): {len(data['no_threshold'])} chars")
    print()


def main():
    print("ZooParse Compression Examples\n")
    print("These examples show how to use selective compression for large values.\n")

    try:
        example_basic_compression()
        example_compression_levels()
        example_nested_compression()
        example_threshold_control()

        print("✅ All compression examples completed successfully!")

    finally:
        cleanup()


if __name__ == "__main__":
    main()
