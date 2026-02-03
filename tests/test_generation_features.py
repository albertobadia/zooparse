import os
import tempfile

from zooparse import ZooReader, ZooWriter


def test_write_array_offsets():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test_offsets.zoo")
        writer = ZooWriter(path)

        # Write some individual values and get their offsets
        off1 = writer.write("item1")
        off2 = writer.write("item2")
        off3 = writer.write("item3")

        # Write an array using these offsets
        array_offset = writer.write_array_offsets([off1, off2, off3])
        writer.commit(array_offset)

        # Verify
        reader = ZooReader(path)
        root = reader.root
        assert root == ["item1", "item2", "item3"]


def test_write_packed_u8():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test_packed_u8.zoo")
        writer = ZooWriter(path)

        data = [0, 128, 255]
        offset = writer.write_packed_u8(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root == data


def test_write_packed_u64():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test_packed_u64.zoo")
        writer = ZooWriter(path)

        data = [0, 1000, 2**63]
        offset = writer.write_packed_u64(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert root == data


def test_write_packed_f64():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "test_packed_f64.zoo")
        writer = ZooWriter(path)

        data = [0.0, 3.14, -100.5]
        offset = writer.write_packed_f64(data)
        writer.commit(offset)

        reader = ZooReader(path)
        root = reader.root
        assert len(root) == 3
        assert abs(root[0] - 0.0) < 1e-6
        assert abs(root[1] - 3.14) < 1e-6
        assert abs(root[2] - (-100.5)) < 1e-6
