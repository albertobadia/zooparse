import os

from zooparse import ZooReader, ZooWriter


def test_writer_robustness_trailing_garbage(tmp_path):
    path = str(tmp_path / "robust.zoo")

    with ZooWriter(path, create=True) as writer:
        offset = writer.write({"initial": "data"})
        writer.commit(offset)

    initial_size = os.path.getsize(path)

    with open(path, "ab") as f:
        f.write(b"G" * 10000)

    garbage_size = os.path.getsize(path)
    assert garbage_size >= initial_size + 10000

    with ZooWriter(path, create=False) as writer:
        assert writer.transaction_id == 1
        offset = writer.write({"new": "data"})
        writer.commit(offset)

    final_size = os.path.getsize(path)

    reader = ZooReader(path)
    assert reader.root == {"new": "data"}
    assert reader.transaction_id == 2
    assert reader.has_trailing_garbage() is False

    assert final_size < garbage_size
    assert final_size < 1000
