import os
import tempfile

import pytest

from zooparse import ZooReader, ZooWriter, get_version


def test_get_version():
    version = get_version()
    assert version == "0.1.0"


def test_create_empty_file():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path, create=True)
        offset = writer.write([])
        writer.commit(offset)


def test_write_null():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([None])
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root == [None]


def test_write_bool():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([True, False])
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root == [True, False]


def test_write_integers():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([0, 42, -100, 2**62])
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root == [0, 42, -100, 2**62]


def test_write_floats():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([3.14, -2.5, 0.0])
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert len(root) == 3
        assert abs(root[0] - 3.14) < 0.001
        assert abs(root[1] - (-2.5)) < 0.001
        assert root[2] == 0.0


def test_write_string():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write(["Hello, World!", "", "Unicode: 日本語"])
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root == ["Hello, World!", "", "Unicode: 日本語"]


def test_write_nested_array():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        data = [[1, 2, 3], ["a", "b"], [True, None]]
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root == data


def test_write_object():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        data = {"name": "Alice", "age": 30}
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root["name"] == "Alice"
        assert root["age"] == 30


def test_write_nested_object():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        data = {
            "person": {"name": "Bob", "scores": [95, 87, 92]},
            "active": True,
        }
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root["person"]["name"] == "Bob"
        assert root["person"]["scores"] == [95, 87, 92]
        assert root["active"] is True


def test_transaction_id():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([])
        writer.commit(offset)

        reader = ZooReader(path)
        assert reader.transaction_id == 1


def test_multiple_commits():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)

        offset1 = writer.write(["first"])
        tx1 = writer.commit(offset1)
        assert tx1 == 1

        offset2 = writer.write(["second"])
        tx2 = writer.commit(offset2)
        assert tx2 == 2

        reader = ZooReader(path)
        assert reader.transaction_id == 2
        assert reader.root == ["second"]


def test_open_existing_file():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")

        writer = ZooWriter(path, create=True)
        offset = writer.write({"key": "value"})
        writer.commit(offset)

        writer2 = ZooWriter(path, create=False)
        offset2 = writer2.write({"new_key": "new_value"})
        writer2.commit(offset2)

        reader = ZooReader(path)
        assert reader.root == {"new_key": "new_value"}


def test_context_manager():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")

        with ZooWriter(path) as writer:
            offset = writer.write([1, 2, 3])
            writer.commit(offset)

        reader = ZooReader(path)
        assert reader.root == [1, 2, 3]


def test_empty_array():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([])
        writer.commit(offset)

        reader = ZooReader(path)
        assert reader.root == []


def test_empty_object():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write({})
        writer.commit(offset)

        reader = ZooReader(path)
        assert reader.root == {}


def test_large_array():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        data = list(range(1000))
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        assert reader.root == data


def test_mixed_types_array():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        data = [None, True, 42, 3.14, "hello", [1, 2], {"a": 1}]
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root[0] is None
        assert root[1] is True
        assert root[2] == 42
        assert abs(root[3] - 3.14) < 0.001
        assert root[4] == "hello"
        assert root[5] == [1, 2]
        assert root[6] == {"a": 1}


def test_deeply_nested_structure():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        data = {"level1": {"level2": {"level3": {"level4": [1, 2, 3]}}}}
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        assert reader.root["level1"]["level2"]["level3"]["level4"] == [1, 2, 3]


def test_special_characters_in_string():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        data = ["tab\there", "new\nline", 'quote"here', "backslash\\here"]
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        assert reader.root == data


def test_object_keys_are_sorted():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        data = {"zebra": 1, "apple": 2, "mango": 3}
        offset = writer.write(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root["zebra"] == 1
        assert root["apple"] == 2
        assert root["mango"] == 3


def test_has_trailing_garbage():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test.zoo")
        writer = ZooWriter(path)
        offset = writer.write([])
        writer.commit(offset)

        reader = ZooReader(path)
        assert reader.has_trailing_garbage() is False


def test_file_not_found():
    with pytest.raises(Exception):
        ZooReader("/nonexistent/path/file.zoo")
