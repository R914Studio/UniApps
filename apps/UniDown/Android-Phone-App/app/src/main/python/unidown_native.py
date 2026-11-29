"""Native helpers for unidown_bridge.py, as PythonBridge.c provides on the iPad.

run_js runs JavaScript in Android's JavaScript sandbox (see JsEngine.kt) and
returns its console.log output; yt-dlp uses it for YouTube's challenges.
"""

from java import jclass

_engine = jclass("com.r914studio.unidown.JsEngine")


def run_js(code: str) -> str:
    return str(_engine.run(code))
