"""Exercise the installed Linux proof through AT-SPI on an isolated X11 display."""

import os
import subprocess
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from urllib.error import URLError
from urllib.request import urlopen

import pyatspi
from gi.repository import GLib


FIXTURE = Path(__file__).resolve().parents[1] / "fixtures/runtime-site/server.py"
APP = "/usr/bin/nexora-runtime"
HOME = "Nexora fixture: home"
NEXT = "Nexora fixture: next"
TIMEOUT = 20
POLL = 0.1
OBSERVATION = 2


@contextmanager
def running(command, log, env=None):
    with log.open("w", encoding="utf-8") as output:
        with subprocess.Popen(command, stdout=output, stderr=subprocess.STDOUT, env=env) as process:
            try:
                yield process
            finally:
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait(timeout=5)


def wait_for(description, probe, *processes):
    deadline = monotonic() + TIMEOUT
    while monotonic() < deadline:
        for process in processes:
            if process.poll() is not None:
                raise RuntimeError(f"{process.args[0]} exited: {process.returncode}")
        result = probe()
        if result:
            return result
        sleep(POLL)
    raise RuntimeError(f"Timed out waiting for {description}")


def fixture_ready():
    try:
        for url, marker in (
            ("http://127.0.0.1:8765/", HOME.encode()),
            ("http://127.0.0.1:8766/", b"Other origin:"),
        ):
            with urlopen(url, timeout=1) as response:
                if response.status != 200 or marker not in response.read():
                    return False
    except (URLError, TimeoutError):
        return False
    return True


def descendants(node):
    yield node
    for index in range(node.childCount):
        child = node.getChildAtIndex(index)
        if child is not None:
            yield from descendants(child)


class RuntimeView:
    def __init__(self, process, fixture_log):
        self.process = process
        self.fixture_log = fixture_log

    def application(self):
        desktop = pyatspi.Registry.getDesktop(0)
        for index in range(desktop.childCount):
            application = desktop.getChildAtIndex(index)
            if application is not None and application.get_process_id() == self.process.pid:
                return application
        return None

    def find(self, text, role=None):
        try:
            application = self.application()
            if application is None:
                return None
            for node in descendants(application):
                if role is not None and node.getRole() != role:
                    continue
                if node.name == text:
                    return node
                try:
                    interface = node.queryText()
                except NotImplementedError:
                    continue
                if interface.getText(0, -1).strip() == text:
                    return node
        except GLib.Error:
            # Navigation may invalidate an AT-SPI object while the tree is queried.
            return None
        return None

    def expect(self, text, role=None):
        wait_for(text, lambda: self.find(text, role), self.process)
        print(f"Rendered: {text}", flush=True)

    def activate(self, label):
        link = wait_for(label, lambda: self.find(label, pyatspi.ROLE_LINK), self.process)
        action = link.queryAction()
        for index in range(action.nActions):
            if action.getName(index).lower() in {"click", "activate", "jump"}:
                if action.doAction(index):
                    return
                break
        raise RuntimeError(f"Could not activate {label!r} via AT-SPI")

    def window_names(self):
        application = self.application()
        if application is None:
            raise RuntimeError("Application disappeared from the accessibility desktop")
        windows = []
        for index in range(application.childCount):
            child = application.getChildAtIndex(index)
            if child is not None and child.getRole() in {pyatspi.ROLE_FRAME, pyatspi.ROLE_WINDOW}:
                windows.append(child.name)
        return sorted(windows)

    def assert_home_stays(self, link, request=None, forbidden_request=None):
        before = self.window_names()
        if len(before) != 1:
            raise RuntimeError(f"Expected one app window before activating {link!r}: {before}")
        offset = self.fixture_log.stat().st_size
        self.activate(link)
        if request:
            wait_for(request, lambda: self.logged_since(offset, request), self.process)
        deadline = monotonic() + OBSERVATION
        while monotonic() < deadline:
            if self.process.poll() is not None or self.find(HOME, pyatspi.ROLE_HEADING) is None:
                raise RuntimeError(f"Fixture home disappeared after activating {link!r}")
            if self.window_names() != before:
                raise RuntimeError(f"App windows changed after activating {link!r}")
            if forbidden_request and self.logged_since(offset, forbidden_request):
                raise RuntimeError(f"Unexpected fixture request after activating {link!r}")
            sleep(POLL)
        print(f"Home retained; no added app window: {link}", flush=True)

    def logged_since(self, offset, fragment):
        with self.fixture_log.open("rb") as log:
            log.seek(offset)
            return fragment.encode() in log.read()


def main():
    with TemporaryDirectory(prefix="nexora-webkitgtk-") as directory:
        root = Path(directory)
        fixture_log, app_log = root / "fixture.log", root / "app.log"
        env = {**os.environ, "GDK_BACKEND": "x11", "GTK_MODULES": "atk-bridge"}
        # Use fresh application data without changing the runner's usual desktop settings.
        env["XDG_DATA_HOME"] = str(root / "data")
        env["XDG_CACHE_HOME"] = str(root / "cache")
        env["XDG_CONFIG_HOME"] = str(root / "config")
        try:
            with running(["/usr/bin/python3", "-u", str(FIXTURE)], fixture_log) as fixture:
                wait_for("fixture HTTP readiness", fixture_ready, fixture)
                with running([APP], app_log, env) as app:
                    view = RuntimeView(app, fixture_log)
                    view.expect(HOME, pyatspi.ROLE_HEADING)
                    view.expect("Global Tauri API: undefined; default invoke transport: absent")
                    view.expect("Subframe invoke transport: absent")
                    view.activate("Same-origin page")
                    view.expect(NEXT, pyatspi.ROLE_HEADING)
                    view.activate("Back to fixture home")
                    view.expect(HOME, pyatspi.ROLE_HEADING)
                    # A canceled top-level transition need not suppress all network requests.
                    view.assert_home_stays("Cross-origin page")
                    view.assert_home_stays("Cross-origin redirect", request="GET /redirect HTTP/")
                    view.assert_home_stays("Popup (same origin)", forbidden_request="GET /next?popup=1 ")
        finally:
            for log in (app_log, fixture_log):
                if log.exists():
                    print(f"--- {log.name} ---\n{log.read_text(encoding='utf-8', errors='replace')}", flush=True)


if __name__ == "__main__":
    main()
