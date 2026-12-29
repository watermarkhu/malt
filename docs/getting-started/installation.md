---
icon: lucide/download
---

# Installation

Install malt using other of the channels below. Every channel installs the same `malt` command-line tool.

::: code-group

```bash [uv (recommended)]
uv tool install malt
```

```bash [npm]
npm install -g malt-wasm
```

```bash [bun]
bun add -g malt-wasm
```

```bash [cargo]
cargo install malt-cli  # requires C complier for tree-sitter parser
```

:::

Or use the following to run once without installing:

::: code-group

```bash [uvx (recommended)]
uvx malt
```

```bash [npx]
npx malt-wasm
```

```bash [bunx]
bunx malt-wasm
```

:::

Here, the [Pypi.org distribution](https://pypi.org/project/malt/) is recommended as its wheels bundle a prebuilt binary for

- Linux (glibc and musl, x86_64 and aarch64)
- macOS (Apple silicon)
- and Windows (x64 and arm64)

The npmjs distribution is built to [WebAssembly](../usage/wasm.md) and is published to npm as
[`malt-wasm`](https://www.npmjs.com/package/malt-wasm).

## Build from source

```bash
git clone https://github.com/watermarkhu/malt.git
cd malt
cargo install --path crates/malt_cli
```

To build without installing, run `cargo build --release`.

## Next steps

- [Quick Start](quickstart.md)
- [CLI Reference](../usage/cli.md)
- [Configuration](../configuration.md)
