"""
Example 10: Document Database

Complete example: a simple document database using ZooParse.
"""

import os
from uuid import uuid4

import zooparse

DB_PATH = "documents.zoo"

if os.path.exists(DB_PATH):
    try:
        os.remove(DB_PATH)
    except OSError:
        pass


class DocumentDB:
    def __init__(self, path: str = DB_PATH):
        self.path = path
        self._init_db()

    def _init_db(self):
        try:
            # Check if valid file
            zooparse.open(self.path, create=False).root
        except Exception:
            # Init empty db
            import os

            if os.path.exists(self.path):
                try:
                    os.remove(self.path)
                except OSError:
                    pass

            with zooparse.open(self.path) as zoo:
                zoo.root = {"collections": {}}

    def _open(self):
        return zooparse.open(self.path)

    def _save(self, data: dict) -> int:
        with self._open() as zoo:
            zoo.root = data
            return zoo.commit()

    def _load_data(self) -> dict:
        # Load and convert to mutable dict structure for modification
        zoo = self._open()
        try:
            # Efficiently convert entire structure to python objects
            return zoo.root.to_python()
        except Exception:
            # Handling empty or invalid root
            return {"collections": {}}

    def create_collection(self, name: str) -> None:
        data = self._load_data()
        if "collections" not in data:
            data["collections"] = {}

        if name not in data["collections"]:
            data["collections"][name] = {}
            self._save(data)

    def insert(self, collection: str, doc: dict) -> str:
        data = self._load_data()
        if "collections" not in data:
            data["collections"] = {}

        if collection not in data["collections"]:
            data["collections"][collection] = {}

        doc_id = str(uuid4())[:8]
        data["collections"][collection][doc_id] = doc
        self._save(data)
        return doc_id

    def find(self, collection: str, doc_id: str) -> dict | None:
        zoo = self._open()
        try:
            # Lazy read - direct access is efficient
            return zoo.root["collections"][collection][doc_id]
        except Exception:
            return None

    def find_all(self, collection: str) -> list[dict]:
        zoo = self._open()
        try:
            col = zoo.root["collections"][collection]
            results = []
            # iterate keys because col is PyValueRef
            for doc_id in col.keys():
                doc = col[doc_id]
                # Convert doc to dict to add _id
                if hasattr(doc, "to_python"):
                    py_doc = doc.to_python()
                else:
                    # Should be PyValueRef so to_python works
                    py_doc = dict(doc) if isinstance(doc, dict) else doc

                py_doc["_id"] = doc_id
                results.append(py_doc)
            return results
        except Exception:
            return []

    def update(self, collection: str, doc_id: str, updates: dict) -> bool:
        data = self._load_data()
        if collection in data.get("collections", {}):
            if doc_id in data["collections"][collection]:
                data["collections"][collection][doc_id].update(updates)
                self._save(data)
                return True
        return False

    def delete(self, collection: str, doc_id: str) -> bool:
        data = self._load_data()
        if collection in data.get("collections", {}):
            if doc_id in data["collections"][collection]:
                del data["collections"][collection][doc_id]
                self._save(data)
                return True
        return False


db = DocumentDB()

db.create_collection("users")
print("Created 'users' collection")

user1_id = db.insert("users", {"name": "Alice", "email": "alice@example.com"})
user2_id = db.insert("users", {"name": "Bob", "email": "bob@example.com"})
print(f"Inserted users: {user1_id}, {user2_id}")

print(f"\nAll users: {db.find_all('users')}")

db.update("users", user1_id, {"verified": True})
print(f"\nUpdated user: {db.find('users', user1_id)}")

db.delete("users", user2_id)
print(f"\nAfter deletion: {db.find_all('users')}")

zoo = zooparse.open(DB_PATH)
print(f"\nTotal transactions: {zoo.transaction_id}")
