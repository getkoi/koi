# Home, walkthrough tab 1 (Plan): the plan Junji leaves in the repository.
# home: installed
# poster: 13
Source examples/videos/settings.tape
Hide
Type `cd "$KOI_VIDEO_REPO" && export PS1='\W $ ' && clear`
Enter
Sleep 500ms
Show
Sleep 800ms
Type "ls .koi/run"
Sleep 300ms
Enter
Sleep 2s
Type "koi board status | jq .phases"
Sleep 300ms
Enter
Sleep 5s
Type "clear"
Enter
Type "grep -A3 'Verification bar' .koi/run/CONTEXT.md"
Sleep 300ms
Enter
Sleep 5s
