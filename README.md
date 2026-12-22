# intent

Before Claude Code opens a PR, this tool opens a window where a human approves it. The window shows:

- the **PR title**, prefilled with Claude's suggestion and editable,
- a box for the **human intent**: why the change exists,
- **Claude's summary**, rendered as markdown.

**Approve & create PR** runs `gh pr create` with the human's title and this body:

```
## Human intent
...
## Claude's summary
...
```

Cancelling or closing the window exits with status 1, and no PR is created.

```sh
nix profile install github:Yatekii/intent   # or: cargo install --path .
printf '%s' "$SUMMARY" | intent --title "suggested title" -- --base main --draft
```

Everything after `--` is passed to `gh pr create` unchanged.

## Wiring into Claude Code

Add this to `~/.claude/CLAUDE.md`:

> Never run `gh pr create` directly. Open PRs with
> `intent --title "<title>" [-- <gh pr create flags>] <<'EOF'` followed by your PR summary and `EOF`.
> A human writes the intent and approves. Exit 1 means they cancelled: do not retry.
