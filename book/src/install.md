# Installation & Shell Completions

## Prebuilt release binaries (SHA256SUMS-verified)

POSIX (Linux `x86_64` / `aarch64`, macOS `aarch64` / `x86_64`):

```sh
curl -fsSL https://raw.githubusercontent.com/david-engelmann/anchorwatch/v0.1.1/install.sh | sh
```

Install into a custom directory with `--bin-dir`:

```sh
curl -fsSL https://raw.githubusercontent.com/david-engelmann/anchorwatch/v0.1.1/install.sh | sh -s -- --bin-dir /usr/local/bin
```

Windows PowerShell (`x86_64-pc-windows-msvc`):

```powershell
irm https://raw.githubusercontent.com/david-engelmann/anchorwatch/v0.1.1/install.ps1 | iex
```

## Cargo, cargo-binstall, and Homebrew

```sh
cargo install anchorwatch-cli --locked
cargo binstall anchorwatch-cli
brew install --formula packaging/homebrew/anchorwatch.rb
```

## Shell completions

```sh
anchorwatch completions bash > ~/.local/share/bash-completion/completions/anchorwatch
anchorwatch completions zsh > ~/.zfunc/_anchorwatch
anchorwatch completions fish > ~/.config/fish/completions/anchorwatch.fish
anchorwatch completions powershell > anchorwatch.ps1
```

Verify installation:

```sh
anchorwatch --version
```
