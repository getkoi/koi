# koi setup when the yokai installer cannot be downloaded: the step is marked, the reason follows.
# The failure is real: KOI_YOKAI_INSTALLER points at a release that does not exist.
# home: koi
# poster: -1
Source examples/videos/settings.tape
Set FontSize 20
Hide
Type `cd && mkdir -p .claude && export KOI_YOKAI_INSTALLER=https://github.com/getkoi/koi/releases/download/v0.0.0/yokai-installer.sh PATH="$HOME/.cargo/bin:/usr/bin:/bin" PS1='\w $ ' && clear`
Enter
Sleep 500ms
Show
Sleep 800ms
Type "koi setup"
Sleep 300ms
Enter
Wait+Screen@30s /Which agents get the junji skill/
Sleep 2s
Enter
Wait+Screen@10s /Anything else from this release/
Sleep 2s
Enter
Wait+Screen@180s /Error:/
Sleep 7s
