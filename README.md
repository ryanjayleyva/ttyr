# ttyr

A minimalist typing speed test for the terminal, inspired by Monkeytype.

You get 30 seconds of random lowercase English words, tuned for the Colemak-DH
layout. The timer starts on your first keystroke.

## Install

```
cargo install ttyr-cli
```

This installs the `ttyr` command. It needs Rust 1.88 or newer.

## Keys

| Key                 | Action                           |
|---------------------|----------------------------------|
| any letter or space | type                             |
| Enter               | start (on the welcome screen)    |
| Backspace           | undo the last character          |
| Tab                 | restart                          |
| Esc, Ctrl-C         | quit                             |

## Results

- **wpm**: correctly typed characters divided by 5, per minute.
- **accuracy**: correct keystrokes out of all keystrokes, including ones you
  later fixed.
- **consistency**: how steady your speed was from second to second.

> ![NOTE]
> Issues and bugs: https://github.com/ryanjayleyva/ttyr/issues

## License

Apache License 2.0. See [LICENSE](LICENSE).
