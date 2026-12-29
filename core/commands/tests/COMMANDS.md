# The commands of the example

Made from the commands themselves. Don't edit it by hand.

`oddsample` counts lines and joins files.

| Command | |
|---|---|
| [`count`](#count) | Counts the lines of files. |
| [`join`](#join) | Writes files one after the other into a new one. |
| [`wait`](#wait) | Waits, to try out Ctrl+C. |
| [`completions`](#completions) | Writes completions for powershell, bash, zsh, or fish. |

Ends with 0 when it is done, 1 when something did not work, 2 when the command is wrong, 3 when nobody said yes, and 130 when it was stopped.

## count

Counts the lines of files.

```
oddsample count FILE...
```

| Option | |
|---|---|
| `--sort name\|lines` | in which order |
| `--files-from FILE` | take the names from this file, one on each line. - reads a pipe |
| `--json` | write the result as JSON, one object on each line |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
oddsample count notes.txt
oddsample count *.txt --sort lines
oddsample count *.txt --json
cat notes.txt | oddsample count -
```

## join

Writes files one after the other into a new one.

```
oddsample join FILE...
```

| Option | |
|---|---|
| `-o, --output PATH` | where the result goes. - writes to a pipe |
| `--limit SIZE` | stop when the result is larger, such as 10MB |
| `--skip WORD...` | leave out files with this in their name |
| `--yes` | don't ask, the answer is yes |
| `--dry-run` | show what would happen, and change nothing |
| `--quiet` | no progress and no notes, only results and errors |
| `-h, --help` | show how it works |

```
oddsample join a.txt b.txt -o all.txt
oddsample join *.txt -o - > all.txt
```

## wait

Waits, to try out Ctrl+C.

```
oddsample wait [SECONDS]
```

| Option | |
|---|---|
| `-h, --help` | show how it works |

```
oddsample wait 5
```

## completions

Writes completions for powershell, bash, zsh, or fish.

```
oddsample completions SHELL
```

| Option | |
|---|---|
| `-h, --help` | show how it works |

```
oddsample completions powershell >> $PROFILE
oddsample completions bash > ~/.local/share/bash-completion/completions/oddsample
oddsample completions zsh > ~/.zfunc/_oddsample
oddsample completions fish > ~/.config/fish/completions/oddsample.fish
```
