"""Browser fixtures for the local CCleaner prototype."""

from collections.abc import Iterator
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

import pytest
from playwright.sync_api import Browser, Page, sync_playwright


@pytest.fixture(scope="session")
def app_url() -> Iterator[str]:
    """Serve the static application from an ephemeral local port."""
    source_directory = Path(__file__).resolve().parents[1] / "src"
    handler = partial(SimpleHTTPRequestHandler, directory=str(source_directory))
    server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_port}/"
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)


@pytest.fixture(scope="session")
def browser() -> Iterator[Browser]:
    """Launch a real Chromium browser for UI assertions."""
    with sync_playwright() as playwright:
        chromium = playwright.chromium.launch(channel="chrome")
        try:
            yield chromium
        finally:
            chromium.close()


@pytest.fixture
def page(browser: Browser, app_url: str) -> Iterator[Page]:
    """Open a fresh desktop page at the prototype root."""
    browser_page = browser.new_page(viewport={"width": 1280, "height": 800})
    browser_page.goto(app_url)
    try:
        yield browser_page
    finally:
        browser_page.close()
