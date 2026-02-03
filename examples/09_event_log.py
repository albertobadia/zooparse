"""
Example 09: Event Log

Practical example: append-only event logging with ZooParse.
Each transaction is a new event, preserving full history.
"""

from datetime import datetime

from zooparse import ZooReader, ZooWriter

LOG_PATH = "events.zoo"


def log_event(event_type: str, data: dict) -> int:
    try:
        writer = ZooWriter(LOG_PATH, create=False)
    except Exception:
        writer = ZooWriter(LOG_PATH, create=True)

    event = {
        "type": event_type,
        "timestamp": datetime.now().isoformat(),
        "data": data,
    }
    offset = writer.write(event)
    return writer.commit(offset)


def get_latest_event() -> dict:
    reader = ZooReader(LOG_PATH)
    return reader.root


tx = log_event("user.login", {"user_id": 123, "ip": "192.168.1.1"})
print(f"Event logged: tx={tx}")

tx = log_event("order.created", {"order_id": 456, "amount": 99.99})
print(f"Event logged: tx={tx}")

tx = log_event("user.logout", {"user_id": 123})
print(f"Event logged: tx={tx}")

print(f"\nLatest event: {get_latest_event()}")

reader = ZooReader(LOG_PATH)
print(f"Total transactions: {reader.transaction_id}")
