# Teach the editor a term for one shoot

Move the text banner naming the speaker up a little.

A video editor might call that banner a *lower third*. It usually sits near
the bottom of the frame and tells you who's speaking. You can teach the
offline editor that phrase, then remove it when the job is over.

Run this in a POSIX shell with `mw` on your path. The parentheses keep the
temporary data directory separate from your normal vocabulary. Everything
here runs locally.

```sh
(
  set -eu
  scratch=$(mktemp -d)
  export MEMORYWHALE_DATA_DIR="$scratch"
  phrase='the text banner naming the speaker'
  request='Move the text banner naming the speaker up a little.'

  mw prompt "$request"
  mw prompt --teach "$phrase" "the lower third" "A lower third identifies the speaker near the bottom of the frame."
  mw prompt --explain "$request"
  mw prompt --lookup "the lower third"
  mw prompt --forget "$phrase"
  mw prompt "$request"
  printf 'Temporary data directory: %s\n' "$scratch"
)
```

The first draft keeps the longer wording. With the entry saved, the draft
goes to standard output and the explanation goes to standard error:

```text
Move the lower third up a little.
the text banner naming the speaker → the lower third  A lower third identifies the speaker near the bottom of the frame.
```

You can look up the term you learned, but use the **original phrase** to
forget it. The final draft reads `Move the text banner naming the speaker up a little.`
again. When you're finished, you can discard the temporary directory printed
at the end.
