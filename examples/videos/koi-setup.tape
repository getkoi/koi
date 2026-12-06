# The interactive koi setup, start to finish: welcome, agents, options, install, summary.
# home: koi
# poster: -1
Source examples/videos/settings.tape
# The summary under the banner is 27 rows; 20 px fits it in the frame.
Set FontSize 20
Hide
# Only the folders made here count as detected agents, whatever the recording machine has on PATH.
Type `cd && mkdir -p .claude .codex && export PATH="$HOME/.cargo/bin:/usr/bin:/bin" PS1='\w $ ' && clear`
Enter
Sleep 500ms
Show
Sleep 800ms
Type "koi setup"
Sleep 300ms
Enter
Wait+Screen@30s /Which agents get the junji skill/
Sleep 3s
Enter
Wait+Screen@10s /Anything else from this release/
Sleep 3s
Enter
Wait+Screen@180s /is ready/
Sleep 6s
