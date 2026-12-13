class Sumvox < Formula
  desc "Intelligent voice notifications for AI coding tools"
  homepage "https://github.com/musingfox/sumvox"
  version "2.0.0"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/musingfox/sumvox/releases/download/v2.0.0/sumvox-macos-aarch64.tar.gz"
      sha256 "51058237afec8e853286cd1b20c566a0ad0bed6c227911e5f38b91fb8c80a3a1"
    else
      url "https://github.com/musingfox/sumvox/releases/download/v2.0.0/sumvox-macos-x86_64.tar.gz"
      sha256 "35c6c89d7f2427c478221a740a7958e331c3ac516873d0805d50e6f390c59e50"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/musingfox/sumvox/releases/download/v2.0.0/sumvox-linux-aarch64.tar.gz"
      sha256 "4a0e7b7f01a292148ab7bec2f22cd439146a6a918141e595e02f7e98bb10b5b6"
    else
      url "https://github.com/musingfox/sumvox/releases/download/v2.0.0/sumvox-linux-x86_64.tar.gz"
      sha256 "d201156e0b9017c824f9142fad45611e82fc26632eda7b93aacc5428506577be"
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
