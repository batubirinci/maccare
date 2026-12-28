# GENERATED TEMPLATE: not installable until the release pipeline verifies the final DMG.
cask "maccare" do
  version "@VERSION@"
  sha256 "@SHA256@"

  url "https://github.com/batubirinci/maccare/releases/download/v#{version}/MacCare-v#{version}-macos-@ARCH@.dmg"
  name "MacCare"
  desc "Local macOS maintenance tools with review before cleanup"
  homepage "https://github.com/batubirinci/maccare"

  depends_on arch: :@ARCH@
  app "MacCare.app"
end
