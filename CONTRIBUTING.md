# Contributing

Bug reports, ideas and pull requests are all welcome.

## Report a problem

[Open an issue](https://github.com/rb00t/Undertone/issues/new/choose) and say what you did, what happened and what you expected. Include your macOS version and the app's name if one looks wrong. Check screenshots for anything private first.

## Change the code

1. Run the tests with `cargo test --workspace`. They use a pretend Mac, so your own settings stay as they are.
2. Run `cargo fmt` and `cargo clippy --all-targets -- -D warnings`.
3. Say in the pull request what changes for the person using the app.

One test opens a small window for a moment and clicks in it. Leave the mouse alone until it closes.

To support another app, see "Add an app" in the [README](README.md#add-an-app). Every change an adapter makes has to be one that Undo can put back exactly.
