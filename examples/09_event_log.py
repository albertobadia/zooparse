"""
Example 09: Event Log

Practical example: append-only event logging with ZooParse.
Each transaction is a new event, preserving full history.
"""

from datetime import datetime

import zooparse


LOG_PATH = "events.zoo"


def log_event(event_type: str, data: dict) -> int:
    # Use manual commit to capture transaction ID easily
    # Or rely on property after context, but explicit is clear.
    with zooparse.open(LOG_PATH) as zoo:
        event = {
            "type": event_type,
            "timestamp": datetime.now().isoformat(),
            "data": data,
        }
        zoo.root = event
        # commit returns the new tx id.
        # Calling commit() inside with block is fine, __exit__ will see
        # nothing pending and do nothing.
        return zoo.commit()


def get_latest_event() -> dict:
    zoo = zooparse.open(LOG_PATH, create=False)
    # Return as dict using to_python for display
    # (Or just return lazy ref, print handles it)
    return zoo.root


tx = log_event("user.login", {"user_id": 123, "ip": "192.168.1.1"})
print(f"Event logged: tx={tx}")

tx = log_event("order.created", {"order_id": 456, "amount": 99.99})
print(f"Event logged: tx={tx}")

tx = log_event("user.logout", {"user_id": 123})
print(f"Event logged: tx={tx}")

print(f"\nLatest event: {get_latest_event()}")

zoo = zooparse.open(LOG_PATH)
print(f"Total transactions: {zoo.transaction_id}")
