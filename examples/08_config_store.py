"""
Example 08: Configuration Store

Practical example: using ZooParse as a configuration store.
"""

import zooparse


CONFIG_PATH = "config.zoo"


def save_config(config: dict) -> int:
    with zooparse.open(CONFIG_PATH) as zoo:
        zoo.root = config
        return zoo.commit()


def load_config() -> dict:
    zoo = zooparse.open(CONFIG_PATH)
    # Use to_python() to get a native dict copy if needed,
    # but for read-only access root is fine.
    # Here we return root directly, which acts like a read-only dict.
    return zoo.root


def update_config(updates: dict) -> int:
    zoo = zooparse.open(CONFIG_PATH)
    # Convert to mutable native python dict using to_python()
    current = zoo.root.to_python()

    current.update(updates)

    with zooparse.open(CONFIG_PATH) as zoo:
        zoo.root = current
        return zoo.commit()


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
