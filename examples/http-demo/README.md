# HTTP + AOT demo (Phase 5)

Minimal HTTP/1.1 host that links `HealthService_ping` from JZero AOT object code.

```powershell
cd examples/http-demo/host
cargo run --release
# In another terminal:
curl http://127.0.0.1:18080/ping
```

Runtime I/O backend is reported on startup (`iocp` on Windows, `poll`/`io_uring` on Linux when enabled).