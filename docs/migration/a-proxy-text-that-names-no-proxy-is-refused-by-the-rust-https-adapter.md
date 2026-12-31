# A proxy text that names no proxy is refused by the Rust HTTPS adapter

`HyperTransport::new` answers `AdapterError::Proxy` where `ProxyPolicy::Through` holds an empty text or one that is no
proxy's URL. It built an adapter before, which reached every server directly and said nothing of the proxy it had left
out (SCE_MESH.md §22.6).

## Who it concerns

A host that builds `sce_rust_mesh::https::adapter::HyperTransport` with `ProxyPolicy::Through`, and one that matches
`AdapterError` by every variant. A host on `ProxyPolicy::System` or `ProxyPolicy::Direct` meets the new variant alone.

## What to do

- Give `ProxyPolicy::Through` the proxy's URL, `http://<host>:<port>`, with `user:password@` for basic credentials.
  Where a configuration leaves the proxy empty to mean none, pass `ProxyPolicy::Direct` for it.
- A match over `AdapterError` takes an arm for `AdapterError::Proxy`. It holds no text, since a proxy's URL may carry a
  password.
- The feature `https` needs hyper-util 0.1.23, so a lock file of your own that holds an older one is raised:
  `cargo update -p hyper-util`.
