---
icon: lucide/git-commit-horizontal
---

# pre-commit, prek and hk

malt ships hooks for [pre-commit](https://pre-commit.com) and [prek](https://prek.j178.dev), a faster drop-in replacement that reads the same configuration, and runs as a step of [hk](#hk). A hook lints the MATLAB files you are about to commit, and fails the commit when it finds something.

pre-commit and prek both read a `.pre-commit-config.yaml`. prek also reads a `prek.toml`, with the same structure in TOML. Each example below is given in both formats, and you need only one.

## Why lint before every commit

It always paid to catch a mistake before it is committed. With coding agents it matters more:

- Volume. An agent writes code faster than a person can read it. A linter reads every line, every time.
- Instructions are not enforcement. An agent can overlook "run the linter" in a prompt or an `AGENTS.md`, for example when its context gets long. The hook runs because git runs it.
- Feedback the agent can use. A blocked commit prints the file, the line, the check ID and the reason. The agent reads that, fixes the code and commits again, before you have to look at it.
- The same answer every time. The linter does not depend on the model or the prompt, and `malt-fix` repairs mechanical findings without a model call.
- Nothing to build on. A bad pattern that is committed becomes an example for the next change, by a person or an agent.

A linter does not judge whether the code does what you asked. Tests and review are still needed; the hook leaves them the questions that need judgement.

::: tip Back the hook up in CI

`git commit --no-verify` skips every hook, and an agent can use it too. Tell your agents not to, and run malt in CI as a required check, for example with the [GitHub Action](github-action.md).

```md title="AGENTS.md"
- A pre-commit hook runs malt. When it blocks a commit, fix the findings, stage the files and commit again.
- Never use `git commit --no-verify`, and do not silence a finding with `%#ok` without saying why.
```

:::

## The hooks

| Hook | What it does |
| ---- | ------------ |
| `malt` | Lints the staged `.m` files and fails on findings |
| `malt-fix` | Lints them, applies the safe fixes, and fails when files changed or findings remain |
| `malt-system` | As `malt`, with the malt on your `PATH`. Nothing is compiled |
| `malt-fix-system` | As `malt-fix`, with the malt on your `PATH` |

The `-system` hooks come with the first release after 0.4.0.

The hooks are defined in the `.pre-commit-hooks.yaml` of the [malt repository](https://github.com/watermarkhu/malt). Pin `rev` to a release tag; the latest is on the [releases page](https://github.com/watermarkhu/malt/releases).

::: code-group

```yaml [.pre-commit-config.yaml]
repos:
  - repo: https://github.com/watermarkhu/malt
    rev: v0.4.0  # use the latest release
    hooks:
      - id: malt
```

```toml [prek.toml]
[[repos]]
repo = "https://github.com/watermarkhu/malt"
rev = "v0.4.0"  # use the latest release
hooks = [{ id = "malt" }]
```

:::

Then install the hook and try it on the whole repository:

```bash
pre-commit install            # or: prek install
pre-commit run --all-files    # or: prek run --all-files
```

::: warning The first run builds malt

The hook installs the malt repository as a Python package, which compiles the `malt` binary with maturin. That needs a Rust toolchain and takes a few minutes the first time; the result is cached. If you have no Rust toolchain, or want a faster setup, use one of the ways [without a Rust toolchain](#without-a-rust-toolchain) below.

When `cargo` comes from mise, the build stops with "Config files in … are not trusted", because the hook builds in a fresh clone that holds malt's own `.mise.toml`. Use a way without a Rust toolchain in that case too.

:::

## Fixing

`malt-fix` applies the safe fixes. A hook that changes files makes the run fail, so stage the changes and commit again.

::: code-group

```yaml [.pre-commit-config.yaml]
repos:
  - repo: https://github.com/watermarkhu/malt
    rev: v0.4.0
    hooks:
      - id: malt-fix
        args: [--unsafe-fixes]   # also apply fixes that may change behaviour (optional)
```

```toml [prek.toml]
[[repos]]
repo = "https://github.com/watermarkhu/malt"
rev = "v0.4.0"

[[repos.hooks]]
id = "malt-fix"
args = ["--unsafe-fixes"]   # also apply fixes that may change behaviour (optional)
```

:::

Note that `--unsafe-fixes` also needs `--fix`, which `malt-fix` already passes. Do not use both hooks in one configuration.

## Without a Rust toolchain

With malt installed (`uv tool install malt`), use the `malt-system` or `malt-fix-system` hook. The version is the one on your `PATH`, not the `rev` of the hook.

To pin the version in the configuration instead, let a local hook install the prebuilt wheel from PyPI. Pin the version of malt in `additional_dependencies`:

::: code-group

```yaml [.pre-commit-config.yaml]
repos:
  - repo: local
    hooks:
      - id: malt
        name: malt
        entry: malt
        language: python
        additional_dependencies: ["malt==0.4.0"]
        types: [file]
        files: '\.m$'
```

```toml [prek.toml]
[[repos]]
repo = "local"

[[repos.hooks]]
id = "malt"
name = "malt"
entry = "malt"
language = "python"
additional_dependencies = ["malt==0.4.0"]
types = ["file"]
files = '\.m$'
```

:::

## Configuring malt

The hook runs `malt` from the root of the repository, so it reads the `.malt.toml` and the [`matlab.toml`](../configuration.md#matlab-toml) there, as on the command line. Options go in `args`:

::: code-group

```yaml [.pre-commit-config.yaml]
repos:
  - repo: https://github.com/watermarkhu/malt
    rev: v0.4.0
    hooks:
      - id: malt
        args: [--preset, monkeyproof, --level, warning]
```

```toml [prek.toml]
[[repos]]
repo = "https://github.com/watermarkhu/malt"
rev = "v0.4.0"

[[repos.hooks]]
id = "malt"
args = ["--preset", "monkeyproof", "--level", "warning"]
```

:::

See the [command line reference](cli.md) for the options, and the [configuration](../configuration.md) page for `.malt.toml`.

### Excluded files

`force_exclude` needs malt 0.4 or later. pre-commit and prek name every staged file on the command line, and malt lints a file that is named on the command line even when `exclude` in `.malt.toml` would skip it. To make `exclude` hold for the hook too, set `force_exclude`:

```toml title=".malt.toml"
[lint]
exclude = ["vendor/", "third_party/"]
force_exclude = true
```

Alternatively, use the `exclude` of the hook itself, a regular expression that pre-commit and prek apply before malt sees the files:

```yaml
      - id: malt
        exclude: '^(vendor|third_party)/'
```

### Linting the whole project on every commit

This needs malt 0.4 or later, which lints the current folder when no file is named. The default hooks lint only the staged files. To lint the whole project each time, for example because a check needs to know the other files, ask for no file names and always run:

::: code-group

```yaml [.pre-commit-config.yaml]
repos:
  - repo: https://github.com/watermarkhu/malt
    rev: v0.4.0
    hooks:
      - id: malt
        pass_filenames: false
        always_run: true
```

```toml [prek.toml]
[[repos]]
repo = "https://github.com/watermarkhu/malt"
rev = "v0.4.0"

[[repos.hooks]]
id = "malt"
pass_filenames = false
always_run = true
```

:::

malt then lints the current folder and everything below it, as `malt` without a path does.

## hk

[hk](https://hk.jdx.dev) reads an `hk.pkl` and does not use the hooks above. It runs the `malt` on the `PATH`, which [mise](https://mise.jdx.dev) can install and pin for everyone who works on the project:

```bash
mise use hk@2.14.0 pipx:malt@0.4.0
```

Add malt as a step:

```text title="hk.pkl"
amends "package://github.com/jdx/hk/releases/download/v2.14.0/hk@2.14.0#/Config.pkl"

local malt = new Step {
    glob = "**/*.m"
    check = "malt {{files}}"
    fix = "malt --fix {{files}}"
    output_summary = "stdout"  // malt prints its findings there
}

hooks {
    ["pre-commit"] {
        fix = true
        stash = "git"
        steps { ["malt"] = malt }
    }
    ["check"] {
        steps { ["malt"] = malt }
    }
    ["fix"] {
        fix = true
        steps { ["malt"] = malt }
    }
}
```

Then install the git hook and try it on the whole repository:

```bash
hk install --mise
hk check --all
```

With `fix = true`, hk stages what malt fixed and the commit goes on. It is blocked only when findings remain. pre-commit and prek stop in both cases. Leave `fix = true` out of `["pre-commit"]` to only check.

hk names the files on the command line too, so [`force_exclude`](#excluded-files) applies here as well.

## Keeping the version up to date

For pre-commit and prek:

```bash
pre-commit autoupdate    # or: prek update
```

moves `rev` to the latest release. For a local hook, change the pinned version in `additional_dependencies` yourself. The `prek.toml` of a project can be checked with `prek validate-config prek.toml`.

## Continuous integration

The hooks run the same malt as the command line, so a CI job can run `pre-commit run --all-files` instead of calling malt directly. To get annotations and a job summary on GitHub, use the [GitHub Action](github-action.md) instead.
