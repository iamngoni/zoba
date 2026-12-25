"""Temporary: speaks to `zoba mcp` the way an agent does.

mcp.py <design> <command that starts it>...
"""
import json
import subprocess
import sys

design, command = sys.argv[1], sys.argv[2:]
server = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)


def ask(number, method, params):
    server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": number, "method": method, "params": params}) + "\n")
    server.stdin.flush()
    line = server.stdout.readline()
    assert line, f"no answer to {method}"
    answer = json.loads(line)
    assert "result" in answer, answer
    return answer["result"]


hello = ask(1, "initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                              "clientInfo": {"name": "try", "version": "1"}})
print(hello["serverInfo"])
server.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
server.stdin.flush()
tools = [tool["name"] for tool in ask(2, "tools/list", {})["tools"]]
print(tools)
assert "edit" in tools
said = ask(3, "tools/call", {"name": "read", "arguments": {"file": design, "layers": ["Poster"], "depth": 5}})
print(json.dumps(said, ensure_ascii=False)[:1500])
assert not said.get("isError") and "Title" in json.dumps(said)
server.stdin.close()
assert server.wait(timeout=20) == 0
print("it went when it was no longer needed")
