import pytest

import zooparse


def test_open_and_write_context_manager(tmp_path):
    path = str(tmp_path / "test_unified.zoo")

    with zooparse.open(path) as zoo:
        zoo.root = {"key": "value", "list": [1, 2, 3]}

    zoo_read = zooparse.open(path)
    assert zoo_read.root["key"] == "value"
    assert zoo_read.root["list"] == [1, 2, 3]


def test_open_write_manual_commit(tmp_path):
    path = str(tmp_path / "test_manual.zoo")

    zoo = zooparse.open(path)
    zoo.root = "manual commit"
    tx_id = zoo.commit()

    assert tx_id > 0
    assert zoo.root == "manual commit"
    zoo.close()


def test_open_append_existing(tmp_path):
    path = str(tmp_path / "test_append.zoo")

    with zooparse.open(path) as zoo:
        zoo.root = ["item1"]

    with zooparse.open(path) as zoo:
        zoo.root = ["item1", "item2"]

    zoo_read = zooparse.open(path)
    assert zoo_read.root == ["item1", "item2"]
    assert zoo_read.transaction_id == 2


def test_root_property_access(tmp_path):
    path = str(tmp_path / "test_props.zoo")

    zoo = zooparse.open(path)
    zoo.root = 42
    zoo.commit()

    assert zoo.transaction_id == 1
    assert zoo.root == 42
    assert not zoo.has_trailing_garbage()


def test_open_create_false_missing_file(tmp_path):
    path = str(tmp_path / "missing.zoo")
    with pytest.raises(FileNotFoundError):
        zooparse.open(path, create=False)
