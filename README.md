# CMDBook

A terminal UI for browsing every executable on your `$PATH`, with fuzzy
search and favorites.

## How it works

On startup, CMDBook scans every directory in `$PATH` for executable files
and pulls a one-line description for each from the system `apropos`
(whatis) database, where available. The results are shown in a scrollable
list you can fuzzy-search and star as favorites; favorites are saved to
`~/.config/cmdbook/favorites.txt`.

### Keybindings

| Key | Action |
| --- | --- |
| `j` / `k` or `↓` / `↑` | Move selection |
| `g` / `G` | Jump to top / bottom |
| `Ctrl+d` / `Ctrl+u` or Page Down/Up | Page down / up |
| `/` | Search |
| `f` | Toggle favorite |
| `Tab` | Toggle between all executables and favorites |
| `Esc` | Clear search / quit |
| `q` or `Ctrl+c` | Quit |

## Usage

### Compile

```sh
cargo build --release
```

### Run

```sh
cargo run --release
```

Or run the compiled binary directly:

```sh
./target/release/cmdbook
```



