import json
import os
import socket
import sqlite3
import sys
import urllib.parse

USERDATA = os.path.join(os.path.expanduser("~"), ".t3", "userdata")
CONNECT_TIMEOUT = 0.5
BUSY_TIMEOUT = 1


def read(name):
    with open(os.path.join(USERDATA, name), encoding="utf-8") as file:
        return file.read()


def online():
    try:
        runtime = json.loads(read("server-runtime.json"))
        host = runtime.get("host") or ""
        if host in ("", "0.0.0.0", "::"):
            host = "127.0.0.1"
        socket.create_connection((host, runtime["port"]), CONNECT_TIMEOUT).close()
        return True
    except Exception:
        return False


def threads(since_ms):
    database = urllib.parse.quote(os.path.join(USERDATA, "statev2.sqlite"))
    connection = sqlite3.connect("file:" + database + "?mode=ro", uri=True, timeout=BUSY_TIMEOUT)
    try:
        connection.row_factory = sqlite3.Row
        return [dict(row) for row in connection.execute(SQL, (since_ms,))]
    finally:
        connection.close()


for line in sys.stdin:
    try:
        reply = {"environment": read("environment-id").strip(), "online": online(), "rows": threads(int(line))}
    except Exception as error:
        reply = {"error": str(error)}
    print(json.dumps(reply), flush=True)
