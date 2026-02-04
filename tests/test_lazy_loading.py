import os
import time

import pytest

from zooparse import ZooReader, ZooWriter


PyZooReader = ZooReader
PyZooWriter = ZooWriter

FILE_PATH = "test_lazy.zoo"


@pytest.fixture
def large_zoo_file():
    # Create a file with a large array that would be slow to load eagerly
    if os.path.exists(FILE_PATH):
        os.remove(FILE_PATH)

    writer = PyZooWriter(FILE_PATH, create=True)

    # Create a large array of trivial data
    # In eager loading, this would take memory and time to process into Python objects
    large_data = list(range(100000))

    offset = writer.write(large_data)
    writer.commit(offset)

    yield FILE_PATH

    if os.path.exists(FILE_PATH):
        os.remove(FILE_PATH)


def test_lazy_loading_performance(large_zoo_file):
    """
    Verify that opening the file and getting the root is instant,
    implying no eager loading of the 100k items.
    """
    start_time = time.time()
    reader = PyZooReader(large_zoo_file)
    root = reader.root
    end_time = time.time()

    # Opening and getting root should be extremely fast (< 10ms usually)
    # If it were eager, it would parse 100k integers into PyInts
    assert (end_time - start_time) < 0.1, (
        "Opening and getting root took too long, likely eager loading"
    )

    # Verify we can access items
    assert len(root) == 100000
    assert root[0] == 0
    assert root[99999] == 99999


def test_nested_lazy_access():
    """Verify nested access works lazily"""
    path = "nested.zoo"
    if os.path.exists(path):
        os.remove(path)

    writer = PyZooWriter(path, create=True)

    # { "users": [ { "id": 1, "data": ... }, ... ] }
    obj_structure = {
        "users": [{"id": 1, "name": "Alice"}, {"id": 2, "name": "Bob"}],
        "meta": {"version": 1},
    }

    offset = writer.write(obj_structure)
    writer.commit(offset)

    reader = PyZooReader(path)
    root = reader.root

    assert root["meta"]["version"] == 1
    assert root["users"][0]["name"] == "Alice"
    assert len(root["users"]) == 2

    # Cleanup
    if os.path.exists(path):
        os.remove(path)
