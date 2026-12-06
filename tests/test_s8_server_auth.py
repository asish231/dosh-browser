"""S8 regression — token-bound tenants; non-loopback binds require auth.

The audit finding: (a) the `x-tenant-id` header was trusted regardless of
the authenticating token — an api_token caller (default tenant) could
claim ANY tenant's client; (b) `serve --host 0.0.0.0` started an unauthenticated
server on the network.
"""

import pytest
from fastapi.testclient import TestClient


def _app(monkeypatch, api_token=None, tenant_tokens=None):
    if api_token is not None:
        monkeypatch.setenv("WR_API_TOKEN", api_token)
    else:
        monkeypatch.delenv("WR_API_TOKEN", raising=False)
    if tenant_tokens is not None:
        monkeypatch.setenv("WR_TENANT_TOKENS", tenant_tokens)
    else:
        monkeypatch.delenv("WR_TENANT_TOKENS", raising=False)
    # Fresh app instance (create_app reads the env at build time).
    import importlib
    import webresearch.server as srv
    importlib.reload(srv)
    return srv.create_app()


def _client(app):
    return TestClient(app, raise_server_exceptions=False)


def test_tenant_header_cannot_escape_the_token_binding(monkeypatch):
    """An api_token caller (bound to 'default') claiming
    x-tenant-id: other-tenant → 403, never the other tenant's client."""
    app = _app(monkeypatch, api_token="tok-secret")
    c = _client(app)
    # Valid token, header claims a foreign tenant → 403.
    r = c.get("/v1/tools", headers={"x-api-token": "tok-secret", "x-tenant-id": "evil"})
    assert r.status_code == 403, (
        f"the header must not escape the binding: {r.status_code} {r.text[:200]}"
    )
    assert "authenticated binding" in r.text
    # Valid token + the matching (default) tenant header → OK.
    r = c.get("/v1/tools", headers={"x-api-token": "tok-secret", "x-tenant-id": "default"})
    assert r.status_code == 200, r.text[:200]
    # Valid token, no header → OK (the binding's default).
    r = c.get("/v1/tools", headers={"x-api-token": "tok-secret"})
    assert r.status_code == 200


def test_tenant_token_binds_its_own_tenant(monkeypatch):
    """A tenant token may confirm its OWN tenant but not claim default."""
    app = _app(monkeypatch, tenant_tokens='{"tenanttok": "acme"}')
    c = _client(app)
    r = c.get("/v1/tools", headers={"x-api-token": "tenanttok", "x-tenant-id": "acme"})
    assert r.status_code == 200
    r = c.get("/v1/tools", headers={"x-api-token": "tenanttok", "x-tenant-id": "default"})
    assert r.status_code == 403, "a tenant token cannot claim another tenant"


def test_unauthenticated_request_is_401(monkeypatch):
    app = _app(monkeypatch, api_token="tok-secret")
    c = _client(app)
    r = c.get("/v1/tools")
    assert r.status_code == 401
    r = c.get("/v1/tools", headers={"x-api-token": "wrong"})
    assert r.status_code == 401


def test_loopback_mode_keeps_the_header_lane(monkeypatch):
    """No tokens configured (local single-user mode): the header still
    names the tenant — the S8 fix only binds the AUTHENTICATED case."""
    app = _app(monkeypatch)
    c = _client(app)
    r = c.get("/v1/tools", headers={"x-tenant-id": "acme"})
    assert r.status_code == 200


def test_non_loopback_bind_refuses_without_auth(monkeypatch, capsys):
    """`serve --host 0.0.0.0` without any token → loud refusal, exit 1."""
    monkeypatch.delenv("WR_API_TOKEN", raising=False)
    monkeypatch.delenv("WR_TENANT_TOKENS", raising=False)
    from webresearch.cli import main as cli_main
    monkeypatch.setattr("sys.argv", ["dosh", "serve", "--host", "0.0.0.0", "--port", "0"])
    # Patch the global uvicorn module (the CLI imports it inside the fn).
    import uvicorn
    started = {"n": 0}
    monkeypatch.setattr(uvicorn, "run", lambda *a, **k: started.__setitem__("n", started["n"] + 1))
    rc = cli_main()
    assert rc == 1, "the refusal must exit nonzero"
    assert started["n"] == 0, "uvicorn must NOT start"
    assert "requires authentication" in capsys.readouterr().err


def test_non_loopback_bind_starts_with_auth(monkeypatch):
    monkeypatch.setenv("WR_API_TOKEN", "tok-secret")
    from webresearch.cli import main as cli_main
    monkeypatch.setattr("sys.argv", ["dosh", "serve", "--host", "0.0.0.0", "--port", "0"])
    import uvicorn
    started = {"n": 0}
    monkeypatch.setattr(uvicorn, "run", lambda *a, **k: started.__setitem__("n", started["n"] + 1))
    rc = cli_main()
    assert rc is not 1, "an authed non-loopback bind proceeds"
    assert started["n"] == 1
