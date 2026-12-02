# yokai setup from the first question to Start run: Yokai reviews the runtime, runs the checks and
# lists the phases. The recording ends as Start run hands over, before the cockpit shows any agent
# output (the throwaway HOME has no agent login, so the run would halt there).
# home: installed
# poster: 12
Source examples/videos/settings.tape
Hide
Type `cd "$KOI_VIDEO_REPO" && export PS1='\W $ ' && clear`
Enter
Sleep 500ms
Show
Sleep 800ms
Type "yokai setup"
Sleep 300ms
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
Sleep 4500ms
Enter
Sleep 1200ms
