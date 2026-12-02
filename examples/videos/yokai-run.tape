# Yokai runs the three demo phases on its own, with a real coding agent, sped up to about 45s.
# Meant for docs/yokai/tui, docs/junji/goal and the Harvest Engineering story once recorded.
# Not yet recorded: needs ANTHROPIC_API_KEY in the environment (the throwaway HOME has no agent
# login). Not wired into the site until the result has been reviewed.
# home: installed
# agent: required
# fit: 45
# poster: 30
Source examples/videos/settings.tape
Hide
Type `cd "$KOI_VIDEO_REPO" && export PS1='\W $ ' && clear`
Enter
Sleep 500ms
# Prepare the project off camera, with the same keys as yokai-setup.tape, then Save and exit.
Type "yokai setup"
Enter
Wait+Screen@30s /One model/
Sleep 2500ms
Enter
Wait+Screen@10s /Save and continue/
Sleep 2s
Down 3
Sleep 800ms
Enter
Wait+Screen@30s /Approve and test/
Sleep 3s
Enter
Wait+Screen@60s /Review and start/
Sleep 3s
Tab
Sleep 800ms
Enter
Wait@30s /\$\s*$/
Type "clear"
Enter
Sleep 500ms
Show
Sleep 800ms
Type "yokai --max-cost 3"
Sleep 300ms
Enter
Wait+Screen@30m /\[done\] P2|HALT/
Sleep 4s
