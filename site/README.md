# Website

`public/` is the website. Everything in it is generated and committed, so the
host only serves files.

| Page | Made from |
|---|---|
| `/` | `public/index.html`, written by hand |
| `/docs/…` | `../docs/*.md` and `../docs/diagrams/`, by `docgen/` |
| `/simulator` | The simulator's UI and its WebAssembly build, by `build.sh` |

Rebuild after changing the docs, the simulator or `core`:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130   # must match ../simulator/wasm/Cargo.toml
./build.sh
```

Try it locally: `cd public && python3 -m http.server 8091`.

Deploy on Vercel: import the repository with the default settings. The
repository root's `vercel.json` serves `site/public/` with no build step
(or set **Root Directory** to `site`, and `site/vercel.json` does the same).

More: [docs/development.md](../docs/development.md#the-website).
