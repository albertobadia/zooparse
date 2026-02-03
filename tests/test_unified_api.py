import os
import tempfile

import pytest

import zooparse


def test_open_and_write_context_manager():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test_unified.zoo")

        # Write using context manager
        with zooparse.open(path) as zoo:
            zoo.root = {"key": "value", "list": [1, 2, 3]}

        # Verify file exists
        assert os.path.exists(path)

        # Read back
        zoo_read = zooparse.open(path)
        assert zoo_read.root["key"] == "value"
        assert zoo_read.root["list"] == [1, 2, 3]


def test_open_write_manual_commit():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test_manual.zoo")

        zoo = zooparse.open(path)
        zoo.root = "manual commit"
        tx_id = zoo.commit()

        assert tx_id > 0
        assert zoo.root == "manual commit"
        zoo.close()


def test_open_append_existing():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test_append.zoo")

        # Initial write
        with zooparse.open(path) as zoo:
            zoo.root = ["item1"]

        # Append/Update
        with zooparse.open(path) as zoo:
            # We create a new root as the underlying list is immutable in lazy loading
            new_list = ["item1", "item2"]
            zoo.root = new_list

        # Verify
        zoo_read = zooparse.open(path)
        assert zoo_read.root == ["item1", "item2"]
        assert zoo_read.transaction_id == 2


def test_root_property_access():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test_props.zoo")

        # Create empty file
        zoo = zooparse.open(path)

        # Let's ensure we write something first
        zoo.root = 42
        zoo.commit()

        assert zoo.transaction_id == 1
        assert zoo.root == 42
        assert not zoo.has_trailing_garbage()


def test_open_create_false_missing_file():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "missing.zoo")
        with pytest.raises(FileNotFoundError):
            zooparse.open(path, create=False)
