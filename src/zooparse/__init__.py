from __future__ import annotations

from pathlib import Path
from typing import Any

from zooparse.zooparse_rust_core import (
    PyPackedF32 as PackedF32,
    PyPackedF64 as PackedF64,
    PyPackedI8 as PackedI8,
    PyPackedI16 as PackedI16,
    PyPackedI32 as PackedI32,
    PyPackedI64 as PackedI64,
    PyPackedU8 as PackedU8,
    PyPackedU16 as PackedU16,
    PyPackedU32 as PackedU32,
    PyPackedU64 as PackedU64,
    PyZooReader as ZooReader,
    PyZooWriter as ZooWriter,
    SmallArray,
    ZooBigList as NativeZooBigList,
    get_version,
)


class CompressedValue:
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
    def __init__(self, zoo: "ZooParse", page_size: int = 1024):
        self.zoo = zoo
        self._native = NativeZooBigList(page_size)

    def append(self, item: Any) -> None:
        writer = self.zoo._ensure_writer()
        self._native.append(writer, item)

    def commit(self) -> int:
        writer = self.zoo._ensure_writer()
        root_offset = self._native.finish_with_flat_index(writer)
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

    @property
    def has_flat_index(self) -> bool:
        if self._reader is not None:
            return self._reader.has_flat_index
        return False

    @property
    def flat_index_len(self) -> int | None:
        if self._reader is not None:
            return self._reader.flat_index_len
        return None

    def refresh(self) -> bool:
        """Refreshes reader to see any appended data."""
        old_tx = self.transaction_id
        # Reopen file to get latest transactions
        self._reader = ZooReader(self._path)
        new_tx = self.transaction_id
        return new_tx > old_tx

    def preload(self) -> None:
        """
        Preloads the tree structure of the root if it is a BigList.
        If it's not a BigList, it suggests the OS to load the whole file.
        """
        root = self.root
        if hasattr(root, "warm_up"):
            root.warm_up()
        elif self._reader is not None:
            self._reader.preload()
        else:
            self._reader = ZooReader(self._path)
            self._reader.preload()

    def advise(self, offset: int, length: int, strategy: str = "normal") -> None:
        """
        Advises the OS on memory usage strategy for a specific range.
        Strategies: "normal", "sequential", "random", "willneed"
        """
        if self._reader is not None:
            self._reader.advise(offset, length, strategy)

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

        if offset is None and isinstance(self._pending_root, ZooBigList):
            offset = self._pending_root._native.finish_with_flat_index(writer)

        commit_offset = offset if offset is not None else self._pending_offset
        if commit_offset is None:
            raise RuntimeError("No pending write to commit")

        tx_id = writer.commit(commit_offset)
        self._pending_offset = None
        self._pending_root = None
        self.refresh()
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
