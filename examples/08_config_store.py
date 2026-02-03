"""
Example 08: Configuration Store

Practical example: using ZooParse as a configuration store.
"""

from zooparse import ZooReader, ZooWriter

CONFIG_PATH = "config.zoo"


def save_config(config: dict) -> int:
    writer = ZooWriter(CONFIG_PATH, create=True)
    offset = writer.write(config)
    return writer.commit(offset)


def load_config() -> dict:
    reader = ZooReader(CONFIG_PATH)
    return reader.root


def update_config(updates: dict) -> int:
    current = load_config()
    current.update(updates)
    writer = ZooWriter(CONFIG_PATH, create=False)
    offset = writer.write(current)
    return writer.commit(offset)


default_config = {
    "app_name": "MyApp",
    "version": "1.0.0",
    "debug": False,
    "database": {
        "host": "localhost",
        "port": 5432,
        "name": "myapp_db",
    },
    "features": ["auth", "logging"],
}

tx = save_config(default_config)
print(f"Saved config (tx={tx})")

config = load_config()
print(f"App name: {config['app_name']}")
print(f"Debug mode: {config['debug']}")

tx = update_config({"debug": True, "version": "1.0.1"})
print(f"\nUpdated config (tx={tx})")

config = load_config()
print(f"New version: {config['version']}")
print(f"Debug mode: {config['debug']}")
