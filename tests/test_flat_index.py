"""Tests for flat index functionality."""

import os
import tempfile

from zooparse import ZooReader, ZooWriter


def test_flat_index_with_empty_biglist():
    """Test that empty BigList works correctly (no flat index needed)."""
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([])
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root

        assert list(root) == []
        assert len(root) == 0
        # Empty BigList doesn't need a flat index
        assert not reader.has_flat_index


def test_flat_index_with_single_item():
    """Test that single-item BigList works correctly with flat index."""
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([42])
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root

        assert root[0] == 42
        assert list(root) == [42]
        assert len(root) == 1
        assert reader.has_flat_index


def test_flat_index_backward_compatibility():
    """Test that files without flat index still work."""
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "test.zoo")

        # Create a file with data
        writer = ZooWriter(path)
        offset = writer.write([1, 2, 3])
        writer.commit(offset)

        # Read it back
        reader = ZooReader(path)
        root = reader.root

        assert list(root) == [1, 2, 3]
        assert reader.has_flat_index


def test_flat_index_random_access():
    """Test that random access works correctly with flat index."""
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "test.zoo")
        writer = ZooWriter(path)

        # Create a large list
        data = list(range(10000))
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root

        # Test random access
        assert root[0] == 0
        assert root[5000] == 5000
        assert root[9999] == 9999

        # Test that flat index is present
        assert reader.has_flat_index
        assert reader.flat_index_len == 10000


def test_flat_index_nested_biglist():
    """Test that nested BigLists work correctly (they don't use flat index)."""
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "test.zoo")
        writer = ZooWriter(path)

        # Create nested structure
        data = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root

        # Test access to nested lists
        assert root[0][0] == 1
        assert root[0][1] == 2
        assert root[1][0] == 4
        assert root[2][2] == 9

        # Test equality
        assert root == data
        assert root[0] == [1, 2, 3]


def test_flat_index_with_complex_objects():
    """Test flat index with complex nested objects."""
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "test.zoo")
        writer = ZooWriter(path)

        data = [
            {"name": "Alice", "age": 30},
            {"name": "Bob", "age": 25},
            {"name": "Charlie", "age": 35},
        ]
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root

        assert root[0]["name"] == "Alice"
        assert root[1]["age"] == 25
        assert root[2]["name"] == "Charlie"


def test_flat_index_large_file():
    """Test flat index with a larger file to verify performance."""
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "test.zoo")
        writer = ZooWriter(path)

        # Create 100k items
        data = [{"id": i, "value": i * 2} for i in range(100000)]
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root

        # Test random access at various positions
        assert root[0]["id"] == 0
        assert root[50000]["id"] == 50000
        assert root[99999]["id"] == 99999

        # Verify flat index is present
        assert reader.has_flat_index
        assert reader.flat_index_len == 100000
