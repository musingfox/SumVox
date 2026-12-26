class Sumvox < Formula
  desc "Intelligent voice notifications for AI coding tools"
  homepage "https://github.com/musingfox/sumvox"
  version "2.1.0"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/musingfox/sumvox/releases/download/v2.1.0/sumvox-macos-aarch64.tar.gz"
      sha256 "0c6fc06a62e5898a3490d6fc17d0a31a1a1e16d678870ab690cf8b22320ad4e4"
    else
      url "https://github.com/musingfox/sumvox/releases/download/v2.1.0/sumvox-macos-x86_64.tar.gz"
      sha256 "5a9229a56bc7e65857a4a81380fbd7799d7ad388c8bb393e0d56d560a6123e5b"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/musingfox/sumvox/releases/download/v2.1.0/sumvox-linux-aarch64.tar.gz"
      sha256 "b960c217229c20ff7587ce413be7905e3f740eb4f4419d606fa5492c88e20e88"
    else
      url "https://github.com/musingfox/sumvox/releases/download/v2.1.0/sumvox-linux-x86_64.tar.gz"
      sha256 "0b164b8b097985db71dde84942952904ebb07cd879f4398780cce94068cfb60d"
    end
  end

  def install
    bin.install "sumvox"
  end

  def post_install
    system bin/"sumvox", "init"
  end

  def caveats
    <<~EOS
      SumVox has been installed!

      Next steps:
      1. Set your API keys in the config file the install created:
         open ~/.config/sumvox/config.toml
         # Replace ${PROVIDER_API_KEY} with your actual API keys

      2. Test voice notification:
         sumvox say "Hello, SumVox!"

      3. Configure Claude Code hook in ~/.claude/settings.json:
         {
           "hooks": {
             "Notification": [{
               "matcher": "",
               "hooks": [{"type": "command", "command": "#{bin}/sumvox"}]
             }],
             "Stop": [{
               "matcher": "",
               "hooks": [{"type": "command", "command": "#{bin}/sumvox"}]
             }]
           }
         }

      Config: ~/.config/sumvox/config.toml
      Docs: https://github.com/musingfox/sumvox
    EOS
  end

  test do
    assert_match "sumvox", shell_output("#{bin}/sumvox --version")
    assert_match "init", shell_output("#{bin}/sumvox --help")
  end
end
