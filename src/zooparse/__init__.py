from __future__ import annotations

from pathlib import Path
from typing import Any

from zooparse.zooparse_rust_core import (
    PyPackedF32 as PackedF32,
)
from zooparse.zooparse_rust_core import (
    PyPackedF64 as PackedF64,
)
from zooparse.zooparse_rust_core import (
    PyPackedI8 as PackedI8,
)
from zooparse.zooparse_rust_core import (
    PyPackedI16 as PackedI16,
)
from zooparse.zooparse_rust_core import (
    PyPackedI32 as PackedI32,
)
from zooparse.zooparse_rust_core import (
    PyPackedI64 as PackedI64,
)
from zooparse.zooparse_rust_core import (
    PyPackedU8 as PackedU8,
)
from zooparse.zooparse_rust_core import (
    PyPackedU16 as PackedU16,
)
from zooparse.zooparse_rust_core import (
    PyPackedU32 as PackedU32,
)
from zooparse.zooparse_rust_core import (
    PyPackedU64 as PackedU64,
)
from zooparse.zooparse_rust_core import (
    PyZooReader as ZooReader,
)
from zooparse.zooparse_rust_core import (
    PyZooWriter as ZooWriter,
)
from zooparse.zooparse_rust_core import (
    SmallArray,
    get_version,
)
from zooparse.zooparse_rust_core import ZooBigList as NativeZooBigList


class CompressedValue:
    """Wrapper for values that should be compressed when written."""

    def __init__(self, value: Any, level: int = 3, min_size: int = 1024):
        self.value = value
        self.level = level
        self.min_size = min_size

    def __repr__(self) -> str:
        return (
            f"CompressedValue({self.value!r}, "
            f"level={self.level}, "
            f"min_size={self.min_size})"
        )


class ZooBigList:
    """Handling massive datasets with native Rust backend."""

    def __init__(self, zoo: "ZooParse", page_size: int = 1024):
        self.zoo = zoo
        self._native = NativeZooBigList(page_size)

    def append(self, item: Any) -> None:
        writer = self.zoo._ensure_writer()
        self._native.append(writer, item)

    def commit(self) -> int:
        root_offset = self._native.finish(self.zoo._ensure_writer())
        return self.zoo.commit(root_offset)

    def __len__(self) -> int:
        return len(self._native)


class ZooParse:
    def __init__(self, path: str | Path, create: bool = True) -> None:
        self._path = str(path)
        self._create = create
        self._reader: ZooReader | None = None
        self._writer: ZooWriter | None = None
        self._pending_root: Any | None = None
        self._pending_offset: int | None = None
        self._initialize()

    def _initialize(self) -> None:
        path = Path(self._path)
        if path.exists():
            self._reader = ZooReader(self._path)
        elif self._create:
            self._writer = ZooWriter(self._path, create=True)
        else:
            raise FileNotFoundError(f"File not found: {self._path}")

    def _ensure_writer(self) -> ZooWriter:
        if self._writer is None:
            self._writer = ZooWriter(self._path, create=self._create)
        return self._writer

    @property
    def root(self) -> Any:
        if self._pending_root is not None:
            return self._pending_root
        if self._reader is not None:
            return self._reader.root
        return None

    @root.setter
    def root(self, value: Any) -> None:
        if isinstance(value, list) and not value:
            # If someone sets root = [], assume they want an appendable BigList
            self._pending_root = ZooBigList(self)
            self._pending_offset = None
            return

        writer = self._ensure_writer()
        self._pending_offset = writer.write(value)
        self._pending_root = value

    @property
    def transaction_id(self) -> int:
        if self._reader is not None:
            return self._reader.transaction_id
        return 0

    def has_trailing_garbage(self) -> bool:
        if self._reader is not None:
            return self._reader.has_trailing_garbage()
        return False

    def refresh(self) -> bool:
        if self._reader is not None:
            return self._reader.refresh()
        self._reader = ZooReader(self._path)
        return True

    def write(self, value: Any) -> int:
        writer = self._ensure_writer()
        offset = writer.write(value)
        self._pending_offset = offset
        return offset

    def flush(self) -> None:
        if self._writer is not None:
            self._writer.flush()

    def commit(self, offset: int | None = None) -> int:
        writer = self._ensure_writer()

        # If we have a pending BigList root, finish it first
        if offset is None and isinstance(self._pending_root, ZooBigList):
            offset = self._pending_root._native.finish(writer)

        commit_offset = offset if offset is not None else self._pending_offset
        if commit_offset is None:
            raise RuntimeError("No pending write to commit")
        tx_id = writer.commit(commit_offset)
        self._pending_offset = None
        self._pending_root = None
        # Always recreate reader to ensure fresh mmap and valid footer
        # This works around potential issues with in-place refresh
        self._reader = ZooReader(self._path)
        return tx_id

    def get_at(self, offset: int) -> Any:
        if self._reader is not None:
            return self._reader.get_value_at(offset)
        return None

    @property
    def current_size(self) -> int:
        if self._writer is not None:
            return self._writer.current_size
        elif self._reader is not None:
            # If we only have a reader, return the file size on disk
            path = Path(self._path)
            if path.exists():
                return path.stat().st_size
        return 0

    def compress(
        self,
        value: Any,
        level: int = 3,
        min_size: int = 1024,
    ) -> Any:
        """Mark a value for compression when written.

        Args:
            value: The value to compress (str, bytes, list, dict)
            level: Compression level (1-22, default 3)
            min_size: Minimum size in bytes to trigger compression (default 1024)

        Returns:
            A CompressedValue wrapper that will be compressed on write
        """
        return CompressedValue(value, level, min_size)

    def close(self) -> None:
        self._reader = None
        self._writer = None

    def __enter__(self) -> ZooParse:
        return self

    def __exit__(self, exc_type: Any, exc_val: Any, exc_tb: Any) -> bool:
        if exc_type is None and self._pending_offset is not None:
            self.commit()
        self.close()
        return False


def open(path: str | Path, create: bool = True) -> ZooParse:
    return ZooParse(path, create=create)


__all__ = [
    "get_version",
    "open",
    "ZooParse",
    "ZooBigList",
    "ZooReader",
    "ZooWriter",
    "SmallArray",
    "CompressedValue",
    "PackedU8",
    "PackedU16",
    "PackedU32",
    "PackedU64",
    "PackedI8",
    "PackedI16",
    "PackedI32",
    "PackedI64",
    "PackedF32",
    "PackedF64",
]
