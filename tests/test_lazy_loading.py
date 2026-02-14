import time

import pytest

from zooparse import ZooReader, ZooWriter


@pytest.fixture
def large_zoo_file(tmp_path):
    path = str(tmp_path / "test_lazy.zoo")
    writer = ZooWriter(path, create=True)
    large_data = list(range(100000))
    offset = writer.write(large_data)
    writer.commit(offset)
    return path


def test_lazy_loading_performance(large_zoo_file):
    start_time = time.time()
    reader = ZooReader(large_zoo_file)
    root = reader.root
    end_time = time.time()

    assert (end_time - start_time) < 0.1, (
        "Opening and getting root took too long, likely eager loading"
    )

    assert len(root) == 100000
    assert root[0] == 0
    assert root[99999] == 99999


def test_nested_lazy_access(tmp_path):
    path = str(tmp_path / "nested.zoo")
    writer = ZooWriter(path, create=True)

    obj_structure = {
        "users": [{"id": 1, "name": "Alice"}, {"id": 2, "name": "Bob"}],
        "meta": {"version": 1},
    }

    offset = writer.write(obj_structure)
    writer.commit(offset)

    reader = ZooReader(path)
    root = reader.root

    assert root["meta"]["version"] == 1
    assert root["users"][0]["name"] == "Alice"
    assert len(root["users"]) == 2
