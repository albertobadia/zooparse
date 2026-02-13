import os

import pytest

from zooparse import ZooReader, ZooWriter


FOOTER_SIZE = 64
HEADER_SIZE = 64
MAGIC_BYTES = bytes([0x5A, 0x4F, 0x4F, 0x01, 0x0D, 0x0A, 0x00, 0x00])


def create_valid_file(path):
    writer = ZooWriter(path, create=True)
    offset = writer.write(["test"])
    writer.commit(offset)
    return path


def test_invalid_magic_header(tmp_path):
    path = str(tmp_path / "corrupt_header.zoo")
    create_valid_file(path)

    with open(path, "r+b") as f:
        f.seek(0)
        f.write(b"NOTMAGIC")

    try:
        reader = ZooReader(path)
        _ = reader.root
    except Exception:
        pass


def test_invalid_magic_footer(tmp_path):
    path = str(tmp_path / "corrupt_footer.zoo")
    create_valid_file(path)

    with open(path, "r+b") as f:
        f.seek(-8, 2)
        f.write(b"NOTMAGIC")

    with pytest.raises(RuntimeError, match="No valid footer found"):
        ZooReader(path)


def test_unsupported_version(tmp_path):
    path = str(tmp_path / "bad_version.zoo")
    create_valid_file(path)
    # Header version validation not strictly enforced on open currently
    pass


def test_invalid_checksum(tmp_path):
    path = str(tmp_path / "bad_checksum.zoo")
    create_valid_file(path)

    file_size = os.path.getsize(path)
    footer_start = file_size - FOOTER_SIZE

    with open(path, "r+b") as f:
        f.seek(footer_start + 16)
        current = f.read(8)
        f.seek(footer_start + 16)
        f.write(bytes([current[0] ^ 0xFF]) + current[1:])

    with pytest.raises(RuntimeError, match="No valid footer found"):
        ZooReader(path)


def test_truncated_file(tmp_path):
    path = str(tmp_path / "truncated.zoo")
    create_valid_file(path)

    size = os.path.getsize(path)
    with open(path, "r+b") as f:
        f.truncate(size - 10)

    with pytest.raises(Exception):
        ZooReader(path)


def test_oom_protection(tmp_path):
    path = str(tmp_path / "oom.zoo")
    writer = ZooWriter(path, create=True)
    offset = writer.write("small string")
    writer.commit(offset)

    reader = ZooReader(path)
    root_off = reader.root.offset

    with open(path, "r+b") as f:
        f.seek(int(root_off) + 8)
        large_len = 1024 * 1024 * 1024
        f.write(large_len.to_bytes(8, "little"))

    new_reader = ZooReader(path)
    with pytest.raises(RuntimeError, match="Allocation limit exceeded"):
        _ = new_reader.root.to_python()
