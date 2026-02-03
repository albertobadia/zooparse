"""
Example 10: Document Database

Complete example: a simple document database using ZooParse.
"""

from uuid import uuid4

from zooparse import ZooReader, ZooWriter

DB_PATH = "documents.zoo"


class DocumentDB:
    def __init__(self, path: str = DB_PATH):
        self.path = path
        self._init_db()

    def _init_db(self):
        try:
            reader = ZooReader(self.path)
            self._data = reader.root
        except Exception:
            self._data = {"collections": {}}
            self._save()

    def _save(self) -> int:
        try:
            writer = ZooWriter(self.path, create=False)
        except Exception:
            writer = ZooWriter(self.path, create=True)
        offset = writer.write(self._data)
        return writer.commit(offset)

    def _reload(self):
        reader = ZooReader(self.path)
        self._data = reader.root

    def create_collection(self, name: str) -> None:
        if name not in self._data["collections"]:
            self._data["collections"][name] = {}
            self._save()

    def insert(self, collection: str, doc: dict) -> str:
        self._reload()
        if collection not in self._data["collections"]:
            self.create_collection(collection)

        doc_id = str(uuid4())[:8]
        self._data["collections"][collection][doc_id] = doc
        self._save()
        return doc_id

    def find(self, collection: str, doc_id: str) -> dict | None:
        self._reload()
        return self._data["collections"].get(collection, {}).get(doc_id)

    def find_all(self, collection: str) -> list[dict]:
        self._reload()
        docs = self._data["collections"].get(collection, {})
        return [{"_id": k, **v} for k, v in docs.items()]

    def update(self, collection: str, doc_id: str, updates: dict) -> bool:
        self._reload()
        if collection in self._data["collections"]:
            if doc_id in self._data["collections"][collection]:
                self._data["collections"][collection][doc_id].update(updates)
                self._save()
                return True
        return False

    def delete(self, collection: str, doc_id: str) -> bool:
        self._reload()
        if collection in self._data["collections"]:
            if doc_id in self._data["collections"][collection]:
                del self._data["collections"][collection][doc_id]
                self._save()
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

reader = ZooReader(DB_PATH)
print(f"\nTotal transactions: {reader.transaction_id}")
