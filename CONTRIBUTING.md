# Contributing to Rasma

New to the code? Read [docs/how-it-works.md](docs/how-it-works.md) first. The language itself is described in [docs/spec.md](docs/spec.md).

## Where code goes

**Each file has one job.** The [map of the code](docs/how-it-works.md#3-the-map-of-the-code) says what it is. Check the map before you add something:

- If your code fits the job of a file, put it there.
- If it is a new concept, give it a new file and add a line to the map. `analyzer/target.rs` is a small example.
- If two files need the same check, move it to a place they share. Do not write it twice. What the analyzer files share is in `analyzer/mod.rs`.

The stages stay apart:

| What | Where |
|---|---|
| What the language accepts or rejects | `analyzer/` |
| What GTK and other libraries have | `checker/`, which reads it from `gir/` |
| What can go wrong | `error.rs` |
| What could be better in a file that compiles | `linter/`, with the kinds in `warning.rs` |
| How an error or a warning is worded | `message.rs`, and nowhere else |
| How a message looks in a terminal | `render.rs` |
| The shape of the model | `model.rs`, printed by `model/print.rs` |
| The XML that comes out | `emitter/`, written by `xml.rs` |

The analyzer reports every error it finds, and reports each mistake once.

## Adding to the language

Agree on the syntax first. Then look at how GTK behaves before relying on it, because its documentation leaves things out.

A new form needs:

1. A section in `docs/spec.md`.
2. Tests in `analyzer/tests.rs` for correct use, wrong use and use in the wrong place.
3. An example of each new error in `every_message`, in `render/tests.rs`. Every source in that list must have an error.

## Before a commit

```bash
cargo test
cargo clippy --all-targets
cargo fmt --check
```

All three should pass without warnings. GitHub runs them too, on Linux and macOS. If a snapshot changed on purpose, accept it with `INSTA_UPDATE=always cargo test` and read the difference before you commit it.

Keep one change per commit. Moving code and changing what it does are two changes. Messages start with the kind of change, like `feat: add the strings form`, `fix:`, `refactor:` or `docs:`.

## Making a release

1. Set the version in `Cargo.toml`, and run `cargo check` to update `Cargo.lock`.
2. Add a `## 1.2.3` section to `CHANGELOG.md`. It becomes the text of the release.
3. Push a tag with a `v` in front, like `v1.2.3`. GitHub builds the programs and attaches them to a draft release.
4. Read the draft on GitHub, and publish it.
