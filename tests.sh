#!/bin/bash
set -e

cargo test --lib
uv run pytest
