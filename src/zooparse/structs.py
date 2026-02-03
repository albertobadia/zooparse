from typing import TYPE_CHECKING, Any, List

if TYPE_CHECKING:
    from zooparse import ZooParse


class ZooBigList:
    """
    A list-like structure for handling massive datasets in ZooParse.
    Implements an incremental B-Tree-like strategy (bottom-up tree) to allow
    infinite appending with constant memory usage.
    """

    def __init__(
        self,
        zoo: "ZooParse",
        root: Any = None,
        page_size: int = 1000,
        flush_threshold_bytes: int = 64 * 1024 * 1024,
    ):
        self.zoo = zoo
        self._root = root
        self.page_size = page_size
        self.flush_threshold_bytes = flush_threshold_bytes
        self._levels: List[List[int]] = [[]]
        self._length = 0
        if root is not None and hasattr(root, "__len__"):
            pass

    def append(self, item: Any) -> None:
        """Adds an item to the list."""
        offset = self.zoo.write(item)
        self._levels[0].append(offset)
        self._length += 1

        if not hasattr(self, "_last_flush_offset"):
            self._last_flush_offset = 0

        if len(self._levels[0]) >= self.page_size:
            self._flush_level(0)

        if (offset - self._last_flush_offset) > self.flush_threshold_bytes:
            self.zoo.commit(offset)
            self._last_flush_offset = offset

    def _flush_level(self, level_idx: int) -> None:
        """
        Writes the current buffer at level_idx as a node (array) to disk,
        and promotes the new node's offset to the next level up.
        """
        buffer = self._levels[level_idx]
        if not buffer:
            return

        writer = self.zoo._ensure_writer()
        node_offset = writer.write_array_offsets(buffer)

        self._levels[level_idx] = []

        next_level_idx = level_idx + 1
        if next_level_idx >= len(self._levels):
            self._levels.append([])

        self._levels[next_level_idx].append(node_offset)

        if len(self._levels[next_level_idx]) >= self.page_size:
            self._flush_level(next_level_idx)

    def commit(self) -> int:
        """
        Finalizes the tree structure and commits the new root.
        Returns the transaction ID.
        """
        current_level = 0
        while current_level < len(self._levels) - 1:
            if self._levels[current_level]:
                self._flush_level(current_level)
            current_level += 1

        root_items = self._levels[-1]

        if not root_items and self._length == 0:
            root_offset = self.zoo.write([])
        else:
            writer = self.zoo._ensure_writer()
            root_offset = writer.write_array_offsets(root_items)

        return self.zoo.commit(root_offset)

    @property
    def length(self) -> int:
        return self._length

    @property
    def last_offset(self) -> int:
        for level in self._levels:
            if level:
                return level[-1]
        return 0

    def __iter__(self):
        root = self._root if self._root is not None else self.zoo.root
        if root is None:
            return

        stack = [iter(root)]

        while stack:
            try:
                item = next(stack[-1])
            except StopIteration:
                stack.pop()
                continue

            if hasattr(item, "is_array") and item.is_array():
                stack.append(iter(item))
            else:
                yield item

    def __eq__(self, other: Any) -> bool:
        if isinstance(other, (list, tuple)):
            if len(self) != len(other):
                return False
            for i, val in enumerate(self):
                if val != other[i]:
                    return False
            return True
        return NotImplemented

    def __len__(self) -> int:
        if self._length > 0:
            return self._length
        root = self._root if self._root is not None else self.zoo.root
        return len(root) if root is not None else 0

    def __getitem__(self, index: int) -> Any:
        """
        Retrieves an item by index in O(log N) time.
        """
        if index < 0:
            raise IndexError("Negative indexing not supported yet")

        root = self._root if self._root is not None else self.zoo.root
        if root is None:
            raise IndexError("List is empty")

        # Determine tree height to differentiate between flat list and paginated tree
        height = 0
        test_node = root
        while True:
            if not hasattr(test_node, "__len__") or len(test_node) == 0:
                break
            try:
                test_node[0].keys()
                break
            except (RuntimeError, AttributeError):
                test_node = test_node[0]
                height += 1

        # Descent through the tree nodes
        curr = root
        remaining_idx = index
        for h in range(height, 0, -1):
            items_per_branch = self.page_size**h
            child_idx = remaining_idx // items_per_branch
            remaining_idx %= items_per_branch

            if child_idx >= len(curr):
                raise IndexError("Index out of range")
            curr = curr[child_idx]

        if remaining_idx >= len(curr):
            raise IndexError("Index out of range")

        return curr[remaining_idx]
