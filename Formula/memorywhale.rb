# Homebrew formula for the MemoryWhale CLI.
#
# Use as a tap:
#   brew tap wuisabel-gif/memorywhale https://github.com/wuisabel-gif/MemWhale
#   brew install memorywhale
#
# Maintainer note: `url`/`sha256` are updated automatically by the
# bump-formula job in .github/workflows/release.yml on every tagged release.
class Memorywhale < Formula
  desc "Local-first terminal memory: record commands, sessions, and output into SQLite"
  homepage "https://github.com/wuisabel-gif/MemWhale"
  url "https://github.com/wuisabel-gif/MemWhale/archive/refs/tags/v0.36.2.tar.gz"
  sha256 "12e4acc237c2cde0bebe62209368416d3f9daa2a5aea0d74b30b240b6e5b2d5b"
  license "MIT"
  head "https://github.com/wuisabel-gif/MemWhale.git", branch: "main"

  depends_on "rust" => :build

  def install
    # Build only the dependency-light CLI crate (no Tauri/GTK).
    system "cargo", "install", "--locked", "--path", "crates/mw-cli", "--root", prefix

    # Man pages and shell completions ship in the source archive; the Debian
    # package installs both (crates/mw-cli/Cargo.toml deb assets), so Homebrew
    # users get `man mw` and tab completion too (issue #654).
    man1.install Dir["linux/man/*.1"]
    bash_completion.install "linux/completions/mw.bash" => "mw"
    # mw-extra.bash serves every helper program. `install` moves its source,
    # so copy it once per name the Debian package lists.
    bash_completion.mkpath
    %w[mw-run mw-remember mw-serve mw-view mw-screenshot mw-recover].each do |program|
      cp "linux/completions/mw-extra.bash", bash_completion/program
    end
    zsh_completion.install "linux/completions/_mw"
    zsh_completion.install "linux/completions/_mw-extra"
    fish_completion.install "linux/completions/mw.fish"
    fish_completion.install "linux/completions/mw-run.fish"
    fish_completion.install "linux/completions/mw-remember.fish"
    fish_completion.install "linux/completions/mw-serve.fish"
    fish_completion.install "linux/completions/mw-view.fish"
    fish_completion.install "linux/completions/mw-screenshot.fish"
    fish_completion.install "linux/completions/mw-recover.fish"
  end

  test do
    assert_equal "mw #{version}", shell_output("#{bin}/mw --version").strip
    assert_match "record a whole shell session", shell_output("#{bin}/mw --help")
    # The install step ships man pages and shell completions since 0.36.2;
    # a broken install line would otherwise go unnoticed (#694).
    assert_path_exists man1/"mw.1"
    assert_path_exists bash_completion/"mw"
    assert_path_exists zsh_completion/"_mw"
    assert_path_exists fish_completion/"mw.fish"
    ENV["MEMORYWHALE_DATA_DIR"] = (testpath/"data").to_s
    system bin/"mw-remember", "--cwd", testpath, "--exit-code", "0", "--", "brew-test"
    assert_match "brew-test", shell_output("#{bin}/mw search brew-test agent:terminal")
  end
end
