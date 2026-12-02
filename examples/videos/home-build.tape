# Home, walkthrough tab 2 (Build): the board steps and checks `/junji next` takes for a phase,
# typed by hand (no agent writes code in this recording).
# home: installed
# poster: 11
Source examples/videos/settings.tape
Hide
Type `cd "$KOI_VIDEO_REPO" && export PS1='\W $ ' && clear`
Enter
Sleep 500ms
Show
Sleep 800ms
Type "koi board move | jq -c '.phase | {id, status}'"
Sleep 300ms
Enter
Sleep 1500ms
Type "koi board move | jq -c '.phase | {id, status}'"
Sleep 300ms
Enter
Sleep 2s
Type "bash .koi/sensors/10-tests.sh"
Sleep 300ms
Enter
Sleep 4s
Type "koi board move | jq -c '.phase | {id, status}'"
Sleep 300ms
Enter
Sleep 1500ms
Type `koi board move --outcome "query verified" | jq -c '.phase | {id, status}'`
Sleep 300ms
Enter
Sleep 1500ms
Type "koi board status | jq -c '.phase | {id, title, status}'"
Sleep 300ms
Enter
Sleep 4s
